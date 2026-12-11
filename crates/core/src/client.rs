use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::brightness::Brightness;
use crate::device_info::MonitorInfo;
use crate::error::{Error, Result};
use crate::rpc::{self, Reply};
use crate::tls::{Fingerprint, PinnedCertificate};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// Where a Monitor is reached on the local network.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Address {
    /// IP address or host name.
    pub host: String,
    /// Port of IP Control (HTTPS). Only differs from the default against a fake Monitor.
    #[serde(default = "Address::default_ip_control_port")]
    pub ip_control_port: u16,
    /// Port of the device-info endpoint (HTTP). Only differs from the default
    /// against a fake Monitor.
    #[serde(default = "Address::default_device_info_port")]
    pub device_info_port: u16,
}

impl Address {
    /// The port every real Monitor serves IP Control on.
    pub const IP_CONTROL_PORT: u16 = 1516;
    /// The port every real Monitor serves device info on.
    pub const DEVICE_INFO_PORT: u16 = 8001;

    /// A Monitor at `host`, on the standard ports.
    pub fn new(host: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            ip_control_port: Self::IP_CONTROL_PORT,
            device_info_port: Self::DEVICE_INFO_PORT,
        }
    }

    fn default_ip_control_port() -> u16 {
        Self::IP_CONTROL_PORT
    }

    fn default_device_info_port() -> u16 {
        Self::DEVICE_INFO_PORT
    }
}

/// The secret a Monitor hands out when a Pairing is approved.
#[derive(Clone, PartialEq, Eq)]
pub struct AccessToken(String);

impl AccessToken {
    /// Wraps a token read back from storage.
    pub fn new(token: impl Into<String>) -> Self {
        Self(token.into())
    }

    /// The token itself, for sending to the Monitor or writing to storage.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AccessToken {
    // Tokens must not end up in logs or error messages.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccessToken(..)")
    }
}

/// What a Monitor grants when a Pairing is approved.
#[derive(Clone, Debug)]
pub struct GrantedPairing {
    /// The token to present from now on.
    pub token: AccessToken,
    /// The certificate the Monitor presented, to be required from now on.
    pub fingerprint: Fingerprint,
}

/// Talks to one Monitor over the local network.
#[derive(Debug)]
pub struct MonitorClient {
    address: Address,
    http: reqwest::Client,
    certificate: Arc<PinnedCertificate>,
}

impl MonitorClient {
    /// Prepares to talk to the Monitor at `address`.
    ///
    /// With `pinned` set, IP Control is only spoken to a peer presenting exactly
    /// that certificate. Without it any certificate is accepted, which is only
    /// appropriate while pairing.
    pub fn new(address: Address, pinned: Option<Fingerprint>) -> Result<Self> {
        let certificate = PinnedCertificate::new(pinned);
        let http = reqwest::Client::builder()
            .tls_backend_preconfigured(certificate.client_config()?)
            .http1_only()
            // The Monitor matches header names by their exact spelling and answers
            // 400 to `accept:` or `content-length:`; it has to be `Accept:`.
            .http1_title_case_headers()
            // A Monitor is on the local network; a system proxy would never reach it.
            .no_proxy()
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .map_err(Error::HttpClient)?;
        Ok(Self {
            address,
            http,
            certificate,
        })
    }

    /// The address this client talks to.
    pub fn address(&self) -> &Address {
        &self.address
    }

    /// Asks the Monitor who it is. Works without a Pairing.
    pub async fn info(&self) -> Result<MonitorInfo> {
        let url = format!(
            "http://{}:{}/api/v2/",
            self.address.host, self.address.device_info_port
        );
        let response = self
            .http
            .get(url)
            .timeout(REQUEST_TIMEOUT)
            .send()
            .await
            .map_err(|source| self.unreachable(source))?;
        let body = response
            .bytes()
            .await
            .map_err(|source| self.unreachable(source))?;
        MonitorInfo::parse(&body).ok_or_else(|| Error::NotAMonitor {
            host: self.address.host.clone(),
        })
    }

    /// Asks the Monitor for a Pairing and waits up to `wait` for someone to
    /// approve the prompt it shows on its screen.
    pub async fn request_pairing(&self, wait: Duration) -> Result<GrantedPairing> {
        let granted = match self.call("createAccessToken", None, wait).await {
            Ok(granted) => granted,
            // The Monitor keeps the request open while the prompt is on screen,
            // so running out of time means nobody approved it.
            Err(Error::Unreachable { source, .. })
                if source.is_timeout() && !source.is_connect() =>
            {
                return Err(Error::PairingDenied);
            }
            Err(Error::Rpc { .. }) => return Err(Error::PairingDenied),
            Err(other) => return Err(other),
        };
        let token = granted
            .get("AccessToken")
            .and_then(Value::as_str)
            .filter(|token| !token.is_empty())
            .ok_or(Error::PairingDenied)?;
        let fingerprint = self.certificate.observed().ok_or_else(|| {
            Error::UnexpectedResponse(
                "the Monitor answered without presenting a certificate".into(),
            )
        })?;
        Ok(GrantedPairing {
            token: AccessToken::new(token),
            fingerprint,
        })
    }

    /// Reads the Monitor's Brightness.
    pub async fn brightness(&self, token: &AccessToken) -> Result<Brightness> {
        let reply = self.call_paired("backlightControl", token, None).await?;
        brightness_in(&reply)
    }

    /// Changes the Monitor's Brightness and returns the value the Monitor reports back.
    pub async fn set_brightness(
        &self,
        token: &AccessToken,
        brightness: Brightness,
    ) -> Result<Brightness> {
        let change = ("backlight", Value::from(brightness.value()));
        let reply = self
            .call_paired("backlightControl", token, Some(change))
            .await?;
        brightness_in(&reply)
    }

    /// Calls a method that needs a Pairing, optionally changing one field.
    async fn call_paired(
        &self,
        method: &str,
        token: &AccessToken,
        change: Option<(&str, Value)>,
    ) -> Result<Map<String, Value>> {
        let mut params = Map::new();
        params.insert("AccessToken".to_owned(), Value::from(token.expose()));
        if let Some((field, value)) = change {
            params.insert(field.to_owned(), value);
        }
        match self.call(method, Some(&params), REQUEST_TIMEOUT).await {
            // A Monitor answers a token it does not know with a bare parse error.
            // The request itself is well-formed, so the token is what it objected to.
            Err(Error::Rpc { code, .. })
                if code == rpc::PARSE_ERROR || code == rpc::UNAUTHORIZED =>
            {
                Err(Error::PairingRejected)
            }
            other => other,
        }
    }

    async fn call(
        &self,
        method: &str,
        params: Option<&Map<String, Value>>,
        timeout: Duration,
    ) -> Result<Map<String, Value>> {
        let url = format!(
            "https://{}:{}/",
            self.address.host, self.address.ip_control_port
        );
        let response = self
            .http
            .post(url)
            // The Monitor answers 400 to any other Accept value, and to a request
            // without a Content-Type.
            .header(reqwest::header::ACCEPT, "application/json")
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .timeout(timeout)
            .body(rpc::request_body(method, params))
            .send()
            .await
            .map_err(|source| self.unreachable(source))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|source| self.unreachable(source))?;
        match rpc::parse_reply(&body) {
            Ok(Reply::Result(result)) => Ok(result),
            Ok(Reply::Error { code, message }) => Err(Error::Rpc {
                method: method.to_owned(),
                code,
                message,
            }),
            Err(body) => Err(Error::UnexpectedResponse(format!("HTTP {status}: {body}"))),
        }
    }

    fn unreachable(&self, source: reqwest::Error) -> Error {
        if self.certificate.take_mismatch() {
            return Error::CertificateMismatch;
        }
        Error::Unreachable {
            host: self.address.host.clone(),
            source,
        }
    }
}

fn brightness_in(reply: &Map<String, Value>) -> Result<Brightness> {
    let value = reply
        .get("backlight")
        .and_then(rpc::integer)
        .ok_or_else(|| Error::UnexpectedResponse(Value::Object(reply.clone()).to_string()))?;
    Brightness::new(value)
        .map_err(|_| Error::UnexpectedResponse(format!("Brightness {value} is off the scale")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_does_not_reveal_the_access_token() {
        let token = AccessToken::new("s3cret");

        assert_eq!(format!("{token:?}"), "AccessToken(..)");
    }

    #[test]
    fn address_uses_the_standard_ports_unless_told_otherwise() {
        let address: Address = serde_json::from_str(r#"{"host":"192.168.1.9"}"#).unwrap();

        assert_eq!(address, Address::new("192.168.1.9"));
    }
}
