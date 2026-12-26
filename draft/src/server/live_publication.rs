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
            _ => Err(conflict(format!(
                "stale unified publication for {}",
                program.name
            ))),
        }
    }

    pub(super) fn check_workspace_base(&self, workspace: &Workspace) -> Result<()> {
        let program = &workspace.program;
        if !program.unified {
            return Ok(());
        }
        if workspace.superseded {
            return Err(conflict(
                "stale unified publication: workspace base was superseded",
            ));
        }
        let observed = if workspace.base_snapshot.is_empty() {
            None
        } else {
            let base = self
                .state
                .snapshots
                .get(&workspace.base_snapshot)
                .filter(|base| base.unified && base.name == program.name)
                .ok_or_else(|| conflict("stale unified publication: missing workspace base"))?;
            Some(base.publication_inputs()?)
        };
        self.check_replacement(program, observed.as_ref())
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
                || report["dependency_upgrade"]["ok"] == false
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
        let index = if replacing {
            Self::rebuild_body_index(&next.snapshots)?
        } else {
            let mut index = self.body_index.clone();
            Self::index_unified_program(&mut index, program)?;
            index
        };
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
                self.body_index = index;
                return Ok(());
            }
        }

        let staged = self.root.join("pending-package");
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
            run_timing::measure("mcp-stage", &phase("write package metadata"), || {
                write_package_metadata(&staged, program)
            })
        };
        if let Err(error) = prepare().and_then(|_| {
            // Complete the package before the durable journal can name it.
            for entry in fs::read_dir(&staged)? {
                let entry = entry?;
                if entry.file_type()?.is_file() {
                    File::open(entry.path())?.sync_all()?;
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
            File::open(self.root.join("packages"))?.sync_all()?;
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
        self.body_index = index;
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
        self.sequence_conditions = super::proof_derivations::Derivations::local(&self.root);
        self.call_projections = super::proof_derivations::Derivations::local(&self.root);
        self.scalar_projections = super::proof_derivations::Derivations::local(&self.root);
        self.boogie_queries = super::proof_derivations::Derivations::local(&self.root);
        self.imported_cleanup_proofs = Default::default();
        self.public_float_queries = Default::default();
        self.record_queries = super::proof_derivations::Derivations::local(&self.root);
        self.state_compositions = super::proof_derivations::Derivations::local(&self.root);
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
