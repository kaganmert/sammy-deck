use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::brightness::Brightness;
use crate::client::{AccessToken, Address, MonitorClient};
use crate::discovery::{DiscoveredMonitor, Discovery};
use crate::error::{Error, Result};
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
        let dir = match std::env::var_os(CONFIG_DIR_VARIABLE) {
            Some(dir) => PathBuf::from(dir),
            None => directories::ProjectDirs::from("com", "kaganmert", "sammydeck")
                .ok_or(Error::NoConfigDir)?
                .config_dir()
                .to_path_buf(),
        };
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
        let granted = client.request_pairing(wait).await?;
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
        self.secrets.delete(monitor_id)?;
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
    /// this one, from changing the list of Monitors until the returned file is
    /// dropped. Reading the list, changing it and writing it back happens under it.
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
    /// Where the Monitor is reached. This changes when a call finds that the
    /// Monitor has moved.
    pub fn address(&self) -> Address {
        self.client().address().clone()
    }

    /// Reads the Monitor's Brightness.
    pub async fn brightness(&self) -> Result<Brightness> {
        let first = self.client().brightness(&self.token).await;
        let Some(elsewhere) = self.elsewhere(&first).await else {
            return first;
        };
        let retried = elsewhere.brightness(&self.token).await;
        self.settled(elsewhere, first, retried)
    }

    /// Changes the Monitor's Brightness and returns the value the Monitor reports back.
    pub async fn set_brightness(&self, brightness: Brightness) -> Result<Brightness> {
        let first = self.client().set_brightness(&self.token, brightness).await;
        let Some(elsewhere) = self.elsewhere(&first).await else {
            return first;
        };
        let retried = elsewhere.set_brightness(&self.token, brightness).await;
        self.settled(elsewhere, first, retried)
    }

    /// Moves the Monitor's Brightness by `delta` steps from wherever it is now,
    /// stopping at either end of the scale.
    pub async fn step_brightness(&self, delta: i64) -> Result<Brightness> {
        let current = self.brightness().await?;
        let target = current.stepped(delta);
        if target == current {
            return Ok(current);
        }
        self.set_brightness(target).await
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

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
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
fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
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
