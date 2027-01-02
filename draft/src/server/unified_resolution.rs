//! Exact ADR-073 resolution over the current unified catalog. The caller
//! supplies each pin. A receipt can restrict a lookup but cannot supply a
//! retired program, choose between publications or override a pin.
use super::*;

type Selections = BTreeMap<(String, String), String>;

/// One affected caller and the exact providers selected with the staged
/// publication in place. Kept separate from the live resolution cache.
pub(super) struct AffectedCaller<'a> {
    pub owner: &'a Program,
    pub dependencies: BTreeMap<String, &'a Program>,
}

#[derive(Default)]
struct Resolution<'a> {
    replacement: Option<&'a Program>,
    dependencies: BTreeMap<String, &'a Program>,
    selected: Selections,
    pins: RequiredPins,
}

/// Both all-target verification and target-specific builds use this rule.
/// Track requirements before checking availability, so the first rejected
/// pin does not hide a second path requiring a different version.
#[derive(Default)]
pub(super) struct RequiredPins {
    required: BTreeMap<String, (String, String)>,
    pub(super) path: Vec<String>,
    pub(super) missing: Option<ServerError>,
}

impl Server {
    /// Only selected declarations owned by a directly pinned package are
    /// visible by name or exact hash. A provider's own retained references
    /// grant no access to its dependencies. Borrow rows until a body uses one.
    pub(super) fn selected_literal_constants<'a>(
        &'a self, owner: &Program, imports: &Rows,
    ) -> Result<changes::ImportedLiterals<'a>> {
        use llmlang_spg::unified_imports::{self, ImportType};
        let mut selected = BTreeMap::new();
        let mut pins = RequiredPins::default();
        pins.path.push(owner.name.clone());
        for import in unified_imports::from_rows(imports, false).map_err(validation)? {
            if import.kind != ImportType::NativePackage {
                continue;
            }
            let Some(version) = import.version.as_deref() else { continue };
            let Some((_, provider)) = pins.select(self, owner, &import)? else { continue };
            Self::collect_selected_literals(&import.library, version, provider, &mut selected)?;
        }
        Ok(selected)
    }

    /// Use the same declaration set for name resolution and reached build
    /// dependencies, including a provider supplied by a replacement view.
    pub(super) fn collect_selected_literals<'a>(
        library: &str, version: &str, provider: &'a Program,
        selected: &mut changes::ImportedLiterals<'a>,
    ) -> Result<()> {
        use llmlang_spg::constant;
        if provider.name != library || Self::unified_version_hash(provider)? != version {
            return Err(validation("constant provider differs from the selected import"));
        }
        let members = provider.tables["versions"][version]["selected_manifest"]["constants"]
            .as_array().ok_or_else(|| validation("missing selected constants"))?;
        for entry in members {
            let pin = entry.as_str().ok_or_else(|| validation("invalid selected constant pin"))?;
            let row = provider.tables["constants"].get(pin)
                .ok_or_else(|| validation("missing selected constant declaration"))?;
            if row["constant_hash"] != pin {
                return Err(validation("selected constant identity mismatch"));
            }
            let (slot, _) = row["name"].as_str().and_then(|name| name.rsplit_once('.'))
                .ok_or_else(|| validation("unqualified selected constant"))?;
            if slot != provider.name.as_str()
                || constant::scalar_literal_type(&row["canonical_declaration"]).map_err(validation)?.is_none()
            {
                continue;
            }
            if selected.insert(pin, row).is_some() {
                return Err(validation("ambiguous selected constant pin"));
            }
        }
        Ok(())
    }

    /// Resolve the candidate import rows, including same-batch changes.
    /// Draft imports without a version cannot supply a checked contract.
    pub(super) fn pinned_providers<'a>(
        &'a self, owner: &Program, imports: &Rows,
    ) -> Result<BTreeMap<String, &'a Program>> {
        let mut resolution = Resolution::default();
        resolution.walk(self, owner, &owner.name, Some(imports))?;
        if let Some(error) = resolution.pins.missing {
            return Err(error);
        }
        Ok(resolution.dependencies)
    }

    /// Re-resolve each still-selected importer against the proposed replacement.
    /// Another path from a caller can disagree with a transitive pin even when
    /// the caller's own import of the modified package has a stable VersionHash.
    /// These tentative selections must never populate the live receipt cache.
    pub(super) fn check_replacement_paths<'a>(
        &'a self, candidate: &'a Program,
    ) -> Result<Vec<AffectedCaller<'a>>> {
        let mut incoming = BTreeMap::<String, Vec<(&Program, Option<String>)>>::new();
        for owner in self
            .state
            .snapshots
            .values()
            .filter(|owner| owner.unified && owner.name != candidate.name)
        {
            for row in llmlang_spg::unified_imports::from_rows(&owner.tables["imports"], false)
                .map_err(validation)?
            {
                if row.kind == llmlang_spg::unified_imports::ImportType::NativePackage {
                    incoming
                        .entry(row.library)
                        .or_default()
                        .push((owner, row.version));
                }
            }
        }
        let mut pending = vec![candidate];
        let mut seen = BTreeSet::new();
        let mut callers = Vec::new();
        while let Some(provider) = pending.pop() {
            let version = Self::unified_version_hash(provider)?;
            for (owner, pin) in incoming.remove(&provider.name).unwrap_or_default() {
                if pin.as_deref().is_some_and(|pin| pin != version) || !seen.insert(&owner.name) {
                    continue;
                }
                let mut resolution = Resolution {
                    replacement: Some(candidate),
                    ..Resolution::default()
                };
                resolution.visit(self, owner, &catalog_key(owner)?)?;
                if let Some(error) = resolution.pins.missing {
                    return Err(error);
                }
                dependency_upgrade::lifecycle::check(
                    self, owner, &resolution.dependencies, Some(candidate),
                )?;
                callers.push(AffectedCaller { owner, dependencies: resolution.dependencies });
                pending.push(owner);
            }
        }
        Ok(callers)
    }

    pub(super) fn resolve_unified_dependencies<'a>(
        &'a self,
        program: &Program,
    ) -> Result<BTreeMap<String, &'a Program>> {
        let mut resolution = Resolution::default();
        if !program.unified {
            return Ok(resolution.dependencies);
        }
        let root = catalog_key(program)?;
        resolution.visit(self, program, &root)?;
        if let Some(error) = resolution.pins.missing {
            return Err(error);
        }
        if self.state.snapshots.get(&root).is_some_and(|current| {
            std::ptr::eq(current, program) || current.same_publication(program)
        }) {
            let mut receipts = self.resolution_receipts.lock().expect("receipt lock");
            if let Some(previous) = receipts.get(&root) {
                if previous != &resolution.selected {
                    return Err(ServerError::new("MissingDependency", format!(
                        "recorded dependency selection for {root} no longer matches the active catalog"
                    )));
                }
            }
            receipts.insert(root, resolution.selected);
        }
        Ok(resolution.dependencies)
    }
}

impl<'a> Resolution<'a> {
    fn visit(&mut self, server: &'a Server, current: &Program, current_id: &str) -> Result<()> {
        self.walk(server, current, current_id, None)
    }

    fn walk(
        &mut self, server: &'a Server, current: &Program, current_id: &str, pinned: Option<&Rows>,
    ) -> Result<()> {
        use llmlang_spg::unified_imports::{self, ImportType};
        let imports = |rows: &Rows| {
            unified_imports::from_rows(rows, false)
                .map(Vec::into_iter)
                .map_err(validation)
        };
        // Keep one iterator per active package. Resume the parent at its
        // next import so depth never consumes the server's call stack and
        // conflicting pins retain their original diagnostic paths.
        self.pins.path.push(current.name.clone());
        let mut stack = vec![(current, current_id, imports(pinned.unwrap_or(&current.tables["imports"]))?)];
        while let Some((owner, key, rows)) = stack.last_mut() {
            let Some(row) = rows.find(|row| {
                row.kind == ImportType::NativePackage && (pinned.is_none() || row.version.is_some())
            }) else {
                stack.pop();
                self.pins.path.pop();
                continue;
            };
            let first_missing = self.pins.missing.is_none();
            let selection = self.pins.select_in(server, owner, &row, self.replacement);
            let describe = |error| {
                dependency_upgrade::unresolved(server, owner, &row, &self.pins.path, error)
            };
            let Some((id, provider)) = selection.map_err(describe)? else {
                // Preserve deferral so a conflicting second path still
                // wins over the first unavailable pin.
                if first_missing {
                    self.pins.missing = self.pins.missing.take().map(describe);
                }
                continue;
            };
            self.selected.insert(
                (key.to_string(), row.library.clone()),
                Server::unified_version_hash(provider)?.to_owned(),
            );
            if self.dependencies.insert(id.clone(), provider).is_none() {
                self.pins.path.push(provider.name.clone());
                stack.push((provider, id.as_str(), imports(&provider.tables["imports"])?));
            }
        }
        Ok(())
    }
}

impl RequiredPins {
    pub(super) fn select<'a>(
        &mut self,
        server: &'a Server,
        current: &Program,
        row: &llmlang_spg::unified_imports::Import,
    ) -> Result<Option<(&'a String, &'a Program)>> {
        self.select_in(server, current, row, None)
    }

    pub(super) fn select_in<'a>(
        &mut self,
        server: &'a Server,
        current: &Program,
        row: &llmlang_spg::unified_imports::Import,
        replacement: Option<&'a Program>,
    ) -> Result<Option<(&'a String, &'a Program)>> {
        let path = format!("{} -> {}", self.path.join(" -> "), row.library);
        if self.path.contains(&row.library) {
            return Err(validation(format!("unified dependency cycle: {path}")));
        }
        if let Some(pin) = &row.version {
            let (previous, via) = self
                .required
                .entry(row.library.clone())
                .or_insert_with(|| (pin.clone(), path.clone()));
            if previous != pin {
                let diagnostic = format!(
                    "conflicting unified package pins: {via} requires {previous}, {path} requires {pin}"
                );
                return Err(ServerError::new("MissingDependency", diagnostic));
            }
        }
        let active = server.active_unified(&row.library)?.map(|(id, provider)| {
            let candidate = replacement.filter(|candidate| candidate.name == row.library);
            (id, candidate.unwrap_or(provider))
        });
        let version = active
            .map(|(_, provider)| Server::unified_version_hash(provider))
            .transpose()?;
        let matches = row
            .version
            .as_deref()
            .is_none_or(|pin| Some(pin) == version);
        let Some((id, provider)) = active.filter(|_| matches) else {
            // Check the remaining reachable paths first. A mismatch on
            // the first branch must not hide a contradictory second pin.
            self.missing.get_or_insert_with(|| {
                let name = &row.library;
                let pin = row.version.as_deref().unwrap_or("<unpinned>");
                let actual = version.unwrap_or("<absent>");
                let diagnostic = format!(
                    "unavailable unified package {name} at {pin} required by {path}, active version {actual}"
                );
                ServerError::new("MissingDependency", diagnostic)
            });
            return Ok(None);
        };
        if provider.manifest.language_version != current.manifest.language_version
            || provider.manifest.language_component_registry_digest
                != current.manifest.language_component_registry_digest
        {
            return Err(ServerError::new(
                "UnsupportedProfile",
                format!(
                    "dependency language version differs: {path} requires {}",
                    current.manifest.language_version,
                ),
            ));
        }
        Ok(Some((id, provider)))
    }
}
