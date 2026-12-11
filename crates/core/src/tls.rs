//! Certificate pinning for IP Control.
//!
//! A Monitor serves IP Control with a certificate no public authority vouches for,
//! so the system trust store cannot be used. Instead the certificate seen while
//! pairing is remembered, and every later connection must present the same one
//! before anything (in particular the access token) is sent.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, ClientConfig, DigitallySignedStruct, SignatureScheme};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The SHA-256 of a Monitor's certificate, as lowercase hex.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Fingerprint(String);

impl Fingerprint {
    pub(crate) fn of(certificate: &[u8]) -> Self {
        let digest = Sha256::digest(certificate);
        Self(digest.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Accepts exactly one certificate: the pinned one, or, while pairing, whichever
/// the Monitor presents (which is then remembered).
#[derive(Debug)]
pub(crate) struct PinnedCertificate {
    pinned: Option<Fingerprint>,
    observed: Mutex<Option<Fingerprint>>,
    mismatched: AtomicBool,
    provider: Arc<CryptoProvider>,
}

impl PinnedCertificate {
    pub(crate) fn new(pinned: Option<Fingerprint>) -> Arc<Self> {
        Arc::new(Self {
            pinned,
            observed: Mutex::new(None),
            mismatched: AtomicBool::new(false),
            provider: Arc::new(crypto_provider()),
        })
    }

    /// The certificate the Monitor presented on the most recent connection.
    pub(crate) fn observed(&self) -> Option<Fingerprint> {
        self.observed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Whether a connection was refused because of the pin since this was last asked.
    pub(crate) fn take_mismatch(&self) -> bool {
        self.mismatched.swap(false, Ordering::Relaxed)
    }

    pub(crate) fn client_config(self: &Arc<Self>) -> Result<ClientConfig, rustls::Error> {
        Ok(ClientConfig::builder_with_provider(self.provider.clone())
            .with_safe_default_protocol_versions()?
            .dangerous()
            .with_custom_certificate_verifier(self.clone())
            .with_no_client_auth())
    }
}

/// rustls deprecates `ring` for lacking post-quantum key exchange. A Monitor only
/// speaks TLS 1.2, where that does not apply, and `ring` builds on macOS and
/// Windows without the C toolchain and assembler the alternative needs.
#[expect(
    deprecated,
    reason = "post-quantum key exchange is moot against a TLS 1.2 peer"
)]
fn crypto_provider() -> CryptoProvider {
    rustls::crypto::ring::default_provider()
}

impl ServerCertVerifier for PinnedCertificate {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let presented = Fingerprint::of(end_entity);
        if self
            .pinned
            .as_ref()
            .is_some_and(|pinned| *pinned != presented)
        {
            self.mismatched.store(true, Ordering::Relaxed);
            return Err(rustls::Error::InvalidCertificate(
                CertificateError::ApplicationVerificationFailure,
            ));
        }
        *self.observed.lock().unwrap_or_else(PoisonError::into_inner) = Some(presented);
        Ok(ServerCertVerified::assertion())
    }

    // The handshake signature is still checked, so the peer must hold the private
    // key of the certificate it presented.
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_is_the_lowercase_hex_sha256() {
        assert_eq!(
            Fingerprint::of(b"abc").to_string(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
