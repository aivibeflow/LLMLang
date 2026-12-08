//! Bounded server-local cache of generated obligations.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

const MAX_ENTRIES: usize = 32;

pub(super) struct Derivations<T>(Mutex<VecDeque<(String, Arc<T>)>>);

impl<T> Default for Derivations<T> {
    fn default() -> Self {
        Self(Mutex::new(VecDeque::new()))
    }
}

impl<T> Derivations<T> {
    pub fn get(&self, key: &str) -> Option<Arc<T>> {
        let hit = self.lookup(key);
        super::cache_stats::generation(hit.is_some());
        hit
    }

    fn lookup(&self, key: &str) -> Option<Arc<T>> {
        let mut entries = self.0.lock().ok()?;
        let index = entries.iter().position(|(stored, _)| stored == key)?;
        let entry = entries.remove(index)?;
        let value = entry.1.clone();
        entries.push_back(entry);
        Some(value)
    }

    pub fn save(&self, key: String, value: Arc<T>) {
        if let Ok(mut entries) = self.0.lock() {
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

#[cfg(test)]
mod tests {
    use super::*;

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
