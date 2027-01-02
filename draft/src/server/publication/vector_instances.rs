//! ADR-076 direct requirements for *instances* of closed generic vector bodies.
//! Only the caller has the specialization. Never update a generic function's
//! persisted summary or use this diagnostic to discharge a provider boundary.
use crate::receipt_fields::PROVIDER as VECTOR_PROVIDER_KEY;
mod source;
use super::*;
use llmlang_spg::canonical_ast as ast;
use llmlang_spg::hosted_vector::SelectedDispatch;

fn unsupported() -> crate::ServerError {
    validation("missing exact selected byte vector specialization")
}

fn occurrences(body: &Value, call: &PackageCall, signature: &Value) -> Result<Vec<String>> {
    let envelope: ast::AstEnvelope = serde_json::from_value(body.clone()).map_err(validation)?;
    envelope.validate().map_err(validation)?;
    typed_occurrences(body, call, signature)
}

fn typed_occurrences(body: &Value, call: &PackageCall, signature: &Value) -> Result<Vec<String>> {
    let mut sites = Vec::new();
    crate::dependency_upgrade::sites(body, "", &mut sites)?;
    let mut paths = Vec::new();
    for (path, reference) in sites {
        if &reference == call {
            let site = body.pointer(&path).ok_or_else(unsupported)?;
            if site["signature"] != *signature {
                return Err(unsupported());
            }
            paths.push(path);
        }
    }
    if paths.is_empty() {
        return Err(unsupported());
    }
    Ok(paths)
}

fn owner<'a>(owners: &[&'a Program], name: &str) -> Result<&'a Program> {
    let mut matching = owners.iter().copied().filter(|p| p.name == name);
    let program = matching.next().ok_or_else(unsupported)?;
    if !program.unified || matching.next().is_some() {
        return Err(unsupported());
    }
    Ok(program)
}

impl ClosureMembers {
    fn vector_instance(
        &self,
        owners: &[&Program],
        provider: &Program,
        id: &str,
        scoped: Option<&SelectedDispatch>,
    ) -> Result<Value> {
        let row = &provider.tables["functions"][id];
        let facts = crate::dependency_upgrade::effects::vector::facts(provider, id, row)?;
        let function = facts.function;
        let trap_pin = if let Some(trap) = facts.trap {
            let builtin = owner(owners, &trap.package_slot)?;
            let pin = unified_source::registered_builtin_selection(
                builtin,
                &trap,
                "builtin__trap",
                ("", ""),
            )?;
            if self.links.get(&(id.to_owned(), trap)) != Some(&pin)
                || !self
                    .selected_functions
                    .contains(&(builtin.name.clone(), pin.clone()))
            {
                return Err(unsupported());
            }
            Some(pin)
        } else {
            None
        };
        let mut callers = BTreeMap::new();
        let mut sites = Vec::new();
        let mut instance = None;
        for (name, caller, call, selected) in &self.requirements {
            if selected != id {
                continue;
            }
            let caller = caller.as_ref().ok_or_else(unsupported)?;
            let program = owner(owners, name)?;
            let source = program.tables["functions"]
                .get(caller)
                .ok_or_else(unsupported)?;
            if call.package_slot != provider.name
                || call.function_signature_hash != function.function_signature_hash
                || call.required_contract_hash != function.provided_contract_hash
                || !self
                    .selected_functions
                    .contains(&(name.clone(), caller.clone()))
                || self.links.get(&(caller.clone(), call.clone())) != Some(selected)
                || !self.bindings.contains(&(
                    provider.name.clone(),
                    call.required_interface_hash.clone(),
                    id.to_owned(),
                ))
            {
                return Err(unsupported());
            }
            let signature = ast::PackageCallSignature::byte_vector(call).map_err(validation)?;
            if !matches!(
                signature,
                ast::PackageCallSignature::Specialized {
                    type_arguments: [ast::ScalarType::U8],
                    ..
                }
            ) {
                return Err(unsupported());
            }
            let signature = json!(signature);
            if instance
                .replace(signature.clone())
                .is_some_and(|old| old != signature)
            {
                return Err(unsupported());
            }
            let paths = if let Some(scope) = scoped.filter(|s| &s.function().impl_hash == caller) {
                // The sealed encoder replays the complete named AST and scoped
                // borrow validation. No scope can be supplied by a stored row.
                scope.encode_staged(caller, source).map_err(validation)?;
                typed_occurrences(&source["canonical_body"], call, &signature)?
            } else {
                occurrences(&source["canonical_body"], call, &signature)?
            };
            *callers.entry(caller).or_insert(0usize) += paths.len();
            sites.push((name, caller, call, paths));
        }
        let signature = instance.ok_or_else(unsupported)?;
        // Shared U8 cloning needs no user clone dispatch. Both operations use
        // slice::len (USize) before reserving. Extend borrows its vector and
        // clone moves the owner out on success. The trap is a separate node.
        Ok(
            json!({"status":"complete","signature":signature,"direct_features":facts.lower_bound,
            "callers":callers,"sites_digest":hash(&sites)?,"trap_impl_hash":trap_pin}),
        )
    }

    /// Re-enumerate every incoming site with the decoded caller in a private
    /// membership view. This view has neither a version nor a publication digest.
    #[cfg(any())]
    pub(crate) fn staged_instances(
        &self,
        server: &Server,
        root: &Program,
        scope: &SelectedDispatch,
        checks: &[Value],
        baseline: &Value,
        features: &Value,
    ) -> Result<Value> {
        let pin = &scope.function().impl_hash;
        let row = root.tables["functions"].get(pin).ok_or_else(unsupported)?;
        scope.encode_staged(pin, row).map_err(validation)?;
        let mut view = Self {
            selected_functions: self.closed_functions()?.clone(),
            requirements: self.requirements.clone(),
            links: self.links.clone(),
            bindings: self.bindings.clone(),
            ..Default::default()
        };
        if !view
            .selected_functions
            .insert((root.name.clone(), pin.clone()))
        {
            return Err(unsupported());
        }
        let functions = features["functions"].as_object().ok_or_else(unsupported)?;
        if functions.len() != view.selected_functions.len()
            || view
                .selected_functions
                .iter()
                .any(|(name, id)| features["functions"][id]["owner"] != *name)
        {
            return Err(unsupported());
        }
        let mut sites = Vec::new();
        crate::dependency_upgrade::sites(&row["canonical_body"], "", &mut sites)?;
        if sites.len() != checks.len() || sites.is_empty() {
            return Err(unsupported());
        }
        let mut counts = BTreeMap::new();
        for ((path, call), check) in sites.into_iter().zip(checks) {
            let id = scope.selection()[VECTOR_PROVIDER_KEY]["bindings"][&call.qualified_interface]
                ["implementation"]
                .as_str()
                .ok_or_else(unsupported)?
                .to_owned();
            if check["call_site"] != format!("/canonical_body{path}")
                || check["impl_hash"] != id
                || check["caller_impl_hash"] != *pin
                || check["status"] != "VERIFIED"
                || !self
                    .selected_functions
                    .contains(&(call.package_slot.clone(), id.clone()))
                || !self.bindings.contains(&(
                    call.package_slot.clone(),
                    call.required_interface_hash.clone(),
                    id.clone(),
                ))
                || view
                    .links
                    .insert((pin.clone(), call.clone()), id.clone())
                    .is_some_and(|prev| prev != id)
            {
                return Err(unsupported());
            }
            view.requirements
                .insert((root.name.clone(), Some(pin.clone()), call, id.clone()));
            *counts.entry(id).or_insert(0usize) += 1;
        }
        let mut owners = vec![root];
        for slot in &self.providers {
            owners.push(server.state.snapshots.get(slot).ok_or_else(unsupported)?);
        }
        let mut rows = BTreeMap::new();
        for (id, prior) in baseline["instances"].as_object().ok_or_else(unsupported)? {
            let provider = owner(
                &owners,
                features["functions"][id]["owner"]
                    .as_str()
                    .ok_or_else(unsupported)?,
            )?;
            if !provider.tables["functions"].contains_key(id)
                || self.vector_instance(&owners, provider, id, None)? != *prior
            {
                return Err(unsupported());
            }
            let current = view.vector_instance(&owners, provider, id, Some(scope))?;
            let mut expected = prior.clone();
            if let Some(n) = counts.remove(id) {
                if !prior["callers"][pin].is_null()
                    || prior["sites_digest"] == current["sites_digest"]
                {
                    return Err(unsupported());
                }
                expected["callers"][pin] = json!(n);
                expected["sites_digest"] = current["sites_digest"].clone();
            }
            if current != expected {
                return Err(unsupported());
            }
            rows.insert(id, current);
        }
        if !counts.is_empty() {
            return Err(unsupported());
        }
        Ok(json!({"functions":view.selected_functions,"instances":rows}))
    }

    pub(super) fn vector_instances(
        &self,
        server: &Server,
        root: &Program,
        graph: &Value,
    ) -> Result<Option<Value>> {
        let mut owners = vec![root];
        for slot in &self.providers {
            owners.push(server.state.snapshots.get(slot).ok_or_else(unsupported)?);
        }
        let mut rows = BTreeMap::new();
        for (name, id) in &self.selected_functions {
            let Ok(provider) = owner(&owners, name) else {
                continue;
            };
            let Some(row) = provider.tables["functions"].get(id) else {
                continue;
            };
            if !unified_source::is_vector_clone(row) && !unified_source::is_vector_extend(row) {
                continue;
            }
            // A direct export can be invoked with other element types.
            if name == &root.name {
                continue;
            }
            let summary=self.vector_instance(&owners,provider,id,None).unwrap_or_else(|error|
                json!({"status":"incomplete","direct_features":null,"diagnostics":[error.message]}));
            rows.insert(id, summary);
        }
        if rows.is_empty() {
            return Ok(None);
        }
        let digest = hash(&(
            "adr-076/selected-vector-instances/v1",
            &graph["digest"],
            &rows,
        ))?;
        Ok(Some(
            json!({"digest":digest,"selected_graph_digest":graph["digest"],"instances":rows}),
        ))
    }
}

#[test]
fn vector_instance_refusals() -> Result<()> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/bootstrap_rust_compiller");
    let (program, _) = Server::load_snapshot(&path)?;
    for row in program.tables["functions"].values() {
        let mut body = row["canonical_body"].clone();
        let mut sites = Vec::new();
        crate::dependency_upgrade::sites(&body, "", &mut sites)?;
        for (path, call) in sites {
            let Ok(instance) = ast::PackageCallSignature::byte_vector(&call) else {
                continue;
            };
            let signature = json!(instance);
            if occurrences(&body, &call, &signature)?.len() < 2 {
                continue;
            }
            // Changing only one repeated occurrence must invalidate the group.
            body.pointer_mut(&path).unwrap()["signature"]["type_arguments"] = json!(["u64"]);
            assert!(occurrences(&body, &call, &signature).is_err());
            return Ok(());
        }
    }
    panic!("expected a repeated specialized call")
}
