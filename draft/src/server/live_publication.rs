//! ADR-075 publication. The catalog, one live directory and the derived
//! server state advance together under the publication and directory locks.
use super::*;

impl State {
    /// Close the former publication without losing open edits. A draft
    /// based on retired contents cannot overwrite their replacement, even
    /// if a later publication restores exactly the same selection.
    pub(super) fn activate(&mut self, id: &str, program: Program) {
        if program.unified
            && self
                .snapshots
                .get(id)
                .is_some_and(|current| !current.same_publication(&program))
        {
            self.workspaces.retain(|_, workspace| {
                if !workspace.program.unified || workspace.program.name != program.name {
                    return true;
                }
                if workspace.committed.is_some() {
                    return false;
                }
                if !workspace.base_snapshot.is_empty() {
                    workspace.superseded = true;
                }
                true
            });
        }
        self.snapshots.insert(id.to_owned(), program);
    }

    pub(super) fn check_active_names(&self) -> Result<()> {
        let mut names = BTreeSet::new();
        for program in self.snapshots.values().filter(|program| program.unified) {
            Server::unified_version_hash(program)?;
            if !names.insert(&program.name) {
                return Err(conflict(format!(
                    "multiple active unified publications for {}",
                    program.name
                )));
            }
        }
        Ok(())
    }
}

impl Program {
    /// A version and its package pins do not identify a spelling. Never
    /// authorize a replacement of an existing named row by another spelling
    /// under those same credentials. Explicit historical AST imports remain
    /// subject to the existing predecessor and full on-disk checks.
    pub(super) fn check_retained_functions(&self, candidate: &Self) -> Result<()> {
        for (id, row) in &candidate.tables["functions"] {
            let Some(old) = self.tables["functions"].get(id) else { continue };
            if old == row { continue; }
            use llmlang_spg::semantic_identity::SemanticFunction;
            let mut existing = SemanticFunction::from_row(id, old).map_err(validation)?;
            let mut proposed = SemanticFunction::from_row(id, row).map_err(validation)?;
            let before = existing.named_text.take();
            let after = proposed.named_text.take();
            if existing != proposed {
                return Err(validation(format!("conflicting semantic function {id}")));
            }
            if before.is_some() && after.is_some() {
                return Err(conflict(format!("cannot replace immutable named function {id}")));
            }
        }
        Ok(())
    }
}

impl Server {
    /// Look up the current publication by name before examining a pin.
    /// Two entries are invalid even if only one satisfies the requested pin.
    pub(super) fn active_unified(&self, name: &str) -> Result<Option<(&String, &Program)>> {
        let mut active = self
            .state
            .snapshots
            .iter()
            .filter(|(_, program)| program.unified && program.name == name);
        let first = active.next();
        if let (Some((a, _)), Some((b, _))) = (first, active.next()) {
            return Err(validation(format!(
                "ambiguous unified package import {name}: multiple active publications {a}, {b}"
            )));
        }
        Ok(first)
    }

    /// Report both selections from server-owned data. A stale expectation
    /// can differ from either one, even if the VersionHash did not change.
    fn reject_stale_publication(&self, candidate: &Program, message: impl Into<String>) -> Result<()> {
        let previous = self.active_unified(&candidate.name)?
            .map(|(_, current)| current.publication_inputs())
            .transpose()?;
        Err(conflict(message).with_verification(json!({"publication": {
            "package_name": candidate.name,
            "previous": previous,
            "candidate": candidate.publication_inputs()?,
        }})))
    }

    /// Verify the caller's observed version and all declared pins under
    /// the publication lock. Reusing identical contents needs no overwrite.
    pub(super) fn check_replacement(
        &self,
        program: &Program,
        expected: Option<&Value>,
    ) -> Result<()> {
        if !program.unified {
            return Ok(());
        }
        self.check_version_hash_integrity(program)?;
        match (self.active_unified(&program.name)?, expected) {
            (None, None) => Ok(()),
            (Some((_, current)), None) if current.same_publication(program) => Ok(()),
            (Some((_, current)), Some(inputs)) if current.publication_inputs()? == *inputs => {
                current.check_retained_functions(program)
            }
            _ => self.reject_stale_publication(
                program, format!("stale unified publication for {}", program.name),
            ),
        }
    }

    pub(super) fn check_workspace_base(&self, workspace: &Workspace) -> Result<()> {
        let program = &workspace.program;
        if !program.unified {
            return Ok(());
        }
        if workspace.superseded {
            return self.reject_stale_publication(
                program, "stale unified publication: workspace base was superseded",
            );
        }
        let observed = if workspace.base_snapshot.is_empty() {
            None
        } else {
            let Some(base) = self
                .state
                .snapshots
                .get(&workspace.base_snapshot)
                .filter(|base| base.unified && base.name == program.name)
            else {
                return self.reject_stale_publication(
                    program, "stale unified publication: missing workspace base",
                );
            };
            Some(base.publication_inputs()?)
        };
        self.check_replacement(program, observed.as_ref())
    }

    /// The normal writer and switched-journal recovery must agree on the
    /// exact predecessor, open revision, report and two append-only tables.
    fn fresh_transition(&self, id: &str, key: &str, after: &Workspace) -> Result<State> {
        let mut draft = self.workspace(key)?.clone();
        let mut live = self.state.snapshots.get(id).cloned()
            .ok_or_else(|| conflict("missing live evidence destination"))?;
        let report = after.reports.get(&0).ok_or_else(|| validation("missing fresh report"))?;
        if !live.unified || draft.revision != 0 || draft.committed.is_some()
            || draft.base_snapshot != id || report["workspace_id"] != key || report["revision"] != 0
            || report["evidence_update"] != "publication"
        {
            return Err(conflict("fresh evidence requires the open current publication"));
        }
        self.check_workspace_base(&draft)?;
        if report["dependency_upgrade"]["ok"] != true {
            return Err(validation("fresh journal missing successful dependency verification"));
        }
        draft.check_fresh_selection(report)?;
        // An ordinary preview may have accumulated private history. Compare
        // every other input exactly and require the predecessor as a subset.
        let mut base = draft.program.clone();
        for table in ["verification_runs", "verification_obligations"] {
            let prior = &live.tables[table];
            if prior.iter().any(|(k, v)| base.tables[table].get(k) != Some(v))
                || table == "verification_obligations" && base.tables[table].iter().any(|(k, row)|
                    row["kind"] == "call_compatibility" && !prior.contains_key(k))
            {
                return Err(conflict("workspace does not preserve current proof inputs"));
            }
            base.tables.insert(table.into(), prior.clone());
        }
        if base != live {
            return Err(conflict("workspace differs from the live publication"));
        }
        verification_runs::append_fresh(self, &mut live, &mut draft.program, &after.program, report)?;
        draft.reports.insert(0, report.clone());
        if &draft != after {
            return Err(validation("fresh journal changed unrelated workspace data"));
        }
        let mut next = self.state.clone();
        next.activate(id, live);
        // Keep the writer open on the new generation. Other drafts retain
        // the ordinary supersession guard against overwriting new evidence.
        next.workspaces.insert(key.to_owned(), draft);
        Ok(next)
    }

    pub(super) fn persist_fresh(
        &mut self, args: &RevisionInput, workspace: &mut Workspace, mut result: Value,
    ) -> Result<Value> {
        let publication = std::sync::Arc::clone(&self.publication);
        let _publication = publication.lock().unwrap();
        let id = &workspace.base_snapshot;
        self.checked_workspace(args)?;
        self.check_live_inputs(&workspace.program)?;
        result["evidence_update"] = json!("publication");
        workspace.reports.insert(0, result.clone());
        let next = self.fresh_transition(id, &args.workspace_id, workspace)?;
        let program = &next.snapshots[id];
        self.check_binding_version(program, id)?;
        publication::check_revision(self, program)?;
        self.validate(program)?;
        let path = self.package_path(program)?;
        self.persist_publication(next, id, &path, "verify_workspace")?;
        Ok(result)
    }

    /// The journal carries a whole state, but the writer may activate only
    /// one slot. Reconstruct that transition from the durable predecessor,
    /// including supersession and the optional committing workspace. If
    /// storage already advanced, replay must be an exact no-op.
    pub(super) fn check_pending_transition(&self, pending: &PendingCommit, program: &Program) -> Result<()> {
        let id = &pending.catalog_key;
        let next = &pending.state;
        if &self.state == next {
            return Ok(());
        }
        for (key, after) in &next.workspaces {
            if after.committed.is_none() && !after.superseded && after.base_snapshot == *id
                && after.reports.get(&0).is_some_and(|r| r["evidence_update"] == "publication")
                && self.state.workspaces.get(key) != Some(after)
            {
                if &self.fresh_transition(id, key, after)? != next {
                    return Err(validation("fresh journal changes unrelated state"));
                }
                return Ok(());
            }
        }
        let mut expected = self.state.clone();
        expected.activate(id, program.clone());
        let mut committed = false;
        for (key, after) in &next.workspaces {
            if after.committed.as_ref() != Some(id) || expected.workspaces.get(key) == Some(after) {
                continue;
            }
            let before = self.state.workspaces.get(key)
                .ok_or_else(|| validation("journal has no committing workspace"))?;
            if committed || before.committed.is_some() || before.superseded {
                return Err(validation("invalid journal workspace transition"));
            }
            self.check_workspace_base(before)?;
            let mut workspace = before.clone();
            workspace.committed = Some(id.clone());
            // Verification may append evidence, never rewrite prior history
            // or change the revision's source, selection or request receipts.
            for table in ["verification_runs", "verification_obligations"] {
                let rows = &program.tables[table];
                if workspace.program.tables[table].iter().any(|(k, v)| rows.get(k) != Some(v)) {
                    return Err(validation("journal changed verification history"));
                }
                workspace.program.tables.insert(table.into(), rows.clone());
            }
            let report = after.reports.get(&before.revision)
                .ok_or_else(|| validation("journal missing revision report"))?;
            if report["workspace_id"] != *key || report["revision"] != before.revision
                || report["dependency_upgrade"]["ok"] != true
                || !Self::successful_commit_report(&report["report"])
            {
                return Err(validation("journal missing successful commit verification"));
            }
            before.check_verified_selection(report).map_err(|error|
                validation(format!("journal selection differs from verified revision: {}", error.message)))?;
            let mut recorded = BTreeSet::new();
            if let Some(ids) = report.get("run_ids") {
                let ids = ids.as_array().ok_or_else(|| validation("invalid journal run IDs"))?;
                for run in ids {
                    let id = run.as_str().ok_or_else(|| validation("invalid journal run ID"))?;
                    recorded.insert(id);
                    let run = program.tables["verification_runs"].get(id)
                        .ok_or_else(|| validation("journal missing verification run"))?;
                    if !run["obligation_hash"].as_str().is_some_and(|key|
                        program.tables["verification_obligations"].contains_key(key)) {
                        return Err(validation("journal missing verification obligation"));
                    }
                }
            }
            if program.tables["verification_runs"].keys().any(|id|
                !before.program.tables["verification_runs"].contains_key(id)
                    && !recorded.contains(id.as_str()))
            {
                return Err(validation("journal omitted a new verification run"));
            }
            workspace.reports.insert(before.revision, report.clone());
            if workspace.program != *program {
                return Err(validation("journal publication differs from committing revision"));
            }
            expected.workspaces.insert(key.clone(), workspace);
            committed = true;
        }
        if &expected != next {
            return Err(validation("journal changes unrelated catalog or workspace state"));
        }
        Ok(())
    }

    /// Common file preparation, before a journal may name a package.
    /// The caller still owns directory sync, journal and switch ordering.
    pub(super) fn finish_publication_files(
        &self, staged: &Path, program: &Program, operation: &str,
    ) -> Result<()> {
        run_timing::measure("mcp-stage", &format!("{operation}/write package metadata"), || {
            write_package_metadata(staged, program)
        })?;
        for entry in fs::read_dir(staged)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                File::open(entry.path())?.sync_all()?;
            }
        }
        Ok(())
    }

    /// Stage the change to one catalog slot. Other owners can retain an
    /// identical implementation. A proof refresh leaves the index untouched.
    fn publication_index(&self, id: &str, program: &Program) -> Result<Option<FunctionIndex>> {
        if !program.unified {
            return Ok(None);
        }
        let rows = &program.tables["functions"];
        let previous = self.state.snapshots.get(id).filter(|p| p.unified)
            .map(|p| &p.tables["functions"]);
        if previous == Some(rows) {
            return Ok(None);
        }
        let mut index = self.body_index.clone();
        if let Some(old) = previous {
            for (key, row) in old {
                if rows.get(key) == Some(row) {
                    continue;
                }
                let shared = self.state.snapshots.iter().any(|(owner, other)| {
                    owner != id && other.unified && other.tables["functions"].contains_key(key)
                });
                if !shared {
                    index.remove(key);
                }
            }
        }
        for (key, row) in rows {
            if previous.and_then(|old| old.get(key)) != Some(row) {
                index.index_row(key, row).map_err(validation)?;
            }
        }
        Ok(Some(index))
    }

    /// A shared write path for committed packages and unified imports. All
    /// fallible index work finishes before the transaction touches disk.
    pub(super) fn persist_publication(
        &mut self,
        mut next: State,
        id: &str,
        path: &Path,
        operation: &str,
    ) -> Result<()> {
        let phase = |name: &str| format!("{operation}/{name}");
        let program = &next.snapshots[id];
        verification_runs::check_identities(program)?;
        let replacing = path.try_exists()?;
        if !replacing && program.unified && self.active_unified(&program.name)?.is_some() {
            return Err(conflict(
                "the current publication is missing its live directory",
            ));
        }
        let index = self.publication_index(id, program)?;
        if replacing {
            if !program.unified {
                return Err(conflict("package destination already exists"));
            }
            let (on_disk, old_id) = Self::load_snapshot(path)?;
            if let Some((current_id, current)) = self.active_unified(&program.name)? {
                if current_id != &old_id || !on_disk.same_stored_program(current) {
                    return Err(conflict(
                        "live package differs from the expected publication",
                    ));
                }
            } else if !on_disk.same_publication(program) {
                return Err(conflict("unregistered package destination already exists"));
            }
            if on_disk.same_publication(program) {
                publication::check_import(self, &on_disk)?;
                // A label alone cannot overwrite the current alias.
                next.snapshots.insert(id.to_owned(), on_disk);
                run_timing::measure("mcp-stage", &phase("persist state"), || self.store(next))?;
                if let Some(index) = index {
                    self.body_index = index;
                }
                return Ok(());
            }
        }

        let staged = self.packages_dir.join(".verilang-pending");
        let prepare = || -> Result<()> {
            run_timing::measure("mcp-stage", &phase("write package tables"), || {
                llmlang_spg::save(
                    &staged,
                    &program.package(),
                    SaveOptions {
                        write_text_dump: !program.unified,
                    },
                )
                .map_err(validation)
            })?;
            self.finish_publication_files(&staged, program, operation)
        };
        if let Err(error) = prepare().and_then(|_| {
            if operation == "verify_workspace" {
                // Saving an evidence delta must not regenerate a different
                // feature index, metadata, source or other unrelated file.
                let unchanged = |directory: &Path| -> Result<BTreeMap<_, _>> {
                    let mut files = BTreeMap::new();
                    for entry in fs::read_dir(directory)? {
                        let entry = entry?;
                        let name = entry.file_name();
                        if !entry.file_type()?.is_file() {
                            return Err(conflict("unexpected entry in live evidence destination"));
                        }
                        if !matches!(name.to_str(), Some("verification_obligations.dump"
                            | "verification_obligations.index.pb" | "verification_runs.dump"
                            | "verification_runs.index.pb"))
                        {
                            files.insert(name, verification_runs::file_digest(&entry.path())?);
                        }
                    }
                    Ok(files)
                };
                if unchanged(path)? != unchanged(&staged)? {
                    return Err(conflict("verification would change unrelated publication files"));
                }
            }
            File::open(&staged)?.sync_all()?;
            File::open(&self.root)?.sync_all()?;
            #[cfg(test)]
            crate::transaction_tests::exit_after("publication-staged");

            run_timing::measure("mcp-stage", &phase("write pending journal"), || {
                self.storage.save_pending(PendingCommit {
                    state: next.clone(),
                    catalog_key: id.to_owned(),
                })
            })
        }) {
            self.clear_pending()?;
            return Err(error);
        }

        // After an exchange the staged predecessor and the live candidate
        // can share a version. Recovery compares the complete objects.
        #[cfg(test)]
        crate::transaction_tests::exit_after("publication-journal");
        let switched = run_timing::measure("mcp-stage", &phase("publish package"), || {
            if replacing {
                exchange(&staged, path).map_err(ServerError::from)
            } else {
                publish_new(&staged, path)
            }
        });
        if let Err(error) = switched {
            self.clear_pending()?;
            return Err(error);
        }
        #[cfg(test)]
        crate::transaction_tests::exit_after("publication-switched");
        // Roll the directory back if the new catalog cannot be persisted.
        // Leave the journal available until rollback is complete.
        let parent = path
            .parent()
            .ok_or_else(|| invalid("missing publication directory"))?;
        let persist = run_timing::measure("mcp-stage", &phase("persist state"), || {
            File::open(parent)?.sync_all()?;
            File::open(&self.packages_dir)?.sync_all()?;
            File::open(&self.root)?.sync_all()?;
            self.storage.save_state(&next)
        });
        if let Err(error) = persist {
            // A directory sync can fail after the state file was
            // renamed. Restore that generation before undoing the package
            // switch. A failed restore leaves the journal and new live
            // directory together for recovery.
            if self.storage.state().is_ok_and(|state| {
                state
                    .snapshots
                    .get(id)
                    .is_some_and(|saved| saved.same_stored_program(program))
            }) {
                self.storage.save_state(&self.state)?;
            }
            if replacing {
                exchange(&staged, path)?;
            } else {
                fs::rename(path, &staged)?;
            }
            File::open(parent)?.sync_all()?;
            File::open(&self.root)?.sync_all()?;
            self.clear_pending()?;
            return Err(error);
        }
        #[cfg(test)]
        crate::transaction_tests::exit_after("publication-stored");
        self.state = next;
        if let Some(index) = index {
            self.body_index = index;
        }
        if replacing {
            self.invalidate_publication_caches();
        }
        // The switch is durable. A remaining journal is safe to recover
        // and cleanup is retried before serving the next request.
        let _ = self.clear_pending();
        Ok(())
    }

    pub(super) fn invalidate_publication_caches(&mut self) {
        self.discovery_scans = Default::default();
        self.resolution_receipts = Default::default();
        self.live_decodes = Default::default();
        self.verification_plans = Default::default();
        self.sequence_conditions = super::proof_derivations::Derivations::local(&self.cache_root);
        self.call_projections = super::proof_derivations::Derivations::local(&self.cache_root);
        self.scalar_projections = super::proof_derivations::Derivations::local(&self.cache_root);
        self.boogie_queries = super::proof_derivations::Derivations::local(&self.cache_root);
        self.imported_cleanup_proofs = Default::default();
        self.public_float_queries = Default::default();
        self.record_queries = super::proof_derivations::Derivations::local(&self.cache_root);
        self.state_compositions = super::proof_derivations::Derivations::local(&self.cache_root);
    }
}

#[cfg(target_os = "linux")]
pub(super) fn exchange(staged: &Path, destination: &Path) -> io::Result<()> {
    rustix::fs::renameat_with(
        rustix::fs::CWD,
        staged,
        rustix::fs::CWD,
        destination,
        rustix::fs::RenameFlags::EXCHANGE,
    )
    .map_err(io::Error::from)
}

#[cfg(target_os = "macos")]
pub(super) fn exchange(staged: &Path, destination: &Path) -> io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};

    let staged = CString::new(staged.as_os_str().as_bytes())?;
    let destination = CString::new(destination.as_os_str().as_bytes())?;
    // Both path pointers are terminated and valid for the synchronous call.
    if unsafe { libc::renamex_np(staged.as_ptr(), destination.as_ptr(), libc::RENAME_SWAP) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
