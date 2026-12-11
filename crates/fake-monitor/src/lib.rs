//! A stand-in for a Samsung smart monitor.
//!
//! It serves the two things SammyDeck talks to on a real Monitor: device info
//! over HTTP, and IP Control (JSON-RPC over HTTPS with a certificate no authority
//! vouches for). Tests run against it, and so can anyone without the hardware.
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
//! - a value written as a string is accepted and echoed back as a string.
//!
//! What a real Monitor answers when the pairing prompt is declined has not been
//! observed. The fake answers with a server error.

use std::io;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::Router;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;

const MAX_BRIGHTNESS: i64 = 50;
const MAX_REQUEST_HEAD: usize = 64 * 1024;
const PARSE_ERROR: (i64, &str) = (-32700, "Parse error");
const METHOD_NOT_FOUND: (i64, &str) = (-32601, "Method not found");
const SERVER_ERROR: (i64, &str) = (-32002, "Server error");
const BAD_REQUEST: &[u8] = b"HTTP/1.1 400 Bad Request\r\nContent-Type: text/xml; charset=\"utf-8\"\r\nContent-Length: 0\r\n\r\n";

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
    /// Port for IP Control; 0 picks a free one.
    pub ip_control_port: u16,
    /// Port for device info; 0 picks a free one.
    pub device_info_port: u16,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            id: "uuid:00000000-fa4e-0000-0000-000000000001".to_owned(),
            name: "27\" Fake Monitor".to_owned(),
            model: "LS27C902PAUXUF".to_owned(),
            brightness: 25,
            approves_pairing: true,
            ip_control_port: 0,
            device_info_port: 0,
        }
    }
}

#[derive(Debug)]
struct Inner {
    options: Options,
    brightness: i64,
    /// The one access token currently honoured.
    token: Option<String>,
    pairings_granted: usize,
    ip_control_requests: usize,
}

type Shared = Arc<Mutex<Inner>>;

/// A running fake monitor. It stops when dropped.
#[derive(Debug)]
pub struct FakeMonitor {
    inner: Shared,
    ip_control_port: u16,
    device_info_port: u16,
    servers: [JoinHandle<()>; 2],
}

impl FakeMonitor {
    /// Starts a fake monitor on the loopback interface.
    pub async fn start(options: Options) -> io::Result<Self> {
        let ip_control = TcpListener::bind((Ipv4Addr::LOCALHOST, options.ip_control_port)).await?;
        let device_info =
            TcpListener::bind((Ipv4Addr::LOCALHOST, options.device_info_port)).await?;
        let ip_control_port = ip_control.local_addr()?.port();
        let device_info_port = device_info.local_addr()?.port();
        let inner = Arc::new(Mutex::new(Inner {
            brightness: i64::from(options.brightness),
            options,
            token: None,
            pairings_granted: 0,
            ip_control_requests: 0,
        }));

        let ip_control_server =
            tokio::spawn(serve_ip_control(ip_control, tls_acceptor()?, inner.clone()));
        let device_info_app = Router::new()
            .route("/api/v2/", get(device_info_request))
            .with_state(inner.clone());
        let device_info_server = tokio::spawn(async move {
            // Runs until the task is aborted; there is nobody to report an error to.
            let _ = axum::serve(device_info, device_info_app).await;
        });

        Ok(Self {
            inner,
            ip_control_port,
            device_info_port,
            servers: [ip_control_server, device_info_server],
        })
    }

    /// The host to reach the fake monitor at.
    pub fn host(&self) -> &'static str {
        "127.0.0.1"
    }

    /// The port IP Control is served on.
    pub fn ip_control_port(&self) -> u16 {
        self.ip_control_port
    }

    /// The port device info is served on.
    pub fn device_info_port(&self) -> u16 {
        self.device_info_port
    }

    /// The monitor's current Brightness.
    pub fn brightness(&self) -> u8 {
        u8::try_from(self.lock().brightness).unwrap_or_default()
    }

    /// Changes Brightness behind SammyDeck's back, as the remote control would.
    pub fn set_brightness(&self, brightness: u8) {
        self.lock().brightness = i64::from(brightness);
    }

    /// Makes the monitor stop honouring the access token it handed out.
    pub fn revoke_pairing(&self) {
        self.lock().token = None;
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

impl Drop for FakeMonitor {
    fn drop(&mut self) {
        for server in &self.servers {
            server.abort();
        }
    }
}

fn lock(inner: &Shared) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A freshly generated self-signed certificate, so every fake monitor has its own.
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
    let name = options.name.replace('&', "&amp;").replace('"', "&quot;");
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
    loop {
        let Ok((connection, _)) = listener.accept().await else {
            continue;
        };
        let acceptor = acceptor.clone();
        let inner = inner.clone();
        tokio::spawn(async move {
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

    match method {
        "backlightControl" => backlight(inner, &id, params),
        _ => error(&id, METHOD_NOT_FOUND),
    }
}

fn backlight(inner: &mut Inner, id: &str, params: &Map<String, Value>) -> Value {
    let Some(requested) = params.get("backlight") else {
        return result(id, json!({ "backlight": inner.brightness }));
    };
    let value = match requested {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    };
    match value {
        Some(value) if (0..=MAX_BRIGHTNESS).contains(&value) => {
            inner.brightness = value;
            // Echoed in the form it was written in.
            result(id, json!({ "backlight": requested }))
        }
        _ => error(id, SERVER_ERROR),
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
