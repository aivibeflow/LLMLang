//! The package representation of a complete verifier certificate.

use crate::{invalid, Result};
use serde::{de, Deserialize, Deserializer, Serialize};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VerificationCertificate {
    #[serde(deserialize_with = "read_format")]
    format: String,
    #[serde(with = "base64_payload")]
    payload: Vec<u8>,
}

impl VerificationCertificate {
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    /// The local publication policy is not a package import validity check.
    pub fn fits_local_run(&self) -> bool {
        fits_local_run(self.payload.len())
    }

    /// Apply the writer default to bytes already checked by an admitted route.
    pub fn for_local_run(format: &str, checked_payload: &[u8]) -> Result<Option<Self>> {
        if !fits_local_run(checked_payload.len()) {
            return Ok(None);
        }
        Ok(Some(Self::from_bytes(format, checked_payload)?))
    }

    pub(crate) fn from_bytes(format: &str, payload: &[u8]) -> Result<Self> {
        if !valid_format(format) {
            return Err(invalid(
                "expected an ASCII verification certificate format identifier",
            ));
        }
        Ok(Self {
            format: format.into(),
            payload: payload.into(),
        })
    }

    pub(crate) fn into_parts(self) -> (String, Vec<u8>) {
        (self.format, self.payload)
    }
}

fn fits_local_run(size: usize) -> bool {
    (1..10_000).contains(&size)
}

fn valid_format(format: &str) -> bool {
    !format.is_empty() && format.bytes().all(|byte| byte.is_ascii_graphic())
}

fn read_format<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<String, D::Error> {
    let format = String::deserialize(deserializer)?;
    if !valid_format(&format) {
        return Err(de::Error::custom(
            "expected an ASCII verification certificate format identifier",
        ));
    }
    Ok(format)
}

mod base64_payload {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use serde::{de, Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let encoded = String::deserialize(deserializer)?;
        STANDARD.decode(encoded).map_err(de::Error::custom)
    }
}
