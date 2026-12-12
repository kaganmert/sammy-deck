use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};

use crate::brightness::Brightness;
use crate::capability::{Capability, Change, Kind, Reading, Value};
use crate::client::{AccessToken, Address, MonitorClient};
use crate::discovery::{DiscoveredMonitor, Discovery};
use crate::error::{Error, Result};
use crate::rpc;
use crate::tls::Fingerprint;

/// Overrides the directory that holds SammyDeck's configuration.
pub const CONFIG_DIR_VARIABLE: &str = "SAMMY_DECK_CONFIG_DIR";
/// Set to `file` to keep access tokens in a plain file in the configuration
/// directory instead of the operating system's credential store. Meant for tests
/// and development, where an unsigned binary changes with every build and the
/// credential store would ask for permission each time.
pub const SECRETS_VARIABLE: &str = "SAMMY_DECK_SECRETS";

const CREDENTIAL_SERVICE: &str = "com.kaganmert.sammydeck";
const MONITORS_FILE: &str = "monitors.json";
const SECRETS_FILE: &str = "secrets.json";
const LOCK_FILE: &str = "monitors.lock";
const LEARNED_FILE: &str = "learned.json";

/// A Monitor this computer holds a Pairing with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedMonitor {
    /// The Monitor's own unique, stable identifier.
    pub id: String,
    /// The name given to the Monitor in its settings, as of the last Pairing.
    pub name: String,
    /// The model code.
    pub model: String,
    /// Where the Monitor was last reached.
    pub address: Address,
    /// The certificate the Monitor presented when it was paired.
    pub fingerprint: Fingerprint,
}

impl PairedMonitor {
    /// Whether the model code is that of a smart monitor, the only kind SammyDeck
    /// is tested with. See [`MonitorInfo::is_smart_monitor`](crate::MonitorInfo::is_smart_monitor).
    pub fn is_smart_monitor(&self) -> bool {
        crate::device_info::is_smart_monitor_model(&self.model)
    }
}

/// Where access tokens are kept.
pub trait SecretStore: Send + Sync {
    /// The token stored for a Monitor, if any.
    fn get(&self, monitor_id: &str) -> Result<Option<AccessToken>>;
    /// Stores or replaces the token for a Monitor.
    fn set(&self, monitor_id: &str, token: &AccessToken) -> Result<()>;
    /// Removes the token for a Monitor. Removing one that is not there is fine.
    fn delete(&self, monitor_id: &str) -> Result<()>;
}

/// The operating system's credential store: Keychain on macOS, Credential Manager
/// on Windows.
#[derive(Debug, Default)]
pub struct OsCredentialStore;

impl OsCredentialStore {
    fn entry(monitor_id: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(CREDENTIAL_SERVICE, monitor_id).map_err(secrets_error)
    }
}

impl SecretStore for OsCredentialStore {
    fn get(&self, monitor_id: &str) -> Result<Option<AccessToken>> {
        match Self::entry(monitor_id)?.get_password() {
            Ok(token) => Ok(Some(AccessToken::new(token))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(secrets_error(error)),
        }
    }

    fn set(&self, monitor_id: &str, token: &AccessToken) -> Result<()> {
        Self::entry(monitor_id)?
            .set_password(token.expose())
            .map_err(secrets_error)
    }

    fn delete(&self, monitor_id: &str) -> Result<()> {
        match Self::entry(monitor_id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(secrets_error(error)),
        }
    }
}

fn secrets_error(error: keyring::Error) -> Error {
    Error::Secrets(error.to_string())
}

/// Access tokens in a plain JSON file. Not a safe place for them: see
/// [`SECRETS_VARIABLE`].
#[derive(Debug)]
pub struct SecretsFile {
    path: PathBuf,
}

impl SecretsFile {
    /// Keeps tokens in the file at `path`, which is created on first use.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    fn load(&self) -> Result<BTreeMap<String, String>> {
        Ok(read_json(&self.path)?.unwrap_or_default())
    }
}

impl SecretStore for SecretsFile {
    fn get(&self, monitor_id: &str) -> Result<Option<AccessToken>> {
        Ok(self.load()?.remove(monitor_id).map(AccessToken::new))
    }

    fn set(&self, monitor_id: &str, token: &AccessToken) -> Result<()> {
        let mut tokens = self.load()?;
        tokens.insert(monitor_id.to_owned(), token.expose().to_owned());
        write_json(&self.path, &tokens)
    }

    fn delete(&self, monitor_id: &str) -> Result<()> {
        let mut tokens = self.load()?;
        if tokens.remove(monitor_id).is_some() {
            write_json(&self.path, &tokens)?;
        }
        Ok(())
    }
}

#[derive(Default, Serialize, Deserialize)]
struct MonitorsFile {
    monitors: Vec<PairedMonitor>,
}

/// What has been found out about one Monitor by asking it.
#[derive(Default, Serialize, Deserialize)]
struct Learned {
    /// The keys of the Capabilities it had when it was last probed, if it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    probed: Option<Vec<String>>,
    /// The keys of every Capability it was asked for in that probe. A later
    /// release that knows more Capabilities sees from this that it has to ask again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    asked: Vec<String>,
    /// The values each choice has been seen to hold or accept, by key.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    seen: BTreeMap<String, Vec<String>>,
}

/// [`Learned`] for every paired Monitor, by id.
type LearnedFile = BTreeMap<String, Learned>;

/// The Pairings of this computer: which Monitors it may control, and the access
/// token for each.
pub struct PairingStore {
    dir: PathBuf,
    secrets: Box<dyn SecretStore>,
    discovery: Discovery,
}

impl PairingStore {
    /// Opens the store shared by every SammyDeck program of the current user,
    /// honouring [`CONFIG_DIR_VARIABLE`], [`SECRETS_VARIABLE`] and
    /// [`MDNS_PORT_VARIABLE`](crate::MDNS_PORT_VARIABLE).
    pub fn open_default() -> Result<Self> {
        let dir = config_dir()?;
        let secrets: Box<dyn SecretStore> =
            if std::env::var_os(SECRETS_VARIABLE).is_some_and(|value| value == "file") {
                Box::new(SecretsFile::new(dir.join(SECRETS_FILE)))
            } else {
                Box::new(OsCredentialStore)
            };
        Ok(Self::new(dir, secrets).with_discovery(Discovery::from_environment()?))
    }

    /// A store that keeps its list of Monitors in `dir` and their tokens in `secrets`.
    pub fn new(dir: impl Into<PathBuf>, secrets: Box<dyn SecretStore>) -> Self {
        Self {
            dir: dir.into(),
            secrets,
            discovery: Discovery::new(),
        }
    }

    /// Searches the local network with `discovery` instead of the way real
    /// Monitors are found.
    pub fn with_discovery(mut self, discovery: Discovery) -> Self {
        self.discovery = discovery;
        self
    }

    /// Every Monitor that answers on the local network, by name, each marked
    /// with whether this computer is paired with it.
    pub async fn discover(&self) -> Result<Vec<DiscoveredMonitor>> {
        let located = self.discovery.monitors().await?;
        let paired = self.monitors()?;
        Ok(located
            .into_iter()
            .map(|located| DiscoveredMonitor {
                paired: paired.iter().any(|known| known.id == located.info.id),
                info: located.info,
                address: located.address,
            })
            .collect())
    }

    /// Every Monitor this computer is paired with, by name.
    pub fn monitors(&self) -> Result<Vec<PairedMonitor>> {
        let mut monitors = read_json::<MonitorsFile>(&self.monitors_path())?
            .unwrap_or_default()
            .monitors;
        monitors.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        Ok(monitors)
    }

    /// Pairs with the Monitor at `address`, waiting up to `wait` for someone to
    /// approve the prompt on its screen. Pairing again with a Monitor that is
    /// already paired replaces the old Pairing.
    pub async fn pair(&self, address: Address, wait: Duration) -> Result<PairedMonitor> {
        let client = MonitorClient::new(address.clone(), None)?;
        let info = client.info().await?;
        let granted = match client.request_pairing(wait).await {
            // It has just said who it is, so it is there and on this network,
            // and still nothing takes a connection on its IP Control port. A
            // connection that was made and then lost is something else.
            Err(Error::Unreachable { host, source }) if source.is_connect() => {
                return Err(Error::IpRemoteOff { host });
            }
            granted => granted?,
        };
        let monitor = PairedMonitor {
            id: info.id,
            name: info.name,
            model: info.model,
            address,
            fingerprint: granted.fingerprint,
        };
        // Token first: a listed Monitor without a token is worse than a token
        // without a listed Monitor.
        self.secrets.set(&monitor.id, &granted.token)?;
        let _exclusive = self.exclusive()?;
        let mut monitors = self.monitors()?;
        monitors.retain(|known| known.id != monitor.id);
        monitors.push(monitor.clone());
        write_json(&self.monitors_path(), &MonitorsFile { monitors })?;
        Ok(monitor)
    }

    /// Forgets the Pairing with a Monitor. Returns whether there was one.
    ///
    /// The Monitor itself keeps the Pairing on its side; this only discards this
    /// computer's access to it.
    pub fn forget(&self, monitor_id: &str) -> Result<bool> {
        let _exclusive = self.exclusive()?;
        let mut monitors = self.monitors()?;
        let before = monitors.len();
        monitors.retain(|known| known.id != monitor_id);
        let found = monitors.len() != before;
        if found {
            write_json(&self.monitors_path(), &MonitorsFile { monitors })?;
        }
        // The token goes first: it is the one thing that must not outlive the
        // Pairing, whatever state the rest is in.
        self.secrets.delete(monitor_id)?;
        let mut learned = self.learned()?;
        if learned.remove(monitor_id).is_some() {
            write_json(&self.learned_path(), &learned)?;
        }
        Ok(found)
    }

    /// Prepares to control a paired Monitor.
    ///
    /// A Monitor's address can change. If the Monitor is not at the address it
    /// was last reached at, the client looks for it on the local network by its
    /// id, carries on at the address it is found at, and records that address here.
    pub fn open(&self, monitor: &PairedMonitor) -> Result<PairedClient<'_>> {
        let token = self.secrets.get(&monitor.id)?.ok_or(Error::MissingToken)?;
        let client =
            MonitorClient::new(monitor.address.clone(), Some(monitor.fingerprint.clone()))?;
        Ok(PairedClient {
            store: self,
            monitor: monitor.clone(),
            client: Mutex::new(Arc::new(client)),
            token,
        })
    }

    /// The Capabilities a paired Monitor had when it was last probed, in the order
    /// they are shown. `None` if it has not been probed yet, or was probed before
    /// SammyDeck knew all the Capabilities it knows now.
    pub fn capabilities(&self, monitor_id: &str) -> Result<Option<Vec<&'static Capability>>> {
        let Some(learned) = self.learned()?.remove(monitor_id) else {
            return Ok(None);
        };
        let Some(probed) = learned.probed else {
            return Ok(None);
        };
        let has =
            |keys: &[String], capability: &Capability| keys.iter().any(|key| key == capability.key);
        if !Capability::all()
            .iter()
            .all(|capability| has(&learned.asked, capability))
        {
            return Ok(None);
        }
        Ok(Some(
            Capability::all()
                .iter()
                .filter(|capability| has(&probed, capability))
                .collect(),
        ))
    }

    /// The values to offer for a choice on a paired Monitor: the ones SammyDeck
    /// ships with, then the ones the Monitor has been seen to hold or accept.
    /// Empty for a Capability that is not a choice.
    pub fn known_values(&self, monitor_id: &str, capability: &Capability) -> Result<Vec<String>> {
        let Kind::Choice { candidates } = capability.kind else {
            return Ok(Vec::new());
        };
        let mut known: Vec<String> = candidates.iter().map(|&word| word.to_owned()).collect();
        for word in self.seen_values(monitor_id, capability)? {
            if !known.contains(&word) {
                known.push(word);
            }
        }
        Ok(known)
    }

    /// The values a paired Monitor has itself been seen to hold or accept for a
    /// choice. Unlike the ones SammyDeck ships with, their spelling is confirmed.
    pub(crate) fn seen_values(
        &self,
        monitor_id: &str,
        capability: &Capability,
    ) -> Result<Vec<String>> {
        Ok(self
            .learned()?
            .remove(monitor_id)
            .and_then(|mut learned| learned.seen.remove(capability.key))
            .unwrap_or_default())
    }

    /// Remembers which Capabilities a Monitor turned out to have.
    fn remember_probe(&self, monitor_id: &str, found: &[&'static Capability]) -> Result<()> {
        self.learn(monitor_id, |learned| {
            learned.probed = Some(keys_of(found.iter().copied()));
            learned.asked = keys_of(Capability::all());
        })
    }

    /// Remembers a value a choice was seen to hold or accept. One that SammyDeck
    /// ships with is remembered too: seeing it is what confirms its spelling.
    fn remember_value(&self, monitor_id: &str, capability: &Capability, word: &str) -> Result<()> {
        if self
            .seen_values(monitor_id, capability)?
            .iter()
            .any(|seen| seen == word)
        {
            return Ok(());
        }
        self.learn(monitor_id, |learned| {
            let seen = learned.seen.entry(capability.key.to_owned()).or_default();
            if !seen.iter().any(|known| known == word) {
                seen.push(word.to_owned());
            }
        })
    }

    /// Adds to what is known about a paired Monitor. Does nothing for a Monitor
    /// whose Pairing has been forgotten in the meantime: what was learned about
    /// it went with the Pairing, and must not come back for whoever pairs next.
    fn learn(&self, monitor_id: &str, add: impl FnOnce(&mut Learned)) -> Result<()> {
        let _exclusive = self.exclusive()?;
        if !self.monitors()?.iter().any(|known| known.id == monitor_id) {
            return Ok(());
        }
        let mut learned = self.learned()?;
        add(learned.entry(monitor_id.to_owned()).or_default());
        write_json(&self.learned_path(), &learned)
    }

    fn learned(&self) -> Result<LearnedFile> {
        Ok(read_json(&self.learned_path())?.unwrap_or_default())
    }

    fn learned_path(&self) -> PathBuf {
        self.dir.join(LEARNED_FILE)
    }

    /// Records where a paired Monitor is now.
    fn record_address(&self, monitor_id: &str, address: &Address) -> Result<()> {
        let _exclusive = self.exclusive()?;
        let mut monitors = self.monitors()?;
        for monitor in &mut monitors {
            if monitor.id == monitor_id {
                monitor.address = address.clone();
            }
        }
        write_json(&self.monitors_path(), &MonitorsFile { monitors })
    }

    /// Keeps every other SammyDeck program of this user, and every other part of
    /// this one, from changing the list of Monitors, or what has been learned
    /// about them, until the returned file is dropped. Reading either, changing
    /// it and writing it back happens under it.
    fn exclusive(&self) -> Result<fs::File> {
        fs::create_dir_all(&self.dir).map_err(|source| storage_error(&self.dir, source))?;
        let path = self.dir.join(LOCK_FILE);
        let lock = || -> io::Result<fs::File> {
            let file = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .open(&path)?;
            file.lock()?;
            Ok(file)
        };
        lock().map_err(|source| storage_error(&path, source))
    }

    fn monitors_path(&self) -> PathBuf {
        self.dir.join(MONITORS_FILE)
    }
}

/// Controls one Monitor this computer is paired with.
pub struct PairedClient<'store> {
    store: &'store PairingStore,
    monitor: PairedMonitor,
    /// Replaced when the Monitor turns out to have moved.
    client: Mutex<Arc<MonitorClient>>,
    token: AccessToken,
}

impl PairedClient<'_> {
    /// The model code of the Monitor, as of the Pairing.
    pub(crate) fn model(&self) -> &str {
        &self.monitor.model
    }

    /// Calls `method` with the access token and nothing else, which on every
    /// known method reads. This is all that code outside this module can send
    /// to a Monitor without going through [`PairedClient::change`].
    pub(crate) async fn ask(&self, method: &str) -> Result<Map<String, Json>> {
        self.call(method, None).await
    }

    /// Where the Monitor is reached. This changes when a call finds that the
    /// Monitor has moved.
    pub fn address(&self) -> Address {
        self.client().address().clone()
    }

    /// Asks the Monitor for a Capability.
    ///
    /// Fails with [`Error::MissingCapability`] if the Monitor has no such
    /// Capability, which is different from having it and not reporting it right
    /// now: that is [`Reading::Unavailable`].
    pub async fn read(&self, capability: &Capability) -> Result<Reading> {
        let reply = match self.call(capability.method, None).await {
            Ok(reply) => reply,
            Err(Error::Rpc { code, .. }) if code == rpc::METHOD_NOT_FOUND => {
                return Err(Error::MissingCapability {
                    capability: capability.name,
                });
            }
            // The method exists, so the Monitor has the Capability.
            Err(Error::Rpc { .. }) => return Ok(Reading::Unavailable),
            Err(other) => return Err(other),
        };
        Ok(match capability.value_in(&reply) {
            Some(value) => Reading::Value(self.remembered(capability, value)),
            None => Reading::Unrecognized(capability.raw_in(&reply)),
        })
    }

    /// Changes a Capability and returns the value the Monitor reports back.
    ///
    /// A value the Capability cannot have is refused here, before anything is
    /// sent. A choice typed in another case than the Monitor has been seen to
    /// use is sent the way the Monitor words it.
    pub async fn change(&self, capability: &Capability, change: &Change) -> Result<Value> {
        let target = match change {
            Change::To(Value::Choice(word)) => Value::Choice(self.worded(capability, word)?),
            Change::To(value) => value.clone(),
            Change::By(steps) => {
                let Kind::Range { min, max } = capability.kind else {
                    return Err(Error::InvalidValue(format!(
                        "{} is not a range, so it cannot be stepped",
                        capability.name
                    )));
                };
                let current = match self.read(capability).await? {
                    Reading::Value(Value::Number(current)) => current,
                    Reading::Unavailable => {
                        return Err(Error::Unavailable {
                            capability: capability.name,
                        });
                    }
                    Reading::Value(other) => {
                        return Err(Error::UnexpectedResponse(other.to_string()));
                    }
                    Reading::Unrecognized(answer) => {
                        return Err(Error::UnexpectedResponse(answer));
                    }
                };
                // The scale may be a guess. Clamping a value that is off it would
                // throw the Monitor to one end of the guess.
                if !(min..=max).contains(&current) {
                    return Err(Error::OffTheScale {
                        capability: capability.name,
                        value: current,
                        min,
                        max,
                    });
                }
                let target = current.saturating_add(*steps).clamp(min, max);
                if target == current {
                    return Ok(Value::Number(current));
                }
                Value::Number(target)
            }
        };
        let Some(sent) = capability.on_the_wire(&target) else {
            return Err(capability.cannot_be(&target));
        };
        match self
            .call(capability.method, Some((capability.field, sent)))
            .await
        {
            Ok(reply) => capability
                .value_in(&reply)
                .map(|value| self.remembered(capability, value))
                .ok_or_else(|| Error::UnexpectedResponse(capability.raw_in(&reply))),
            Err(Error::Rpc { code, .. }) if code == rpc::METHOD_NOT_FOUND => {
                Err(Error::MissingCapability {
                    capability: capability.name,
                })
            }
            Err(Error::Rpc { code, message, .. }) => {
                // The Monitor says no in the same words whether it minds the value
                // or the moment. Asking it for the value tells the two apart.
                if matches!(self.read(capability).await, Ok(Reading::Unavailable)) {
                    Err(Error::Unavailable {
                        capability: capability.name,
                    })
                } else {
                    Err(Error::Refused {
                        capability: capability.name,
                        value: target.to_string(),
                        code,
                        message,
                    })
                }
            }
            Err(other) => Err(other),
        }
    }

    /// Asks the Monitor, without changing anything, which Capabilities it has,
    /// and remembers the answer. Returns each one it has with what it reported.
    pub async fn probe(&self) -> Result<Vec<(&'static Capability, Reading)>> {
        let found = self.readings_of(Capability::all().iter()).await?;
        let capabilities: Vec<&'static Capability> =
            found.iter().map(|(capability, _)| *capability).collect();
        self.store.remember_probe(&self.monitor.id, &capabilities)?;
        Ok(found)
    }

    /// What every Capability of the Monitor is at right now. Probes the Monitor
    /// first if that has not been done yet.
    pub async fn status(&self) -> Result<Vec<(&'static Capability, Reading)>> {
        match self.store.capabilities(&self.monitor.id)? {
            Some(capabilities) => self.readings_of(capabilities.into_iter()).await,
            None => self.probe().await,
        }
    }

    /// Reads each Capability, leaving out the ones the Monitor does not have.
    async fn readings_of(
        &self,
        capabilities: impl Iterator<Item = &'static Capability>,
    ) -> Result<Vec<(&'static Capability, Reading)>> {
        let mut readings = Vec::new();
        for capability in capabilities {
            match self.read(capability).await {
                Ok(reading) => readings.push((capability, reading)),
                Err(Error::MissingCapability { .. }) => {}
                Err(other) => return Err(other),
            }
        }
        Ok(readings)
    }

    /// Reads the Monitor's Brightness.
    pub async fn brightness(&self) -> Result<Brightness> {
        match self.read(Capability::brightness()).await? {
            Reading::Value(value) => on_the_brightness_scale(&value),
            Reading::Unavailable => Err(Error::Unavailable {
                capability: Capability::brightness().name,
            }),
            Reading::Unrecognized(answer) => Err(Error::UnexpectedResponse(answer)),
        }
    }

    /// Changes the Monitor's Brightness and returns the value the Monitor reports back.
    pub async fn set_brightness(&self, brightness: Brightness) -> Result<Brightness> {
        let target = Change::To(Value::Number(i64::from(brightness.value())));
        let reported = self.change(Capability::brightness(), &target).await?;
        on_the_brightness_scale(&reported)
    }

    /// Moves the Monitor's Brightness by `delta` steps from wherever it is now,
    /// stopping at either end of the scale.
    pub async fn step_brightness(&self, delta: i64) -> Result<Brightness> {
        let reported = self
            .change(Capability::brightness(), &Change::By(delta))
            .await?;
        on_the_brightness_scale(&reported)
    }

    /// `value` as the Monitor answered it, after remembering it if it is the
    /// value of a choice.
    fn remembered(&self, capability: &Capability, value: Value) -> Value {
        if let Value::Choice(word) = &value {
            // Not being able to remember a value must not fail the call that saw it.
            let _ = self
                .store
                .remember_value(&self.monitor.id, capability, word);
        }
        value
    }

    /// `word` the way the Monitor has been seen to spell it, or as it was typed.
    /// The values SammyDeck ships with do not count: their spelling is a guess
    /// until the Monitor confirms it, and must not replace what was typed.
    fn worded(&self, capability: &Capability, word: &str) -> Result<String> {
        let seen = self.store.seen_values(&self.monitor.id, capability)?;
        Ok(seen
            .into_iter()
            .find(|seen| seen.eq_ignore_ascii_case(word))
            .unwrap_or_else(|| word.to_owned()))
    }

    /// Calls a method on the Monitor, wherever the Monitor is now: if it is not
    /// at the address it was last reached at, it is looked for and tried there.
    async fn call(&self, method: &str, change: Option<(&str, Json)>) -> Result<Map<String, Json>> {
        let first = self
            .client()
            .call_paired(method, &self.token, change.clone())
            .await;
        let Some(elsewhere) = self.elsewhere(&first).await else {
            return first;
        };
        let retried = elsewhere.call_paired(method, &self.token, change).await;
        self.settled(elsewhere, first, retried)
    }

    fn client(&self) -> Arc<MonitorClient> {
        self.client
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// A client for another address, if `outcome` says the Monitor is not where
    /// it was and something answering to its id is found elsewhere.
    ///
    /// Three outcomes can mean the Monitor has moved. Nothing answers at its
    /// address; or something else does, and either presents another certificate
    /// or, presenting the same one, does not know this computer's access token.
    async fn elsewhere<T>(&self, outcome: &Result<T>) -> Option<Arc<MonitorClient>> {
        if !matches!(
            outcome,
            Err(Error::Unreachable { .. } | Error::CertificateMismatch | Error::PairingRejected)
        ) {
            return None;
        }
        // A search that fails leaves the outcome as it was.
        let located = self.store.discovery.find(&self.monitor.id).await.ok()??;
        if &located.address == self.client().address() {
            return None;
        }
        MonitorClient::new(located.address, Some(self.monitor.fingerprint.clone()))
            .ok()
            .map(Arc::new)
    }

    /// Chooses between the outcome at the address the Monitor was at and the
    /// outcome of trying again `elsewhere`, and carries on at the right address.
    fn settled<T>(
        &self,
        elsewhere: Arc<MonitorClient>,
        first: Result<T>,
        retried: Result<T>,
    ) -> Result<T> {
        // Anything on the network can announce itself with the Monitor's id. What
        // answered elsewhere is only the Monitor if it presented the certificate.
        if matches!(
            retried,
            Err(Error::Unreachable { .. } | Error::CertificateMismatch)
        ) {
            return first;
        }
        if retried.is_ok() {
            // Not being able to record the address must not undo a call that
            // worked: the Monitor will simply be looked for again next time.
            let _ = self
                .store
                .record_address(&self.monitor.id, elsewhere.address());
        }
        *self.client.lock().unwrap_or_else(PoisonError::into_inner) = elsewhere;
        retried
    }
}

fn keys_of<'a>(capabilities: impl IntoIterator<Item = &'a Capability>) -> Vec<String> {
    capabilities
        .into_iter()
        .map(|capability| capability.key.to_owned())
        .collect()
}

fn on_the_brightness_scale(value: &Value) -> Result<Brightness> {
    match value {
        Value::Number(number) => Brightness::new(*number).map_err(|_| {
            Error::UnexpectedResponse(format!("Brightness {number} is off the scale"))
        }),
        other => Err(Error::UnexpectedResponse(format!(
            "Brightness cannot be {other}"
        ))),
    }
}

/// The directory that holds the configuration of the current user, honouring
/// [`CONFIG_DIR_VARIABLE`].
pub(crate) fn config_dir() -> Result<PathBuf> {
    match std::env::var_os(CONFIG_DIR_VARIABLE) {
        Some(dir) => Ok(PathBuf::from(dir)),
        None => Ok(
            directories::ProjectDirs::from("com", "kaganmert", "sammydeck")
                .ok_or(Error::NoConfigDir)?
                .config_dir()
                .to_path_buf(),
        ),
    }
}

pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let contents = match fs::read(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(storage_error(path, source)),
    };
    serde_json::from_slice(&contents)
        .map(Some)
        .map_err(|source| Error::CorruptStore {
            path: path.to_path_buf(),
            source,
        })
}

/// Writes through a temporary file so that a crash cannot leave half a file behind.
pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let contents = serde_json::to_vec_pretty(value).map_err(|source| Error::CorruptStore {
        path: path.to_path_buf(),
        source,
    })?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|source| storage_error(dir, source))?;
    }
    let temporary = path.with_extension("json.tmp");
    let write = || -> io::Result<()> {
        let mut file = private_file(&temporary)?;
        file.write_all(&contents)?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    };
    write().map_err(|source| storage_error(path, source))
}

/// Creates a file only the current user can read: these files hold addresses of
/// devices on the user's network and, for [`SecretsFile`], access tokens.
fn private_file(path: &Path) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn storage_error(path: &Path, source: io::Error) -> Error {
    Error::Storage {
        path: path.to_path_buf(),
        source,
    }
}
