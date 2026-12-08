//! Integrity-checked, atomic storage for local proof receipts.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

pub(super) fn digest(value: Value) -> Option<String> {
    Some(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&value).ok()?)
    ))
}

pub(super) fn receipt_key(fingerprint: &str, query: &Value) -> Option<String> {
    let query_digest = digest(json!(["llmlang-canonical-proof-query/v1", query]))?;
    digest(json!(["llmlang-local-verdict/v1", query_digest, fingerprint]))
}

pub(super) struct ProofReceipts {
    directory: PathBuf,
    fingerprint: String,
}

impl ProofReceipts {
    pub fn new(directory: PathBuf, fingerprint: String) -> Self {
        Self { directory, fingerprint }
    }

    pub fn key(&self, inputs: &Value) -> Option<String> {
        receipt_key(&self.fingerprint, inputs)
    }

    pub fn read(&self, key: &str) -> Option<Value> {
        let receipt: Value =
            serde_json::from_slice(&fs::read(self.directory.join(key)).ok()?).ok()?;
        let proof = receipt["proof"].as_object()?;
        (receipt["digest"] == digest(json!([key, proof]))?).then(|| receipt["proof"].clone())
    }

    pub fn reuse<T>(&self, key: &str, accept: impl FnOnce(Value) -> Option<T>) -> Option<T> {
        super::cache_stats::verdict(self.read(key).and_then(accept))
    }

    pub fn save(&self, key: &str, proof: &Value) {
        let write = || -> io::Result<()> {
            let Some(integrity) = digest(json!([key, proof])) else {
                return Ok(());
            };
            fs::DirBuilder::new()
                .mode(0o700)
                .recursive(true)
                .create(&self.directory)?;
            let mut pending = tempfile::NamedTempFile::new_in(&self.directory)?;
            serde_json::to_writer(&mut pending, &json!({"proof":proof, "digest":integrity}))?;
            pending.flush()?;
            pending.persist(self.directory.join(key))?;
            Ok(())
        };
        let _ = write();
    }
}
