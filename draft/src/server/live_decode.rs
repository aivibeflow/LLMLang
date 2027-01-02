//! Retain a bounded set of exact SPG decodes for the active store.
//! Each use still opens the live inputs. No graph selection, caller
//! validation, proof lookup or eligibility decision is memoized here.
use super::{catalog_key, read_object, run_timing::measure, validation, Program, Result, UnifiedMetadata, VERSIONS};
use llmlang_spg::{capabilities::FunctionFeatures, UnifiedScan};
use std::{collections::VecDeque, path::Path, sync::{Arc, Mutex}};

const MAX_ENTRIES: usize = 4;
const MAX_DECODED: usize = 8 << 20;

struct Entry {
    program: Program,
    scan: UnifiedScan,
    features: FunctionFeatures,
}

// UnifiedScan independently bounds captured frames. Bound the logical
// decoded payload as well, without allocating another serialized graph.
struct Budget(usize);

impl std::io::Write for Budget {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.checked_sub(bytes.len()).ok_or_else(|| std::io::Error::other("decode budget"))?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

#[derive(Default)]
pub(super) struct Cache(Mutex<VecDeque<(usize, Arc<Entry>)>>);

impl Cache {
    fn remember(&self, entry: Entry) {
        let mut budget = Budget(MAX_DECODED);
        if serde_json::to_writer(&mut budget, &(&entry.program, &entry.features)).is_err() {
            return;
        }
        let Ok(mut entries) = self.0.lock() else { return };
        entries.retain(|(_, old)| old.program.name != entry.program.name);
        let mut used = entries.iter().map(|(size, _)| size).sum::<usize>();
        while entries.len() >= MAX_ENTRIES || used > budget.0 {
            let Some((size, _)) = entries.pop_front() else { return };
            used -= size;
        }
        entries.push_back((MAX_DECODED - budget.0, Arc::new(entry)));
    }

    pub(super) fn authenticate(&self, path: &Path, active: &Program) -> Result<()> {
        debug_assert!(active.unified);
        if path.join("package.json").try_exists()? {
            return Err(validation("ambiguous package metadata"));
        }
        let meta: UnifiedMetadata = read_object(&path.join("package.pb"))?;
        if meta.name != active.name || meta.selection != active.selection {
            return Err(validation("active package differs from the restored catalog"));
        }
        catalog_key(active)?;
        // Name only locates a candidate. Compare the entire catalog program
        // and reread all disk inputs, including metadata outside the scan.
        // Never hold the cache lock during I/O or comparison.
        let previous = self.0.lock().ok().and_then(|entries| {
            entries.iter().find(|(_, e)| e.program.name == active.name).map(|(_, e)| Arc::clone(e))
        });
        if let Some(entry) = previous {
            let same = measure("storage", "compare live tables", || {
                Ok::<_, super::ServerError>(entry.program == *active
                    && entry.scan.matches(path, VERSIONS, &active.manifest).map_err(validation)?)
            })?;
            if same {
                return measure("storage", "reuse live decode", || entry.features.check_stored(path).map_err(validation));
            }
        }
        // A different encoding may still be valid. Decode and compare it
        // normally. Capture only the exact bytes consumed by that load.
        let (package, scan) = measure("mcp-stage", "import_package/load package tables", || {
            UnifiedScan::load(path, VERSIONS).map_err(validation)
        })?;
        let program = Program {
            unified: package.is_unified_profile(),
            name: meta.name,
            selection: meta.selection,
            manifest: package.manifest,
            tables: package.tables,
        };
        if program != *active {
            return Err(validation("active package differs from the restored catalog"));
        }
        let features = measure("storage", "derive features", || program.feature_index())?;
        measure("storage", "check feature index", || features.check_stored(path).map_err(validation))?;
        if let Some(scan) = scan {
            self.remember(Entry { program, scan, features });
        }
        Ok(())
    }
}
