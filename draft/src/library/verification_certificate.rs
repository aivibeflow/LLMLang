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
    /// A missing certificate or size is legal. If both were stored, the
    /// size identifies the decoded payload, including any bytes past the
    /// local writer's cutoff.
    pub fn from_run(row: &serde_json::Value) -> Result<Option<Self>> {
        let Some(value) = row.get("certificate") else { return Ok(None) };
        let certificate = Self::deserialize(value)?;
        if let Some(size) = row.get("certificate_size_bytes") {
            if *size != certificate.payload().len().to_string() {
                return Err(invalid("verification_runs: certificate_size_bytes does not match payload"));
            }
        }
        Ok(Some(certificate))
    }

    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    /// The local publication policy is not a package import validity check.
    pub fn fits_local_run(&self) -> bool {
        Self::fits_measured_size(self.payload.len(), None, None)
    }

    /// Apply the writer default to bytes already checked by an admitted route.
    pub fn for_local_run(format: &str, checked_payload: &[u8]) -> Result<Option<Self>> {
        Self::for_measured_run(format, checked_payload, None, None)
    }

    /// One minute per 100,000 raw bytes is exactly 600,000 ns per byte.
    /// Known CPU time is a lower bound if either phase was not measured.
    pub fn fits_measured_size(
        size: usize,
        solver_cpu_ns: Option<u64>,
        certificate_cpu_ns: Option<u64>,
    ) -> bool {
        let cpu_ns = u128::from(solver_cpu_ns.unwrap_or_default())
            + u128::from(certificate_cpu_ns.unwrap_or_default());
        size != 0 && (size < 10_000 || cpu_ns > size as u128 * 600_000)
    }

    /// Only apply the exception to a complete, independently checked payload.
    pub fn for_measured_run(
        format: &str,
        checked_payload: &[u8],
        solver_cpu_ns: Option<u64>,
        certificate_cpu_ns: Option<u64>,
    ) -> Result<Option<Self>> {
        if !Self::fits_measured_size(checked_payload.len(), solver_cpu_ns, certificate_cpu_ns) {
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
