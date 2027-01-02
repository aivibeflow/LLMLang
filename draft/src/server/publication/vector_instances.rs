//! ADR-076 direct requirements for *instances* of closed generic vector bodies.
//! Only the caller has the specialization. Never update a generic function's
//! persisted summary or use this diagnostic to discharge a provider boundary.
mod source;
use super::*;
use llmlang_spg::canonical_ast as ast;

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
            let paths = occurrences(&source["canonical_body"], call, &signature)?;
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
            let summary=self.vector_instance(&owners,provider,id).unwrap_or_else(|error|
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
