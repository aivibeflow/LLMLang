//! Exact ADR-073 resolution over the current unified catalog. The caller
//! supplies each pin. A receipt can restrict a lookup but cannot supply a
//! retired program, choose between publications or override a pin.
use super::*;

type Selections = BTreeMap<(String, String), String>;

#[derive(Default)]
struct Resolution<'a> {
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
    pub(super) fn resolve_unified_dependencies<'a>(
        &'a self,
        program: &Program,
    ) -> Result<BTreeMap<String, &'a Program>> {
        let mut resolution = Resolution::default();
        if !program.unified {
            return Ok(resolution.dependencies);
        }
        let root = snapshot_id(program)?;
        resolution.visit(self, program, &root)?;
        if let Some(error) = resolution.pins.missing {
            return Err(error);
        }
        if self.state.snapshots.contains_key(&root) {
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
        self.pins.path.push(current.name.clone());
        let imports = llmlang_spg::unified_imports::from_rows(&current.tables["imports"], false)
            .map_err(validation)?;
        for row in imports
            .iter()
            .filter(|row| row.kind == llmlang_spg::unified_imports::ImportType::NativePackage)
        {
            let first_missing = self.pins.missing.is_none();
            let selection = self.pins.select(server, current, row);
            let describe = |error| {
                dependency_upgrade::unresolved(server, current, row, &self.pins.path, error)
            };
            let Some((id, provider)) = selection.map_err(describe)? else {
                // Preserve deferral so a conflicting second path still
                // wins over the first unavailable pin.
                if first_missing {
                    self.pins.missing = self.pins.missing.take().map(describe);
                }
                continue;
            };
            self.selected
                .insert((current_id.to_owned(), row.library.clone()), id.clone());
            if self.dependencies.insert(id.clone(), provider).is_none() {
                self.visit(server, provider, id)?;
            }
        }
        self.pins.path.pop();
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
        let active = server.active_unified(&row.library)?;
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
