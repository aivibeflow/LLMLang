//! Protobuf decoder for package-owned syscall contract catalogs.

use crate::{invalid, Error, Result};
use prost::Message;
use serde_json::{json, Value};

mod wire {
    include!(concat!(env!("OUT_DIR"), "/llmlang.spg.syscalls.v1.rs"));
}

/// Convert the package artifact into the logical contract representation.
pub fn decode(bytes: &[u8]) -> Result<Value> {
    use wire::entry::State;

    let registry = wire::Registry::decode(bytes).map_err(Error::Protobuf)?;
    let mut wrappers = serde_json::Map::new();
    for (implementation, entry) in registry.wrappers {
        let value = match entry.state {
            Some(State::Recorded(record)) => {
                let mut record = serde_json::to_value(record)?;
                let outcome = record["outcome"]
                    .as_object_mut()
                    .ok_or_else(|| invalid("missing syscall outcome"))?;
                if let Some(continuation) = outcome.remove("continuation") {
                    if outcome.insert("mode".into(), continuation).is_some() {
                        return Err(invalid("conflicting syscall continuation modes"));
                    }
                }
                record["state"] = json!("recorded");
                record
            }
            Some(State::Revoked(record)) => json!({"state": "revoked", "reason": record.reason}),
            None => return Err(invalid("missing syscall contract state")),
        };
        wrappers.insert(implementation, value);
    }
    Ok(json!({
        "schema": registry.schema,
        "kernel_commit": registry.kernel_commit,
        "assumptions": registry.assumptions,
        "abi_call_sources": registry.abi_call_sources,
        "abi_error_sources": registry.abi_error_sources,
        "legacy_builtin_implementations": registry.legacy_builtin_implementations,
        "wrappers": wrappers,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::{fs, path::Path};

    #[test]
    fn package_artifact_preserves_every_logical_contract() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/syscalls");
        let bytes = fs::read(path.join("syscall_contracts.pb")).unwrap();
        let authored: Value =
            serde_json::from_slice(&fs::read(path.join("syscall_contracts.json")).unwrap()).unwrap();
        let metadata: Value =
            serde_json::from_slice(&fs::read(path.join("package.json")).unwrap()).unwrap();

        assert_eq!(decode(&bytes).unwrap(), authored);
        assert_eq!(metadata["syscall_contracts_digest"], format!("{:x}", Sha256::digest(&bytes)));
    }
}
