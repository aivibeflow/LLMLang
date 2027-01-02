//! Bounded server-local cache of generated obligations.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

const MAX_ENTRIES: usize = 32;

pub(super) struct Derivations<T> {
    entries: Mutex<VecDeque<(String, Arc<T>)>>,
    directory: Option<std::path::PathBuf>,
    bypass: bool,
}

impl<T> Default for Derivations<T> {
    fn default() -> Self {
        Self {
            entries: Mutex::default(),
            directory: None,
            bypass: false,
        }
    }
}

impl<T> Derivations<T> {
    pub fn get(&self, key: &str) -> Option<Arc<T>> {
        let hit = self.lookup(key);
        super::cache_stats::generation(hit.is_some());
        hit
    }

    fn lookup(&self, key: &str) -> Option<Arc<T>> {
        let mut entries = self.entries.lock().ok()?;
        let index = entries.iter().position(|(stored, _)| stored == key)?;
        let entry = entries.remove(index)?;
        let value = entry.1.clone();
        entries.push_back(entry);
        Some(value)
    }

    pub fn save(&self, key: String, value: Arc<T>) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.retain(|(stored, _)| stored != &key);
            if entries.len() == MAX_ENTRIES {
                entries.pop_front();
            }
            entries.push_back((key, value));
        }
    }

    pub fn get_or_generate<E>(
        &self,
        key: String,
        generate: impl FnOnce() -> Result<T, E>,
    ) -> Result<Arc<T>, E> {
        if let Some(value) = self.get(&key) {
            return Ok(value);
        }
        let value = Arc::new(generate()?);
        self.save(key, value.clone());
        Ok(value)
    }
}

// Only pure generator outputs opt in. Never persist admission decisions,
// checked providers, or package-supplied obligation tables here.
impl<T: serde::Serialize + serde::de::DeserializeOwned> Derivations<T> {
    /// Forced generation cannot reuse even a first occurrence in the same plan.
    pub fn uncached() -> Self {
        Self { bypass: true, ..Self::default() }
    }

    pub fn local(root: &std::path::Path) -> Self {
        Self {
            directory: Some(root.join("generation-cache")),
            ..Self::default()
        }
    }

    pub fn get_or_restore<E>(
        &self,
        key: String,
        generate: impl FnOnce() -> Result<T, E>,
    ) -> Result<Arc<T>, E> {
        if self.bypass {
            return generate().map(Arc::new);
        }
        if let Some(value) = self.lookup(&key) {
            super::cache_stats::generation(true);
            return Ok(value);
        }
        let disk = self.directory.as_ref().and_then(|directory| {
            let renderer = super::verification_runs::server_digest().ok()?;
            let id = super::hash(&("llmlang-generated/v1", renderer, &key)).ok()?;
            Some((directory, id))
        });
        let mut selected = 0;
        let restored = disk.as_ref().and_then(|(directory, id)| {
            // Probe up to four slots in the same bounded directory. An absent
            // or corrupt entry ends the search. Evict the last on saturation.
            for offset in [0, 3, 6, 9] {
                selected = offset;
                let slot = &id[offset..offset + 3];
                let mut row = super::proof_receipts::read_receipt(directory, slot, "generation")?;
                if row["id"] == id.as_str() {
                    return serde_json::from_value(row.get_mut("value")?.take()).ok();
                }
            }
            None
        });
        if disk.is_some() {
            super::cache_stats::generation_disk(restored.is_some());
        }
        super::cache_stats::generation(restored.is_some());
        let value = match restored {
            Some(value) => value,
            None => {
                let value = generate()?;
                if let Some((directory, id)) = disk {
                    if let Ok(payload) = serde_json::to_value(&value) {
                        let row = serde_json::json!({"id": id, "value": payload});
                        super::proof_receipts::save_bounded_receipt(
                            directory,
                            &id[selected..selected + 3],
                            "generation",
                            &row,
                            512 * 1024,
                        );
                    }
                }
                value
            }
        };
        let value = Arc::new(value);
        self.save(key, value.clone());
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_generations_survive_restart_but_reject_corruption_and_collisions() {
        let root = tempfile::tempdir().unwrap();
        let reopen = || Derivations::<u64>::local(root.path());
        let get = |key: &str, number| {
            *reopen()
                .get_or_restore(key.into(), || Ok::<_, ()>(number))
                .unwrap()
        };
        assert_eq!(get("query", 1), 1);
        assert_eq!(get("query", 2), 1);
        let directory = root.path().join("generation-cache");
        let file = std::fs::read_dir(&directory)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let slot = file.file_name().unwrap().to_str().unwrap();
        let stale = serde_json::json!({"id": "other-renderer", "value": 42});
        super::super::proof_receipts::save_receipt(&directory, slot, "generation", &stale);
        assert_eq!(get("query", 3), 3);
        assert_eq!(get("query", 99), 3);
        for entry in std::fs::read_dir(&directory).unwrap() {
            std::fs::write(entry.unwrap().path(), b"corrupt").unwrap();
        }
        assert_eq!(get("query", 4), 4);
        assert_eq!(get("changed-premise", 5), 5);
    }

    #[test]
    fn evicts_the_least_recently_used_generation() {
        let cache = Derivations::default();
        for index in 0..MAX_ENTRIES {
            cache.save(index.to_string(), Arc::new(index));
        }
        assert_eq!(cache.get("0").as_deref(), Some(&0));
        cache.save(MAX_ENTRIES.to_string(), Arc::new(MAX_ENTRIES));
        assert!(cache.get("1").is_none());
        assert_eq!(cache.get("0").as_deref(), Some(&0));
    }

    #[test]
    fn failure_leaves_no_entry_and_a_hit_does_not_run_the_generator() {
        let cache = Derivations::default();
        assert_eq!(
            cache.get_or_generate("candidate".into(), || Err::<u8, _>("invalid")),
            Err("invalid")
        );
        assert!(cache.get("candidate").is_none());
        assert_eq!(
            *cache
                .get_or_generate("candidate".into(), || Ok::<_, ()>(7))
                .unwrap(),
            7
        );
        let hit = cache
            .get_or_generate("candidate".into(), || -> Result<u8, ()> {
                panic!("cache hit invoked the obligation generator")
            })
            .unwrap();
        assert_eq!(*hit, 7);
    }
}
