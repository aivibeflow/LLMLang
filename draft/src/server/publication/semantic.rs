//! Target-specific semantic reachability. Follow only forward semantic edges
//! and a contract's own rules. Never follow a version back to its members.
use super::*;
use llmlang_spg::{Relation, Row};

#[derive(Default)]
pub(super) struct Selection {
    pub(super) lifecycle_features: BTreeSet<&'static str>,
    pub(super) graphs: BTreeMap<String, Arc<Graph>>,
    // One signature resolver per unified owner for this target walk. No
    // cross-edition links or mutable catalog state enter a unified view.
    signatures: BTreeMap<String, llmlang_spg::Package>,
    // Recheck the complete seed independently of the rows reached by traversal.
    pub(super) static_roots: BTreeMap<String, (String, BTreeSet<String>)>,
    pub(super) rows: BTreeMap<String, BTreeMap<&'static str, BTreeSet<String>>>,
    pub(super) dependencies: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Default)]
pub(super) struct Edges {
    pub(super) functions: BTreeSet<String>,
    pub(super) packages: BTreeSet<PackageCall>,
    pub(super) retained_cleanups: BTreeSet<(String, String, String)>,
    pub(super) bindings: BTreeSet<(String, String)>,
}

impl Selection {
    /// Seed static storage once per reached owner, including data-only candidates.
    /// Only the build's own package exposes all matching structure bindings.
    pub(super) fn expand(
        &mut self,
        view: Walk<'_>,
        owner: &Program,
        key: &str,
        target: (&str, &str),
        root: Option<&str>,
        interface: Option<&str>,
    ) -> Result<Edges> {
        let server = view.server;
        let mut edges = Edges::default();
        if !owner.unified {
            return Ok(edges);
        }
        let first = !self.graphs.contains_key(key);
        if first {
            self.graphs
                .insert(key.into(), owner_graph(server, owner, view.views)?);
            // Keep the same Package::function_signature checks (including
            // named text), without cloning every body and run for each root.
            let tables = BTreeMap::from([(
                "function_signatures".to_owned(),
                owner.tables["function_signatures"].clone(),
            )]);
            self.signatures.insert(key.into(), llmlang_spg::Package::with_tables(
                owner.manifest.clone(), tables,
            ).as_unified_profile().map_err(validation)?);
            self.static_roots.insert(key.into(), (owner.name.clone(),
                owner.tables["static_variables"].keys().cloned().collect()));
        }
        let graph = &self.graphs[key];
        let rows = self.rows.entry(key.into()).or_default();
        let mut pending = Vec::new();
        let profile = TargetAbiProfile::for_native_target(target).ok();
        if first {
            for hash in owner.tables["static_variables"].keys() {
                pending.push(
                    graph
                        .get("static_variables", &[hash])
                        .ok_or_else(|| validation("missing static root"))?,
                );
            }
            if root.is_none() {
                if owner.tables["functions"].is_empty() {
                    pending.extend(
                        graph
                            .objects()
                            .filter(|node| node.object().table == "constants"),
                    );
                }
                for node in graph.objects() {
                    if let Row::ExactStructureBinding(binding) = &node.object().row {
                        if Some(&binding.target_abi_profile) == profile.as_ref() {
                            pending.push(node);
                        }
                    }
                }
            }
        }
        if let Some(hash) = root {
            pending.push(
                graph
                    .get("functions", &[hash])
                    .ok_or_else(|| validation(format!("missing implementation {hash}")))?,
            );
        }
        if let Some(hash) = interface {
            pending.push(
                graph
                    .get("interfaces", &[hash])
                    .ok_or_else(|| validation("missing bound interface"))?,
            );
        }
        while let Some(node) = pending.pop() {
            let object = node.object();
            let hash = &object.storage_key;
            if object.table == "functions" && Some(hash.as_str()) != root {
                edges.functions.insert(hash.clone());
                continue;
            }
            if !rows.entry(object.table).or_default().insert(hash.clone()) {
                continue;
            }
            match &object.row {
                Row::StaticVariable(_) => {
                    self.lifecycle_features.insert("lang.static.package");
                }
                Row::UnifiedFunction(function) => {
                    let signature = self.signatures[key]
                        .function_signature(&owner.tables["functions"][hash])
                        .map_err(validation)?;
                    use llmlang_spg::CallableKind;
                    match signature.callable_kind() {
                        CallableKind::Async => { self.lifecycle_features.insert("lang.task_stackless"); }
                        CallableKind::Suspending => { self.lifecycle_features.insert("lang.task_stackful"); }
                        CallableKind::Synchronous => {}
                    }
                    if function.canonical_body["body"]["kind"] == llmlang_spg::canonical_ast::hosted::KIND {
                        let catalog = Server::native_catalog(owner)?;
                        for name in crate::hosted::workers(&function.canonical_body)?.keys() {
                            let binding = catalog.get(name).ok_or_else(|| validation("missing local hosted callback"))?;
                            let (scope, id) = binding.select(target, &owner.tables["functions"])?;
                            if scope != crate::native::LINUX_X86_64 || target != scope {
                                return Err(validation("wrong hosted callback target"));
                            }
                            let interface = &binding.pin.interface_hash;
                            pending.push(graph.get("interfaces", &[interface])
                                .ok_or_else(|| validation("missing hosted callback interface"))?);
                            edges.functions.insert(id.to_owned());
                            edges.bindings.insert((interface.clone(), id.to_owned()));
                        }
                    }
                    if llmlang_spg::checked_callback::invokes_callback(&function.canonical_body) {
                        if target != ("", "") && profile.is_none() {
                            return Err(validation(format!(
                                "unsupported callback target {target:?}"
                            )));
                        }
                        self.lifecycle_features.insert("lang.indirect_call");
                        for kind in [
                            &signature.typed["parameters"][0]["type"],
                            &signature.typed["result"],
                        ] {
                            match kind.as_str() {
                                Some("U64") => {
                                    self.lifecycle_features.insert("lang.type.u64");
                                }
                                Some("I64") => {
                                    self.lifecycle_features.insert("lang.type.i64");
                                }
                                _ => {}
                            }
                        }
                    }
                    if !llmlang_spg::target_matches((&function.arch, &function.os), target) {
                        return Err(validation(format!(
                            "implementation {hash} has incompatible target {target:?}"
                        )));
                    }
                }
                Row::Contract(contract) => {
                    if let Some(state) = &contract.state_signature {
                        obligations::collect_package_calls(state, &mut edges.packages)?;
                    }
                    pending.extend(node.incoming().filter_map(|(relation, source)| {
                        (relation == Relation::OwningContract
                            && matches!(source.object().row, Row::ContractRule(_)))
                        .then_some(source)
                    }));
                }
                Row::ContractRule(rule) => {
                    for ir in [&rule.predicate, &rule.check_boundary]
                        .into_iter()
                        .flatten()
                    {
                        obligations::collect_package_calls(ir, &mut edges.packages)?;
                    }
                }
                Row::ExactStructureLayout(_) => {
                    let layout = graph
                        .exact_structure_layout(hash)
                        .ok_or_else(|| validation("missing selected layout"))?;
                    if target != ("", "") && Some(layout.target_abi_profile()) != profile.as_ref() {
                        return Err(validation(format!(
                            "layout {hash} incompatible with target {target:?}"
                        )));
                    }
                }
                Row::ExactStructure(record) => {
                    let name = string(&record.canonical_declaration, "name")?;
                    if target != ("", "") {
                        let mut declared = false;
                        let mut selected = None;
                        for binding in graph.objects() {
                            let Row::ExactStructureBinding(row) = &binding.object().row else {
                                continue;
                            };
                            if row.structure_name != name {
                                continue;
                            }
                            declared = true;
                            if Some(&row.target_abi_profile) == profile.as_ref() {
                                if row.version_hash != Server::unified_version_hash(owner)?
                                    || graph
                                        .exact_structure_type(&row.type_hash)
                                        .is_none_or(|(_, layout)| layout.declaration_hash() != hash)
                                    || selected.replace(binding).is_some()
                                {
                                    return Err(validation(format!(
                                        "conflicting structure binding for {name} on {target:?}"
                                    )));
                                }
                            }
                        }
                        if declared {
                            pending.push(selected.ok_or_else(|| {
                                validation(format!(
                                    "missing structure binding for {name} on {target:?}"
                                ))
                            })?);
                        }
                    }
                    if let Some(operation) = record.canonical_declaration["cleanup"].as_str() {
                        self.lifecycle_features.insert("lang.cleanup");
                        if name.rsplit_once('.').map(|(namespace, _)| namespace)
                            != Some(owner.name.as_str())
                        {
                            // A retained signature declaration does not move
                            // ownership of the destructor into the importer.
                            edges.retained_cleanups.insert((
                                hash.clone(),
                                name.into(),
                                operation.into(),
                            ));
                        } else {
                            let (interface, implementation) =
                                cleanup(owner, hash, name, operation, target)?;
                            pending.push(
                                graph
                                    .get("interfaces", &[&interface])
                                    .ok_or_else(|| validation("missing cleanup interface"))?,
                            );
                            edges.functions.insert(implementation.clone());
                            edges.bindings.insert((interface, implementation));
                        }
                    }
                }
                _ => {}
            }
            pending.extend(node.outgoing().filter_map(|(relation, child)| {
                (!matches!(relation, Relation::Version | Relation::SelectedMember)).then_some(child)
            }));
        }
        Ok(edges)
    }

    /// Closed literals have no inter-static reads. Use dependency-first package
    /// order with canonical owner and hash tie breaks, even on diamonds.
    pub(super) fn finish(&self) -> Result<Vec<(String, String)>> {
        for (owner, graph) in &self.graphs {
            let types = self.rows[owner]
                .get("structure_types")
                .into_iter()
                .flatten();
            graph
                .check_exact_type_layouts(
                    types.map(|hash| (hash.as_str(), format!("{owner}/{hash}"))),
                )
                .map_err(validation)?;
        }
        let mut remaining: BTreeSet<_> = self.rows.keys().cloned().collect();
        let mut order = vec![];
        while !remaining.is_empty() {
            let next = remaining
                .iter()
                .find(|key| {
                    self.dependencies
                        .get(*key)
                        .is_none_or(|deps| deps.is_disjoint(&remaining))
                })
                .cloned()
                .ok_or_else(|| {
                    validation(format!("initialization dependency cycle: {remaining:?}"))
                })?;
            remaining.remove(&next);
            for hash in self.rows[&next]
                .get("static_variables")
                .into_iter()
                .flatten()
            {
                order.push((next.clone(), hash.clone()));
            }
        }
        Ok(order)
    }
}

/// Resolve a retained nominal declaration through its exact namespace slot.
/// The importer owns no cleanup implementation or runtime call pin here.
/// Returning a semantic requirement makes normal provider traversal include
/// the selected destructor, its dependencies, statics and receipts.
pub(super) fn retained_cleanup(
    server: &Server,
    owner: &Program,
    required: &mut crate::unified_resolution::RequiredPins,
    replacement: Option<&Program>,
    target: (&str, &str),
    hash: &str,
    name: &str,
    operation: &str,
) -> Result<Option<PackageCall>> {
    let (slot, _) = name
        .rsplit_once('.')
        .ok_or_else(|| validation("unqualified cleanup owner"))?;
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let import =
        unified_imports::resolve_import(&imports, slot, unified_imports::ImportType::NativePackage)
            .map_err(validation)?;
    if import.version.is_none() {
        return Err(validation(
            "retained cleanup requires an exact native package pin",
        ));
    }
    let Some((_, provider)) = required.select_in(server, owner, import, replacement)? else {
        return Ok(None);
    };
    let declaration = owner.tables["structures"]
        .get(hash)
        .ok_or_else(|| validation("missing retained cleanup declaration"))?;
    if provider.name != slot
        || provider.tables["structures"].get(hash) != Some(declaration)
        || declaration["canonical_declaration"]["name"] != name
        || declaration["canonical_declaration"]["cleanup"] != operation
    {
        return Err(validation(format!(
            "retained cleanup declaration differs from {slot} at {hash}"
        )));
    }
    let graph = publication_view(server, provider)?;
    let profile = TargetAbiProfile::for_native_target(target).map_err(validation)?;
    let mut bindings = graph.objects().filter_map(|node| match &node.object().row {
        Row::ExactStructureBinding(row)
            if row.structure_name == name && row.target_abi_profile == profile =>
        {
            Some(row)
        }
        _ => None,
    });
    let selected = bindings
        .next()
        .ok_or_else(|| validation(format!("missing retained layout for {name}")))?;
    if bindings.next().is_some()
        || selected.version_hash != Server::unified_version_hash(provider)?
        || graph
            .exact_structure_type(&selected.type_hash)
            .is_none_or(|(_, layout)| layout.declaration_hash() != hash)
    {
        return Err(validation(format!(
            "ambiguous or stale retained cleanup layout for {name}"
        )));
    }
    let (interface, _) = cleanup(provider, hash, name, operation, target)?;
    let public = &provider.tables["interfaces"][&interface];
    let call = PackageCall {
        package_slot: slot.into(),
        qualified_interface: format!("{name}.{operation}"),
        required_interface_hash: interface,
        function_signature_hash: string(public, "function_signature_hash")?.into(),
        required_contract_hash: string(public, "public_contract_hash")?.into(),
    };
    call.validate().map_err(validation)?;
    Ok(Some(call))
}

/// Resolve the declaration's operation under its owner's exact selected version.
/// Native lowering independently requires its replayed resource evidence.
fn cleanup(
    owner: &Program,
    hash: &str,
    name: &str,
    operation: &str,
    target: (&str, &str),
) -> Result<(String, String)> {
    use llmlang_spg::structure::{receiver_type, ReceiverMode};
    let qualified = format!("{name}.{operation}");
    let catalog = Server::native_catalog(owner)?;
    let binding = catalog
        .get(&qualified)
        .filter(|binding| binding.associated)
        .ok_or_else(|| validation(format!("missing owner cleanup {qualified}")))?;
    let (_, implementation) = binding.select(target, &owner.tables["functions"])?;
    let row = &owner.tables["functions"][implementation];
    let package = owner.package();
    let signature = package.function_signature(row).map_err(validation)?;
    let typed = &signature.typed;
    if !matches!(typed["parameters"].as_array().map(Vec::as_slice), Some([p]) if p["name"]=="self"
        && receiver_type(&p["type"]) == Some((hash,ReceiverMode::Exclusive)))
        || typed["result"] != "Unit"
        || typed.get("type_parameters").is_some()
        || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || row["canonical_body"].get("foreign").is_some()
        || super::super::native::requires_unsafe_call(&owner.manifest.language_version, typed, row)
        || owner.tables["interfaces"][&binding.pin.interface_hash]["function_signature_hash"]
            != row["function_signature_hash"]
    {
        return Err(validation(format!(
            "invalid cleanup receiver or safety for {qualified}"
        )));
    }
    for pin in [
        binding.pin.required_contract_hash.as_str(),
        string(row, "provided_contract_hash")?,
    ] {
        if owner.tables["contracts"]
            .get(pin)
            .is_none_or(|contract| contract["contract_kind"] != "function")
            || owner.tables["contract_rules"].values().any(|rule| {
                rule["contract_hash"] == pin
                    && matches!(rule["kind"].as_str(), Some("requires" | "safety_requires"))
            })
        {
            return Err(validation(format!(
                "invalid cleanup contract {pin} for {qualified}"
            )));
        }
    }
    if row["canonical_body"]["body"]["kind"] == "file_release" {
        let release = llmlang_spg::canonical_ast::file_release::FileRelease::from_body(
            &row["canonical_body"],
        )
        .map_err(validation)?;
        let resource = &package.tables["structures"][hash]["canonical_declaration"]["resource"];
        if release.record_impl_hash != hash
            || resource["field"] != release.field
            || resource["profile"] != "linux_file_descriptor"
        {
            return Err(validation("cleanup body has wrong receiver"));
        }
    } else if package.tables["structures"][hash]["canonical_declaration"]["resource"].is_object() {
        super::super::native_resource::require_consuming_cleanup(row)?;
    }
    Ok((
        binding.pin.interface_hash.clone(),
        implementation.to_owned(),
    ))
}

/// A structure binding is a publication root even if no function mentions
/// it. Check each ABI independently without resolving other targets' imports
/// in a single-target build. Each selected cleanup is itself a binding root.
pub(super) fn check_bound_lifecycle(graph: &Graph, owner: &Program) -> Result<()> {
    let mut seen = BTreeSet::new();
    for node in graph.objects() {
        let Row::ExactStructureBinding(binding) = &node.object().row else {
            continue;
        };
        let mut pending = vec![node];
        while let Some(current) = pending.pop() {
            let object = current.object();
            if !seen.insert((
                &binding.target_abi_profile,
                object.table,
                &object.storage_key,
            )) {
                continue;
            }
            if let Row::ExactStructure(record) = &object.row {
                let declaration = &record.canonical_declaration;
                if let Some(operation) = declaration["cleanup"].as_str() {
                    let profile =
                        llmlang_spg::abi_contract::target_profile(&binding.target_abi_profile.abi)
                            .map_err(validation)?;
                    let target = (profile.arch, profile.os);
                    if TargetAbiProfile::for_native_target(target).map_err(validation)?
                        != binding.target_abi_profile
                    {
                        return Err(validation("unsupported cleanup binding ABI revision"));
                    }
                    cleanup(
                        owner,
                        &record.struct_impl_hash,
                        string(declaration, "name")?,
                        operation,
                        target,
                    )?;
                }
            }
            pending.extend(current.outgoing().filter_map(|(relation, child)| {
                matches!(
                    relation,
                    Relation::StructureType | Relation::StructureLayout | Relation::Structure
                )
                .then_some(child)
            }));
        }
    }
    Ok(())
}
