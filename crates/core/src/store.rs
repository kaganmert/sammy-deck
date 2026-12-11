use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::brightness::Brightness;
use crate::client::{AccessToken, Address, MonitorClient};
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
}

impl PairingStore {
    /// Opens the store shared by every SammyDeck program of the current user,
    /// honouring [`CONFIG_DIR_VARIABLE`] and [`SECRETS_VARIABLE`].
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
        Ok(Self::new(dir, secrets))
    }

    /// A store that keeps its list of Monitors in `dir` and their tokens in `secrets`.
    pub fn new(dir: impl Into<PathBuf>, secrets: Box<dyn SecretStore>) -> Self {
        Self {
            dir: dir.into(),
            secrets,
        }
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
    pub fn open(&self, monitor: &PairedMonitor) -> Result<PairedClient> {
        let token = self.secrets.get(&monitor.id)?.ok_or(Error::MissingToken)?;
        let client =
            MonitorClient::new(monitor.address.clone(), Some(monitor.fingerprint.clone()))?;
        Ok(PairedClient { client, token })
    }

    fn monitors_path(&self) -> PathBuf {
        self.dir.join(MONITORS_FILE)
    }
}

/// Controls one Monitor this computer is paired with.
#[derive(Debug)]
pub struct PairedClient {
    client: MonitorClient,
    token: AccessToken,
}

impl PairedClient {
    /// Reads the Monitor's Brightness.
    pub async fn brightness(&self) -> Result<Brightness> {
        self.client.brightness(&self.token).await
    }

    /// Changes the Monitor's Brightness and returns the value the Monitor reports back.
    pub async fn set_brightness(&self, brightness: Brightness) -> Result<Brightness> {
        self.client.set_brightness(&self.token, brightness).await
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
