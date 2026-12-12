use std::path::PathBuf;

/// Everything that can go wrong while talking to a Monitor or keeping Pairings.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Nothing answered. The Monitor is off, on another network, or has IP Remote
    /// turned off in its network settings.
    #[error("no answer from {host}: is the Monitor on, on this network, and is IP Remote enabled?")]
    Unreachable {
        /// The host that was tried.
        host: String,
        /// The underlying transport failure.
        #[source]
        source: reqwest::Error,
    },

    /// The Monitor said who it is and did not answer IP Control, which it only
    /// does while IP Remote is turned on in its network settings.
    #[error("{host} is a Monitor, but IP Remote is turned off on it")]
    IpRemoteOff {
        /// The host that was tried.
        host: String,
    },

    /// Something answered at the address, but not as a Samsung monitor would.
    #[error("{host} did not identify itself as a Samsung monitor")]
    NotAMonitor {
        /// The host that was asked.
        host: String,
    },

    /// The prompt on the Monitor was declined, or nobody answered it in time.
    #[error("the Pairing request was not approved on the Monitor")]
    PairingDenied,

    /// The Monitor refused the access token of an existing Pairing.
    #[error("the Monitor no longer accepts this computer's Pairing")]
    PairingRejected,

    /// There is no Pairing with the Monitor that was named.
    #[error("this computer is not paired with that Monitor")]
    NotPaired,

    /// The Monitor is paired, but its access token is missing from the credential store.
    #[error("the access token for this Monitor is missing from the credential store")]
    MissingToken,

    /// The certificate differs from the one seen when the Pairing was made.
    #[error("the Monitor presented a different certificate than it did when it was paired")]
    CertificateMismatch,

    /// The Monitor understood the request and answered with an error.
    #[error("the Monitor answered `{method}` with error {code}: {message}")]
    Rpc {
        /// The IP Control method that was called.
        method: String,
        /// The JSON-RPC error code.
        code: i64,
        /// The Monitor's own description of the error.
        message: String,
    },

    /// The Monitor answered with something that is not a valid IP Control reply.
    #[error("the Monitor sent an answer that could not be understood: {0}")]
    UnexpectedResponse(String),

    /// A Brightness outside the Monitor's scale.
    #[error("Brightness must be between 0 and {max}, got {value}")]
    BrightnessOutOfRange {
        /// The rejected value.
        value: i64,
        /// The top of the Monitor's scale.
        max: u8,
    },

    /// The Monitor has no such Capability. Other models do.
    #[error("this Monitor does not have {capability}")]
    MissingCapability {
        /// The Capability's name.
        capability: &'static str,
    },

    /// The Monitor has the Capability but will not report or change it right now.
    #[error("{capability} is not available on the Monitor right now")]
    Unavailable {
        /// The Capability's name.
        capability: &'static str,
    },

    /// The Monitor did not accept a value for a Capability it has.
    #[error("the Monitor did not accept {value} for {capability} (it answered: {message})")]
    Refused {
        /// The Capability's name.
        capability: &'static str,
        /// The value that was sent.
        value: String,
        /// The JSON-RPC error code the Monitor answered with.
        code: i64,
        /// The Monitor's own description of the error.
        message: String,
    },

    /// The Monitor reports a range at a value outside the scale SammyDeck expects
    /// for it, so a step from there has nowhere sensible to land. Nothing was sent.
    #[error(
        "the Monitor reports {capability} at {value}, outside the {min} to {max} SammyDeck \
         expects, so it was not moved"
    )]
    OffTheScale {
        /// The Capability's name.
        capability: &'static str,
        /// The value the Monitor reported.
        value: i64,
        /// The bottom of the expected scale.
        min: i64,
        /// The top of the expected scale.
        max: i64,
    },

    /// A value that is not one the Capability can have. Nothing was sent.
    #[error("{0}")]
    InvalidValue(String),

    /// A file under the configuration directory could not be read or written.
    #[error("could not read or write {path}")]
    Storage {
        /// The file or directory involved.
        path: PathBuf,
        /// The underlying I/O failure.
        #[source]
        source: std::io::Error,
    },

    /// A file under the configuration directory has unexpected contents.
    #[error("{path} is not a valid SammyDeck file")]
    CorruptStore {
        /// The file that could not be parsed.
        path: PathBuf,
        /// The parse failure.
        #[source]
        source: serde_json::Error,
    },

    /// No configuration directory could be determined for the current user.
    #[error("could not determine where to keep SammyDeck's configuration")]
    NoConfigDir,

    /// The operating system's credential store refused an operation.
    #[error("the operating system's credential store failed: {0}")]
    Secrets(String),

    /// The local network could not be searched for Monitors.
    #[error("could not search the local network for Monitors: {0}")]
    Discovery(String),

    /// The operating system would not say, or change, whether SammyDeck
    /// launches at login.
    #[error("launch at login could not be read or changed: {0}")]
    LaunchAtLogin(String),

    /// TLS could not be set up.
    #[error("could not set up TLS")]
    Tls(#[from] rustls::Error),

    /// The HTTP client could not be built.
    #[error("could not set up the HTTP client")]
    HttpClient(#[source] reqwest::Error),
}

/// A `Result` whose error is [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
