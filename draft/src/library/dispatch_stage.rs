//! Temporary SPG round trips for one independently selected source row.
//! No package metadata, server installation, certificate or execution grant.
use super::*;
use crate::hosted_vector::SelectedDispatch;

pub(super) struct Stage<'a> {
    pub selected: &'a SelectedDispatch,
    owner: &'a str,
    version: &'a str,
    record: Vec<u8>,
}

impl<'a> Stage<'a> {
    fn new(selected: &'a SelectedDispatch, owner: &'a str, version: &'a str) -> Result<Self> {
        check_hash(version)?;
        let record = hex::decode(selected.selection()["scoped_record"].as_str()
            .ok_or_else(|| invalid("missing selected dispatcher bytes"))?)
            .map_err(|_| invalid("invalid selected dispatcher bytes"))?;
        Ok(Self { selected, owner, version, record })
    }

    // Never try the contextual grammar based on a claimed key or after a
    // generic parse failure. Only the sealed record can select that grammar.
    pub fn matches(&self, raw: &[u8]) -> bool {
        self.record == raw
    }

    pub fn check(&self, package: &Package) -> Result<()> {
        let versions = &package.tables["versions"];
        if versions.len() != 1 || !versions.contains_key(self.version) {
            return Err(invalid("missing or stale private dispatcher version"));
        }
        self.selected.check_staged_history(package)?;
        Graph::from_selected_dispatch(package, self.owner, self.selected)?;
        Ok(())
    }
}

impl SelectedDispatch {
    /// Write only a disposable directory inside the caller's private scratch
    /// parent. The expected version comes from the independent private stamp.
    #[doc(hidden)]
    pub fn stage_package(&self, parent: &Path, owner: &str, version: &str, package: &Package) -> Result<TempDir> {
        let stage = Stage::new(self, owner, version)?;
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(0o700));
        }
        save_inner(package, SaveOptions::default(), Some(&stage), || Ok(builder.tempdir_in(parent)?))
    }

    /// Reopen using an independently reconstructed selection and stamp.
    /// The caller must still verify the source obligations and live inputs.
    #[doc(hidden)]
    pub fn reopen_package(&self, path: &Path, owner: &str, version: &str) -> Result<Package> {
        let stage = Stage::new(self, owner, version)?;
        load_inner(path, &[CALLABLE_EFFECTS_LANGUAGE_VERSION], LoadOptions::default(), None, Some(&stage))
    }
}

impl SelectedDispatch {
    /// Check the complete, independently stamped input before any private
    /// duplicate discovery. No general context-aware row insertion exists.
    pub(crate) fn check_index_input(&self, owner: &str, version: &str, package: &Package) -> Result<()> {
        if !package.is_unified_profile() || !unified_table_layout(&package.tables) {
            return Err(invalid("expected complete private dispatcher package"));
        }
        let stage = Stage::new(self, owner, version)?;
        check_stored_graph(package, Some(&stage))?;
        check_local_rows(package, Some(&stage))
    }
}
