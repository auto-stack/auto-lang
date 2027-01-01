use crate::store::{Package, Payload};
use crate::Error;
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct KeyPairFile {
    pub key_id: String,
    pub public_key_hex: String,
    pub pkcs8_hex: String,
}

impl KeyPairFile {
    pub fn generate(key_id: &str) -> Result<Self, Error> {
        if key_id.is_empty() || key_id.len() > 64 {
            return Err(Error::Trust("invalid key_id".into()));
        }
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng)
            .map_err(|_| Error::Trust("ed25519 keygen failed".into()))?;
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref())
            .map_err(|_| Error::Trust("ed25519 pkcs8 parse failed".into()))?;
        Ok(Self {
            key_id: key_id.to_string(),
            public_key_hex: hex_encode(pair.public_key().as_ref()),
            pkcs8_hex: hex_encode(pkcs8.as_ref()),
        })
    }

    pub fn load(path: &Path) -> Result<Self, Error> {
        let bytes = fs::read(path)?;
        serde_json::from_slice(&bytes).map_err(|err| Error::Trust(err.to_string()))
    }

    pub fn save(&self, path: &Path) -> Result<(), Error> {
        let bytes =
            serde_json::to_vec_pretty(self).map_err(|err| Error::Trust(err.to_string()))?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(path, bytes)?;
        Ok(())
    }

    pub fn sign(&self, message: &[u8]) -> Result<String, Error> {
        let pkcs8 = hex_decode(&self.pkcs8_hex)?;
        let pair = Ed25519KeyPair::from_pkcs8(&pkcs8)
            .map_err(|_| Error::Trust("invalid pkcs8 keypair".into()))?;
        Ok(hex_encode(pair.sign(message).as_ref()))
    }
}

pub fn verify_ed25519(pubkey_hex: &str, message: &[u8], sig_hex: &str) -> Result<(), Error> {
    let pubkey = hex_decode(pubkey_hex)?;
    let sig = hex_decode(sig_hex)?;
    UnparsedPublicKey::new(&ED25519, &pubkey)
        .verify(message, &sig)
        .map_err(|_| Error::Trust("invalid ed25519 signature".into()))
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct TrustConfig {
    #[serde(default)]
    pub policy_version: u64,
    #[serde(default)]
    pub require_signed: bool,
    #[serde(default)]
    pub publishers: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    pub revoked_publishers: BTreeSet<String>,
    #[serde(default)]
    pub revoked_keys: BTreeSet<String>,
    #[serde(default)]
    pub revoked_packages: BTreeSet<String>,
}

impl TrustConfig {
    pub fn add_publisher_key(
        &mut self,
        publisher: impl Into<String>,
        key_id: impl Into<String>,
        pubkey_hex: impl Into<String>,
    ) -> Result<(), Error> {
        let pubkey_hex = pubkey_hex.into();
        let decoded = hex_decode(&pubkey_hex)?;
        if decoded.len() != 32 {
            return Err(Error::Trust("ed25519 public key must be 32 bytes".into()));
        }
        self.publishers
            .entry(publisher.into())
            .or_default()
            .insert(key_id.into(), pubkey_hex);
        Ok(())
    }

    pub fn revoke_publisher(&mut self, publisher: impl Into<String>) {
        self.revoked_publishers.insert(publisher.into());
    }

    pub fn revoke_key(&mut self, publisher: &str, key_id: &str) {
        self.revoked_keys.insert(format!("{publisher}:{key_id}"));
    }

    pub fn revoke_package(&mut self, id: &str, version: &str) {
        self.revoked_packages.insert(format!("{id}@{version}"));
    }

    pub fn verify_package(&self, package: &Package) -> Result<(), Error> {
        let pkg_key = format!("{}@{}", package.id(), package.version());
        if self.revoked_packages.contains(&pkg_key) {
            return Err(Error::Permission(format!(
                "package {pkg_key} is revoked by trust policy"
            )));
        }
        let has_native_cdylib = package
            .contributions()
            .iter()
            .any(|c| c.payload == Payload::NativeCdylib);
        let Some(publisher) = package.publisher() else {
            if has_native_cdylib {
                return Err(Error::Trust(
                    "native_cdylib package requires a signed trusted publisher".into(),
                ));
            }
            if self.require_signed {
                return Err(Error::Trust(format!(
                    "unsigned package {} rejected by trust policy",
                    package.id()
                )));
            }
            return Ok(());
        };
        for contrib in package.contributions() {
            match contrib.payload {
                Payload::Source => {
                    return Err(Error::Permission(
                        "third-party source payload is not supported; use signed abc".into(),
                    ));
                }
                Payload::Abc => {
                    if !package.permissions().iter().any(|p| p == "code.abc") {
                        return Err(Error::Permission(
                            "third-party abc package requires code.abc permission".into(),
                        ));
                    }
                }
                Payload::NativeCdylib => {
                    if !package
                        .permissions()
                        .iter()
                        .any(|p| p == crate::preview::CAP_CODE_NATIVE_CDYLIB)
                    {
                        return Err(Error::Permission(
                            "native_cdylib package requires code.native_cdylib permission".into(),
                        ));
                    }
                }
                Payload::Resource | Payload::TreesitterQuery => {}
            }
        }
        if self.revoked_publishers.contains(publisher) {
            return Err(Error::Permission(format!(
                "publisher {publisher} is revoked"
            )));
        }
        let key_id = package
            .key_id()
            .ok_or_else(|| Error::Trust("signed package missing key_id".into()))?;
        if self.revoked_keys.contains(&format!("{publisher}:{key_id}")) {
            return Err(Error::Permission(format!(
                "publisher key {publisher}:{key_id} is revoked"
            )));
        }
        let signature = package
            .signature()
            .ok_or_else(|| Error::Trust("signed package missing signature".into()))?;
        let pubkey_hex = self
            .publishers
            .get(publisher)
            .and_then(|keys| keys.get(key_id))
            .ok_or_else(|| {
                Error::Trust(format!("untrusted publisher key {publisher}:{key_id}"))
            })?;
        verify_ed25519(pubkey_hex, &package.signing_preimage(), signature)
    }
}

pub(crate) fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub(crate) fn hex_decode(s: &str) -> Result<Vec<u8>, Error> {
    if !s.len().is_multiple_of(2) {
        return Err(Error::Trust("odd-length hex string".into()));
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    for i in (0..bytes.len()).step_by(2) {
        let hi = hex_nibble(bytes[i])?;
        let lo = hex_nibble(bytes[i + 1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Result<u8, Error> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(Error::Trust("invalid hex digit".into())),
    }
}
