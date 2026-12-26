//! Integrity-checked, atomic storage for local proof receipts.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

pub(super) fn digest(value: Value) -> Option<String> {
    Some(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&value).ok()?)
    ))
}

pub(super) fn receipt_key(fingerprint: &str, query: &Value) -> Option<String> {
    let query_digest = super::hash(&("llmlang-canonical-proof-query/v1", query)).ok()?;
    key_from_query_digest(fingerprint, &query_digest)
}

fn key_from_query_digest(fingerprint: &str, query_digest: &str) -> Option<String> {
    super::hash(&("llmlang-local-verdict/v1", query_digest, fingerprint)).ok()
}

/// A stale or unreadable local entry is a miss. The logical integrity
/// digest remains independent of the Protobuf wire encoding.
pub(super) fn read_receipt(directory: &Path, key: &str, field: &str) -> Option<Value> {
    let bytes = super::run_timing::measure("storage", "read receipt", || fs::read(directory.join(key))).ok()?;
    let mut receipt = super::run_timing::measure("storage", "decode receipt", || {
        llmlang_spg::decode_object(&bytes)
    }).ok()?;
    let proof = receipt.as_object_mut()?.remove(field)?;
    (receipt["digest"] == super::hash(&(key, &proof)).ok()?).then_some(proof)
}

pub(super) fn save_receipt(directory: &Path, key: &str, field: &str, proof: &Value) {
    save_bounded_receipt(directory, key, field, proof, usize::MAX);
}

pub(super) fn save_bounded_receipt(
    directory: &Path,
    key: &str,
    field: &str,
    proof: &Value,
    limit: usize,
) {
    let write = || -> io::Result<()> {
        let Ok(integrity) = super::hash(&(key, proof)) else {
            return Ok(());
        };
        let entry = llmlang_spg::encode_object(&json!({(field):proof, "digest":integrity}))
            .map_err(io::Error::other)?;
        if entry.len() > limit {
            return Ok(());
        }
        fs::DirBuilder::new()
            .mode(0o700)
            .recursive(true)
            .create(directory)?;
        let mut pending = tempfile::NamedTempFile::new_in(directory)?;
        pending.write_all(&entry)?;
        pending.flush()?;
        pending.persist(directory.join(key))?;
        Ok(())
    };
    let _ = write();
}

pub(super) struct ProofReceipts {
    directory: PathBuf,
    fingerprint: String,
}

impl ProofReceipts {
    pub fn new(directory: PathBuf, fingerprint: String) -> Self {
        Self {
            directory,
            fingerprint,
        }
    }

    pub fn fingerprint(&self) -> &str { &self.fingerprint }

    pub fn key(&self, inputs: &Value) -> Option<String> {
        receipt_key(&self.fingerprint, inputs)
    }

    pub fn boogie_key(&self, query: &super::boogie_verify::Query) -> Option<String> {
        key_from_query_digest(&self.fingerprint, &query.canonical)
    }

    pub fn read(&self, key: &str) -> Option<Value> {
        read_receipt(&self.directory, key, "proof").filter(Value::is_object)
    }

    pub fn reuse<T>(&self, key: &str, accept: impl FnOnce(Value) -> Option<T>) -> Option<T> {
        super::cache_stats::verdict(self.read(key).and_then(accept))
    }

    pub fn save(&self, key: &str, proof: &Value) {
        save_receipt(&self.directory, key, "proof", proof);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borrowed_keys_and_integrity_match_original_material() {
        let query = json!({"text":"a\nβ","inputs":[u64::MAX, null, {"nested":true}]});
        let original = digest(json!(["llmlang-canonical-proof-query/v1", query])).unwrap();
        let key = digest(json!(["llmlang-local-verdict/v1", original, "solver"])).unwrap();
        assert_eq!(receipt_key("solver", &query).as_deref(), Some(key.as_str()));
        let directory = tempfile::tempdir().unwrap();
        let receipt = json!({"digest":digest(json!([key, query])).unwrap(),"generation":query});
        let path = directory.path().join(&key);
        fs::write(&path, llmlang_spg::encode_object(&receipt).unwrap()).unwrap();
        assert_eq!(read_receipt(directory.path(), &key, "generation"), Some(query.clone()));
        save_receipt(directory.path(), &key, "generation", &query);
        assert_eq!(llmlang_spg::decode_object(&fs::read(path).unwrap()).unwrap(), receipt);
    }

    #[test]
    fn local_receipts_use_protobuf_and_reject_corrupt_or_json_entries() {
        let directory = tempfile::tempdir().unwrap();
        let cache = ProofReceipts::new(directory.path().into(), "solver".into());
        let proof = json!({"body":"verified","count":u64::MAX});
        let key = cache.key(&json!(["query"])).unwrap();
        cache.save(&key, &proof);
        let file = directory.path().join(&key);
        let bytes = fs::read(&file).unwrap();
        let mut receipt = llmlang_spg::decode_object(&bytes).unwrap();
        assert_eq!(cache.read(&key), Some(proof));
        fs::write(&file, serde_json::to_vec(&receipt).unwrap()).unwrap();
        assert!(cache.read(&key).is_none());
        receipt["proof"]["count"] = json!(42);
        fs::write(&file, llmlang_spg::encode_object(&receipt).unwrap()).unwrap();
        assert!(cache.read(&key).is_none());
    }
}
