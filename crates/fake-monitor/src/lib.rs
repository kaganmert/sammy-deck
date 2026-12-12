//! A stand-in for a Samsung smart monitor.
//!
//! It serves the two things SammyDeck talks to on a real Monitor: device info
//! over HTTP, and IP Control (JSON-RPC over HTTPS with a certificate no authority
//! vouches for). It can also announce itself over mDNS, so that it is found the
//! way a real Monitor is. Tests run against it, and so can anyone without the
//! hardware.
//!
//! Its answers copy what a ViewFinity S9 (LS27C902) was observed to send,
//! including the odd ones:
//!
//! - HTTP header names are matched exactly as written. `Host`, `Accept`,
//!   `Content-Type` and `Content-Length` must be spelled like that; a request
//!   with `accept:` or `content-length:` gets an empty HTTP 400. This is why
//!   the IP Control endpoint is a hand-written HTTP server: an ordinary one
//!   folds header names to lowercase before the application can look.
//! - anything but `Accept: application/json` gets an empty HTTP 400;
//! - a missing or unknown access token gets a bare
//!   `{"code": -32700, "message": "Parse error"}` with HTTP 200, not an
//!   "unauthorized" error;
//! - only the most recently granted access token is honoured: approving a new
//!   pairing ends the previous one. This was observed with both pairings made
//!   from the same computer. Whether a pairing from a different computer ends it
//!   too is not known; the fake assumes it does;
//! - `id` comes back as a string;
//! - a value written as a string is accepted and echoed back as a string;
//! - a method that does not exist is answered with "Method not found", one that
//!   exists but will not answer right now with "Server error", and one that
//!   needs a parameter it did not get with "Invalid params".
//!
//! It has the methods that answered on the S9, starting from the values the S9
//! reported: see [`observed_capabilities`].
//!
//! Not observed on a real Monitor, and made up here:
//!
//! - what it answers when the pairing prompt is declined (a server error);
//! - which values it accepts when written to. Only Brightness was ever written
//!   on the S9. The ranges are the ones Samsung's menus are known to use, and
//!   the lists of words are invented so that a refusal can be tested;
//! - what it answers to a value it does not accept (a server error).

use std::collections::BTreeSet;
use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket};
use tokio::task::{JoinHandle, JoinSet};
use tokio_rustls::TlsAcceptor;

const MAX_REQUEST_HEAD: usize = 64 * 1024;
const PARSE_ERROR: (i64, &str) = (-32700, "Parse error");
const METHOD_NOT_FOUND: (i64, &str) = (-32601, "Method not found");
const SERVER_ERROR: (i64, &str) = (-32002, "Server error");
const INVALID_PARAMS: (i64, &str) = (-32602, "Invalid params");

/// Methods the S9 has but answered with a server error when read.
const REFUSING_METHODS: &[&str] = &[
    "colorToneControl",
    "colorSpaceControl",
    "localDimmingControl",
    "peakBrightnessControl",
    "filmModeControl",
    "artModeControl",
    "directChannelControl",
    "colorBoosterControl",
];

/// Methods the S9 has but that need a parameter to do anything.
const METHODS_NEEDING_PARAMETERS: &[&str] = &[
    "remoteKeyControl",
    "volumeUpDnControl",
    "channelUpDnControl",
];

/// What a Capability of the fake can be written to.
#[derive(Debug)]
enum Accepts {
    Range(i64, i64),
    OneOf(&'static [&'static str]),
}

/// One thing the monitor reports and lets be changed.
#[derive(Debug)]
struct FakeCapability {
    method: &'static str,
    field: &'static str,
    value: Value,
    accepts: Accepts,
}

/// The Capabilities that answered on a ViewFinity S9, with the values it reported.
fn observed_capabilities(brightness: u8) -> Vec<FakeCapability> {
    let range = |method, field, value: i64, min, max| FakeCapability {
        method,
        field,
        value: json!(value),
        accepts: Accepts::Range(min, max),
    };
    let words = |method, field, value: &str, accepted| FakeCapability {
        method,
        field,
        value: json!(value),
        accepts: Accepts::OneOf(accepted),
    };
    vec![
        range(
            "backlightControl",
            "backlight",
            i64::from(brightness),
            0,
            50,
        ),
        range("contrastControl", "contrast", 50, 0, 50),
        range("brightnessControl", "brightness", 0, -5, 5),
        range("sharpnessControl", "sharpness", 10, 0, 20),
        range("colorControl", "color", 25, 0, 50),
        range("tintControl", "tint", 0, -15, 15),
        words(
            "pictureModeControl",
            "pictureMode",
            "Gen_327714",
            &["Gen_327714", "Gen_327715", "Gen_327716"],
        ),
        words(
            "pictureSizeControl",
            "pictureSize",
            "16:9",
            &["16:9", "4:3", "Custom"],
        ),
        words("gameModeControl", "gameMode", "Off", &["Off", "On", "Auto"]),
        words(
            "contrastEnhancerControl",
            "contrastEnhancer",
            "Off",
            &["Off", "Low", "High"],
        ),
        words(
            "autoMotionPlusControl",
            "autoMotionPlus",
            "Off",
            &["Off", "Auto", "Custom"],
        ),
        words(
            "digitalCleanViewControl",
            "digitalCleanView",
            "Off",
            &["Off", "Auto", "Low"],
        ),
        words(
            "brightnessOptimizationControl",
            "brightnessOptimization",
            "Off",
            &["Off", "On"],
        ),
        words(
            "motionLightingControl",
            "motionLighting",
            "Off",
            &["Off", "On"],
        ),
        words(
            "autoPowerOffControl",
            "autoPowerOff",
            "4H",
            &["Off", "4H", "6H", "8H"],
        ),
        range("directVolumeControl", "volume", 15, 0, 100),
        words("muteControl", "mute", "muteOff", &["muteOn", "muteOff"]),
        words(
            "soundModeControl",
            "soundMode",
            "Standard",
            &["Standard", "Adaptive", "Amplify"],
        ),
        words(
            "speakerSelectControl",
            "speakerSelect",
            "Internal",
            &["Internal", "External"],
        ),
        words(
            "inputSourceControl",
            "inputSource",
            "Display Port",
            &["Display Port", "HDMI1", "HDMI2"],
        ),
        words("powerControl", "power", "powerOn", &["powerOn", "powerOff"]),
    ]
}
const BAD_REQUEST: &[u8] = b"HTTP/1.1 400 Bad Request\r\nContent-Type: text/xml; charset=\"utf-8\"\r\nContent-Length: 0\r\n\r\n";

/// An mDNS port for one test to announce and search on, so that it sees neither
/// the fake monitors of other tests nor the real monitors on the network. No two
/// calls in a process return the same port.
pub fn unused_mdns_port() -> u16 {
    static HANDED_OUT: Mutex<BTreeSet<u16>> = Mutex::new(BTreeSet::new());
    let mut handed_out = HANDED_OUT.lock().unwrap_or_else(PoisonError::into_inner);
    loop {
        // The system picks a port nothing is bound to. It may pick the same one
        // again once the socket is closed, hence the list.
        let port = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|socket| socket.local_addr())
            .map(|address| address.port());
        if let Ok(port) = port
            && handed_out.insert(port)
        {
            return port;
        }
    }
}

/// How a [`FakeMonitor`] starts out.
#[derive(Clone, Debug)]
pub struct Options {
    /// The identifier the monitor reports.
    pub id: String,
    /// The name the monitor reports. Sent HTML-escaped, as a real one does.
    pub name: String,
    /// The model code the monitor reports.
    pub model: String,
    /// Brightness at start, on the monitor's scale of 0 to 50.
    pub brightness: u8,
    /// Whether the imaginary person in front of the monitor approves pairing prompts.
    pub approves_pairing: bool,
    /// Whether IP Remote is turned on in the monitor's network settings. With
    /// it off the monitor still says who it is and is found on the network,
    /// and nothing answers on its IP Control port.
    pub ip_remote: bool,
    /// Port for IP Control; 0 picks a free one.
    pub ip_control_port: u16,
    /// Port for device info; 0 picks a free one.
    pub device_info_port: u16,
    /// The mDNS port to announce the monitor on, if it is to be found on the
    /// network at all. A real monitor uses 5353. A test picks a port of its own,
    /// which keeps what it announces apart from everything else on the network.
    pub mdns_port: Option<u16>,
    /// The certificate to present. `None` generates one for this monitor alone.
    /// Take another monitor's with [`FakeMonitor::certificate`] to model
    /// monitors that all ship with the same one.
    pub certificate: Option<Certificate>,
    /// Methods this monitor does not have, though the S9 does: another model.
    pub missing: Vec<String>,
    /// Methods this monitor has, though the S9 does not, each with what it
    /// answers when read: another model again.
    pub also_answers: Vec<(String, Value)>,
    /// Methods this monitor has, though the S9 does not, that answer a read
    /// with this error code.
    pub also_fails: Vec<(String, i64)>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            id: "uuid:00000000-fa4e-0000-0000-000000000001".to_owned(),
            name: "27\" Fake Monitor".to_owned(),
            model: "LS27C902PAUXUF".to_owned(),
            brightness: 25,
            approves_pairing: true,
            ip_remote: true,
            ip_control_port: 0,
            device_info_port: 0,
            mdns_port: None,
            certificate: None,
            missing: Vec::new(),
            also_answers: Vec::new(),
            also_fails: Vec::new(),
        }
    }
}

#[derive(Debug)]
struct Inner {
    options: Options,
    capabilities: Vec<FakeCapability>,
    /// The one access token currently honoured.
    token: Option<String>,
    pairings_granted: usize,
    ip_control_requests: usize,
    fields_beyond_the_token: Vec<String>,
    /// Every value a request carried for a field, in the order they arrived.
    written: Vec<(String, Value)>,
    /// How long the monitor takes over each IP Control request.
    answering_time: Duration,
    /// Methods the monitor has and refuses for now.
    refusing: Vec<String>,
    /// Whether requests are taken and left unanswered.
    hanging_up: bool,
}

type Shared = Arc<Mutex<Inner>>;

/// A running fake monitor. It stops when dropped.
pub struct FakeMonitor {
    inner: Shared,
    /// Kept for the monitor's whole life: a monitor that moves to another
    /// address presents the certificate it always did.
    certificate: Certificate,
    listening: Listening,
}

impl fmt::Debug for FakeMonitor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeMonitor")
            .field("ip_control_port", &self.listening.ip_control_port)
            .field("device_info_port", &self.listening.device_info_port)
            .finish_non_exhaustive()
    }
}

impl FakeMonitor {
    /// Starts a fake monitor on the loopback interface.
    pub async fn start(options: Options) -> io::Result<Self> {
        let certificate = match options.certificate.clone() {
            Some(certificate) => certificate,
            None => Certificate::generate()?,
        };
        let (ip_control_port, device_info_port) =
            (options.ip_control_port, options.device_info_port);
        let inner = Arc::new(Mutex::new(Inner {
            capabilities: observed_capabilities(options.brightness),
            options,
            token: None,
            pairings_granted: 0,
            ip_control_requests: 0,
            fields_beyond_the_token: Vec::new(),
            written: Vec::new(),
            answering_time: Duration::ZERO,
            refusing: Vec::new(),
            hanging_up: false,
        }));
        let listening =
            Listening::start(&inner, &certificate, ip_control_port, device_info_port).await?;
        Ok(Self {
            inner,
            certificate,
            listening,
        })
    }

    /// Moves the monitor to other ports, as a real one moves to another IP address
    /// when the network hands it a new one. It stays the same monitor: same id,
    /// same certificate, same pairing. Nothing answers at the old ports afterwards.
    pub async fn move_to_another_address(&mut self) -> io::Result<()> {
        // Started before the old one stops, so the ports are sure to differ.
        let moved = Listening::start(&self.inner, &self.certificate, 0, 0).await?;
        std::mem::replace(&mut self.listening, moved).stop().await;
        Ok(())
    }

    /// The certificate the monitor presents, for giving to another fake monitor.
    pub fn certificate(&self) -> Certificate {
        self.certificate.clone()
    }

    /// The host to reach the fake monitor at.
    pub fn host(&self) -> &'static str {
        "127.0.0.1"
    }

    /// The port IP Control is served on.
    pub fn ip_control_port(&self) -> u16 {
        self.listening.ip_control_port
    }

    /// The port device info is served on.
    pub fn device_info_port(&self) -> u16 {
        self.listening.device_info_port
    }

    /// The monitor's current Brightness.
    pub fn brightness(&self) -> u8 {
        self.reported("backlight")
            .as_u64()
            .and_then(|value| u8::try_from(value).ok())
            .unwrap_or_default()
    }

    /// What the monitor currently reports for the field of that name, such as
    /// `contrast` or `pictureMode`. Null for a field it does not have.
    pub fn reported(&self, field: &str) -> Value {
        self.lock()
            .capabilities
            .iter()
            .find(|capability| capability.field == field)
            .map_or(Value::Null, |capability| capability.value.clone())
    }

    /// Everything the monitor currently reports, by field.
    pub fn everything_reported(&self) -> Value {
        let inner = self.lock();
        Value::Object(
            inner
                .capabilities
                .iter()
                .map(|capability| (capability.field.to_owned(), capability.value.clone()))
                .collect(),
        )
    }

    /// Changes Brightness behind SammyDeck's back, as the remote control would.
    pub fn set_brightness(&self, brightness: u8) {
        self.set_reported("backlight", json!(brightness));
    }

    /// Makes the monitor report `value` for the field of that name from now on,
    /// whether or not it would accept that value when written to. This is how a
    /// test stands in for a model that answers differently from the S9.
    pub fn set_reported(&self, field: &str, value: Value) {
        let mut inner = self.lock();
        if let Some(capability) = inner
            .capabilities
            .iter_mut()
            .find(|capability| capability.field == field)
        {
            capability.value = value;
        }
    }

    /// Makes the monitor refuse a method it has from now on, read or written,
    /// the way the S9 refuses some of its methods depending on what it is
    /// showing.
    pub fn refuse(&self, method: &str) {
        self.lock().refusing.push(method.to_owned());
    }

    /// Makes the monitor take each IP Control request from now on and close the
    /// connection without an answer, as a monitor that loses power or the
    /// network does to a request it was still holding.
    pub fn hang_up(&self) {
        self.lock().hanging_up = true;
    }

    /// Makes the monitor stop honouring the access token it handed out.
    pub fn revoke_pairing(&self) {
        self.lock().token = None;
    }

    /// Whether the monitor has granted a pairing that it still honours.
    pub fn is_paired(&self) -> bool {
        self.lock().token.is_some()
    }

    /// Every parameter an IP Control request has carried besides the access
    /// token, by name: `method.field`. A request that only reads carries none,
    /// so this stays empty for as long as nothing tried to change anything, on
    /// whatever method.
    pub fn fields_beyond_the_token(&self) -> Vec<String> {
        self.lock().fields_beyond_the_token.clone()
    }

    /// Every value that requests carried for the field of that name, such as
    /// `backlight`, in the order they arrived, whether or not the monitor
    /// accepted them.
    pub fn written(&self, field: &str) -> Vec<Value> {
        self.lock()
            .written
            .iter()
            .filter(|(written, _)| written == field)
            .map(|(_, value)| value.clone())
            .collect()
    }

    /// Makes the monitor take this long over every IP Control request from now
    /// on. A real one takes a while; a test uses this to have requests overlap.
    pub fn answer_after(&self, time: Duration) {
        self.lock().answering_time = time;
    }

    /// How many IP Control requests have reached the monitor, whatever their outcome.
    /// A connection refused during the TLS handshake never becomes a request.
    pub fn ip_control_requests(&self) -> usize {
        self.lock().ip_control_requests
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        lock(&self.inner)
    }
}

/// The monitor's presence at one address: its two servers and its announcement.
struct Listening {
    ip_control_port: u16,
    device_info_port: u16,
    servers: [JoinHandle<()>; 2],
    announcement: Option<Announcement>,
}

impl Listening {
    /// Starts serving on the given ports; 0 picks a free one.
    async fn start(
        inner: &Shared,
        certificate: &Certificate,
        ip_control_port: u16,
        device_info_port: u16,
    ) -> io::Result<Self> {
        let options = lock(inner).options.clone();
        // Bound either way, so that the port stays this monitor's. With IP
        // Remote off nothing listens on it, and a connection is refused.
        let ip_control = TcpSocket::new_v4()?;
        #[cfg(not(windows))]
        ip_control.set_reuseaddr(true)?;
        ip_control.bind((Ipv4Addr::LOCALHOST, ip_control_port).into())?;
        let ip_control_port = ip_control.local_addr()?.port();
        let device_info = TcpListener::bind((Ipv4Addr::LOCALHOST, device_info_port)).await?;
        let device_info_port = device_info.local_addr()?.port();
        let announcement = options
            .mdns_port
            .map(|mdns_port| announce(&options, mdns_port, ip_control_port, device_info_port))
            .transpose()?;

        let ip_control_server = if options.ip_remote {
            tokio::spawn(serve_ip_control(
                ip_control.listen(1024)?,
                certificate.0.clone(),
                inner.clone(),
            ))
        } else {
            tokio::spawn(async move {
                // Held, and never listened on, until the monitor stops.
                let _held = ip_control;
                std::future::pending::<()>().await;
            })
        };
        let device_info_app = Router::new()
            .route("/api/v2/", get(device_info_request))
            .with_state(inner.clone());
        let device_info_server = tokio::spawn(async move {
            // Runs until the task is aborted; there is nobody to report an error to.
            let _ = axum::serve(device_info, device_info_app).await;
        });

        Ok(Self {
            ip_control_port,
            device_info_port,
            servers: [ip_control_server, device_info_server],
            announcement,
        })
    }

    /// Stops serving and waits until the ports are free and the announcement is
    /// withdrawn.
    async fn stop(mut self) {
        for server in &mut self.servers {
            server.abort();
            // An aborted task ends with an error by design.
            let _ = server.await;
        }
        if let Some(announcement) = self.announcement.take() {
            announcement.withdraw().await;
        }
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        for server in &self.servers {
            server.abort();
        }
    }
}

fn lock(inner: &Shared) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Announces the monitor the way a real one does: as a `_samsungmsf._tcp` service
/// named after its id, on the port of its device-info endpoint.
///
/// Two things differ from a real monitor. The announcement only goes out on the
/// loopback interface, where the fake listens. And it carries an `ipControlPort`
/// entry, because a fake serves IP Control on whatever port is free while a real
/// monitor always uses 1516 and has no reason to say so.
fn announce(
    options: &Options,
    mdns_port: u16,
    ip_control_port: u16,
    device_info_port: u16,
) -> io::Result<Announcement> {
    let entries = [
        ("id", options.id.clone()),
        ("remote", "1.0".to_owned()),
        ("ve", "2.0.25".to_owned()),
        ("md", "Samsung Smart TV".to_owned()),
        ("fn", escaped(&options.name)),
        ("se", format!("http://127.0.0.1:{device_info_port}/api/v2/")),
        ("ipControlPort", ip_control_port.to_string()),
    ];
    let mut service = ServiceInfo::new(
        "_samsungmsf._tcp.local.",
        &options.id,
        &format!("fake-monitor-{device_info_port}.local."),
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        device_info_port,
        &entries[..],
    )
    .map_err(io::Error::other)?;
    service.set_interfaces(vec![IfKind::LoopbackV4]);
    let daemon = ServiceDaemon::new_with_port(mdns_port).map_err(io::Error::other)?;
    daemon.register(service).map_err(io::Error::other)?;
    Ok(Announcement(daemon))
}

/// A running mDNS announcement, withdrawn when dropped.
struct Announcement(ServiceDaemon);

impl Announcement {
    /// Stops announcing and waits until that has taken effect.
    async fn withdraw(self) {
        if let Ok(stopped) = self.0.shutdown() {
            let _ = stopped.recv_async().await;
        }
    }
}

impl Drop for Announcement {
    fn drop(&mut self) {
        // Nothing useful can be done if it refuses to stop.
        let _ = self.0.shutdown();
    }
}

/// The name as a real monitor sends it: HTML-escaped.
fn escaped(name: &str) -> String {
    name.replace('&', "&amp;").replace('"', "&quot;")
}

/// The certificate a fake monitor presents on IP Control, with its key.
#[derive(Clone)]
pub struct Certificate(TlsAcceptor);

impl fmt::Debug for Certificate {
    // The key is not for printing.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Certificate(..)")
    }
}

impl Certificate {
    /// A freshly generated self-signed certificate.
    pub fn generate() -> io::Result<Self> {
        tls_acceptor().map(Self)
    }
}

fn tls_acceptor() -> io::Result<TlsAcceptor> {
    let certified = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_owned()])
        .map_err(io::Error::other)?;
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(
        certified.signing_key.serialize_der(),
    ));
    // Same provider as SammyDeck itself; see `crypto_provider` in sammy-deck-core.
    #[expect(
        deprecated,
        reason = "post-quantum key exchange is moot for a TLS 1.2 stand-in"
    )]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .with_no_client_auth()
        .with_single_cert(vec![certified.cert.der().clone()], key)
        .map_err(io::Error::other)?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}

async fn device_info_request(State(inner): State<Shared>) -> Response {
    let inner = lock(&inner);
    let options = &inner.options;
    let name = escaped(&options.name);
    axum::Json(json!({
        "device": {
            "OS": "Tizen",
            "PowerState": "on",
            "TokenAuthSupport": "true",
            "id": options.id,
            "modelName": options.model,
            "name": name,
            "networkType": "wireless",
            "type": "Samsung SmartTV",
        },
        "id": options.id,
        "name": name,
        "type": "Samsung SmartTV",
        "version": "2.0.25",
    }))
    .into_response()
}

async fn serve_ip_control(listener: TcpListener, acceptor: TlsAcceptor, inner: Shared) {
    // Open connections end when the server does, as they do when a real monitor
    // leaves an address.
    let mut connections = JoinSet::new();
    loop {
        let Ok((connection, _)) = listener.accept().await else {
            continue;
        };
        while connections.try_join_next().is_some() {}
        let acceptor = acceptor.clone();
        let inner = inner.clone();
        connections.spawn(async move {
            if let Ok(mut connection) = acceptor.accept(connection).await {
                serve_connection(&mut connection, &inner).await;
                let _ = connection.shutdown().await;
            }
        });
    }
}

/// Answers requests on one connection until the peer leaves or sends something
/// that cannot be answered.
async fn serve_connection<S: AsyncRead + AsyncWrite + Unpin>(connection: &mut S, inner: &Shared) {
    while let Some(request) = read_request(connection).await {
        lock(inner).ip_control_requests += 1;
        let Some(body) = request.ip_control_body() else {
            // The body, if any, was not read, so the connection cannot be reused.
            let _ = connection.write_all(BAD_REQUEST).await;
            return;
        };
        if lock(inner).hanging_up {
            return;
        }
        let answering_time = lock(inner).answering_time;
        tokio::time::sleep(answering_time).await;
        let reply = answer(&mut lock(inner), body).to_string();
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=\"utf-8\"\r\nContent-Length: {}\r\n\r\n{reply}",
            reply.len()
        );
        if connection.write_all(response.as_bytes()).await.is_err() {
            return;
        }
    }
}

struct HttpRequest {
    verb: String,
    path: String,
    /// Names exactly as they were sent.
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl HttpRequest {
    /// Looks a header up the way the real monitor does: by its exact spelling.
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(sent, _)| sent == name)
            .map(|(_, value)| value.as_str())
    }

    /// The JSON-RPC body, if this is a request the real monitor would accept.
    fn ip_control_body(&self) -> Option<&[u8]> {
        let acceptable = self.verb == "POST"
            && self.path == "/"
            && self.header("Host").is_some()
            && self.header("Accept") == Some("application/json")
            && self.header("Content-Type").is_some()
            && self.header("Content-Length").is_some();
        acceptable.then_some(self.body.as_slice())
    }
}

async fn read_request<S: AsyncRead + Unpin>(connection: &mut S) -> Option<HttpRequest> {
    let mut received = Vec::new();
    let head_end = loop {
        if let Some(position) = received.windows(4).position(|window| window == b"\r\n\r\n") {
            break position;
        }
        if received.len() > MAX_REQUEST_HEAD || !read_more(connection, &mut received).await {
            return None;
        }
    };
    let head = std::str::from_utf8(&received[..head_end]).ok()?;
    let mut lines = head.split("\r\n");
    let mut request_line = lines.next()?.split(' ');
    let verb = request_line.next()?.to_owned();
    let path = request_line.next()?.to_owned();
    let headers: Vec<(String, String)> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_owned(), value.trim().to_owned()))
        .collect();
    let mut request = HttpRequest {
        verb,
        path,
        headers,
        body: received[head_end + 4..].to_vec(),
    };
    // A length sent as `content-length` is not seen, exactly as on the real monitor.
    let length = request
        .header("Content-Length")
        .and_then(|length| length.parse::<usize>().ok())
        .unwrap_or(0);
    while request.body.len() < length {
        if !read_more(connection, &mut request.body).await {
            return None;
        }
    }
    request.body.truncate(length);
    Some(request)
}

/// Appends whatever arrives next. False once the peer has gone.
async fn read_more<S: AsyncRead + Unpin>(connection: &mut S, into: &mut Vec<u8>) -> bool {
    let mut chunk = [0_u8; 4096];
    match connection.read(&mut chunk).await {
        Ok(read) if read > 0 => {
            into.extend_from_slice(&chunk[..read]);
            true
        }
        _ => false,
    }
}

fn answer(inner: &mut Inner, body: &[u8]) -> Value {
    let Ok(Value::Object(request)) = serde_json::from_slice::<Value>(body) else {
        return bare_error(PARSE_ERROR);
    };
    let Some(method) = request.get("method").and_then(Value::as_str) else {
        return bare_error(PARSE_ERROR);
    };
    // The id is echoed as a string whatever type it was sent as.
    let id = match request.get("id") {
        Some(Value::String(id)) => id.clone(),
        Some(id) => id.to_string(),
        None => String::new(),
    };

    if method == "createAccessToken" {
        // An empty `params` object is refused; the key has to be absent.
        if request.contains_key("params") {
            return bare_error(PARSE_ERROR);
        }
        if !inner.options.approves_pairing {
            return error(&id, SERVER_ERROR);
        }
        inner.pairings_granted += 1;
        let token = format!("fake-token-{}", inner.pairings_granted);
        // Replaces whichever token was honoured before.
        inner.token = Some(token.clone());
        return result(&id, json!({ "AccessToken": token }));
    }

    // Every other method needs the current token, checked before the method name is.
    let Some(Value::Object(params)) = request.get("params") else {
        return bare_error(PARSE_ERROR);
    };
    let known_token = params
        .get("AccessToken")
        .and_then(Value::as_str)
        .is_some_and(|token| inner.token.as_deref() == Some(token));
    if !known_token {
        return bare_error(PARSE_ERROR);
    }
    inner.fields_beyond_the_token.extend(
        params
            .keys()
            .filter(|field| *field != "AccessToken")
            .map(|field| format!("{method}.{field}")),
    );
    inner.written.extend(
        params
            .iter()
            .filter(|(field, _)| *field != "AccessToken")
            .map(|(field, value)| (field.clone(), value.clone())),
    );

    if inner
        .options
        .missing
        .iter()
        .any(|missing| missing == method)
    {
        return error(&id, METHOD_NOT_FOUND);
    }
    if inner.refusing.iter().any(|refused| refused == method) {
        return error(&id, SERVER_ERROR);
    }
    if let Some(capability) = inner
        .capabilities
        .iter_mut()
        .find(|capability| capability.method == method)
    {
        return read_or_write(capability, &id, params);
    }
    if let Some((_, answer)) = inner
        .options
        .also_answers
        .iter()
        .find(|(also, _)| also == method)
    {
        return result(&id, answer.clone());
    }
    if let Some((_, code)) = inner
        .options
        .also_fails
        .iter()
        .find(|(also, _)| also == method)
    {
        return error(&id, (*code, "Error"));
    }
    if REFUSING_METHODS.contains(&method) {
        return error(&id, SERVER_ERROR);
    }
    if METHODS_NEEDING_PARAMETERS.contains(&method) {
        return error(&id, INVALID_PARAMS);
    }
    error(&id, METHOD_NOT_FOUND)
}

/// Reports a capability, or changes it when the request carries its field.
fn read_or_write(capability: &mut FakeCapability, id: &str, params: &Map<String, Value>) -> Value {
    let Some(requested) = params.get(capability.field) else {
        return result(id, json!({ capability.field: capability.value }));
    };
    let accepted = match capability.accepts {
        Accepts::Range(min, max) => {
            let number = match requested {
                Value::Number(number) => number.as_i64(),
                Value::String(text) => text.parse().ok(),
                _ => None,
            };
            number
                .filter(|number| (min..=max).contains(number))
                .map(Value::from)
        }
        Accepts::OneOf(words) => requested
            .as_str()
            .filter(|word| words.contains(word))
            .map(Value::from),
    };
    match accepted {
        Some(value) => {
            capability.value = value;
            // Echoed in the form it was written in.
            result(id, json!({ capability.field: requested }))
        }
        None => error(id, SERVER_ERROR),
    }
}

fn result(id: &str, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error(id: &str, (code, message): (i64, &str)) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn bare_error((code, message): (i64, &str)) -> Value {
    json!({ "code": code, "message": message })
}
