//! Target-specific semantic reachability. Follow only forward semantic edges
//! and a contract's own rules. Never follow a version back to its members.
use super::*;
use llmlang_spg::{Node, Relation, Row};

#[derive(Default)]
pub(super) struct Selection {
    pub(super) lifecycle_features: BTreeSet<&'static str>,
    pub(super) graphs: BTreeMap<String, Arc<Graph>>,
    // Start with signatures only. Local record operations also need their
    // owner's checked declarations and layouts, never a merged provider view.
    packages: BTreeMap<String, llmlang_spg::Package>,
    // Recheck the complete seed independently of the rows reached by traversal.
    pub(super) static_roots: BTreeMap<String, (String, BTreeSet<String>)>,
    pub(super) rows: BTreeMap<String, BTreeMap<&'static str, BTreeSet<String>>>,
    pub(super) dependencies: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Default)]
pub(super) struct Edges {
    pub(super) functions: BTreeSet<String>,
    pub(super) runtime_packages: BTreeSet<PackageCall>,
    pub(super) declarations: BTreeMap<String, Declarations>,
    pub(super) packages: BTreeSet<PackageCall>,
    pub(super) retained_cleanups: BTreeSet<(String, String, String)>,
    pub(super) bindings: BTreeSet<(String, String)>,
}

/// Pins copied into the importer are evidence about the provider, not
/// independent local definitions. Group them by the exact namespace slot.
#[derive(Default)]
pub(super) struct Declarations {
    literals: BTreeSet<String>,
    enums: BTreeSet<String>,
    records: BTreeMap<String, Option<String>>,
}

impl Declarations {
    pub(super) fn check(
        &self, owner: &Program, slot: &str, version: &str, provider: &Program,
    ) -> Result<()> {
        if provider.name != slot || Server::unified_version_hash(provider)? != version {
            return Err(validation("declaration provider differs from the selected import"));
        }
        if !self.literals.is_empty() {
            let mut selected = BTreeMap::new();
            Server::collect_selected_literals(slot, version, provider, &mut selected)?;
            for pin in &self.literals {
                if selected.get(pin.as_str()).copied() != Some(&owner.tables["constants"][pin]) {
                    return Err(validation("retained literal differs from the selected provider declaration"));
                }
            }
        }
        // The catalog can contain unselected rows. Require the exact
        // declaration (including any structure contract) in the selected set.
        let manifest = &provider.tables["versions"][version]["selected_manifest"];
        for (table, pin) in self.enums.iter().map(|pin| ("constants", pin))
            .chain(self.records.keys().map(|pin| ("structures", pin)))
        {
            if !manifest[table].as_array().is_some_and(|rows| rows.iter().any(|v| v == pin))
                || provider.tables[table].get(pin) != Some(&owner.tables[table][pin])
            {
                return Err(validation(format!("retained {table}/{pin} differs from selected {slot}")));
            }
        }
        Ok(())
    }
}

/// Nominal operands need not copy a layout. If one is present, select it
/// in that owner's graph and follow its inline field dependencies as well.
fn retained_layout<'a>(
    graph: &'a Graph, owner: &Program, hash: &str, profile: Option<&TargetAbiProfile>,
    pending: &mut Vec<Node<'a>>,
) -> Result<Option<String>> {
    let Some(profile) = profile else { return Ok(None) };
    if !owner.tables["structure_layouts"].keys().any(|key| {
        graph.exact_structure_layout(key).is_some_and(|layout|
            layout.declaration_hash() == hash && layout.target_abi_profile() == profile)
    }) {
        return Ok(None);
    }
    let layout = graph.select_declaration_layout(&owner.tables, hash, profile).map_err(validation)?;
    let ty = layout.type_hash().map_err(validation)?;
    pending.push(graph.get("structure_types", &[&ty])
        .or_else(|| graph.get("structure_layouts", &[layout.layout_hash()]))
        .ok_or_else(|| validation("missing retained layout"))?);
    Ok(Some(layout.layout_hash().into()))
}

fn local_record(node: Node<'_>, owner: &str) -> bool {
    matches!(&node.object().row, Row::ExactStructure(record)
        if record.canonical_declaration["name"].as_str()
            .and_then(|name| name.rsplit_once('.'))
            .is_some_and(|(slot, _)| slot == owner))
}

/// Only an actual binding resolves a shared prototype. A caller's retained
/// interface is reached through ordinary graph edges and owns no such rows.
fn bound_interface<'a>(
    graph: &'a Graph, owner: &Program, hash: &str, profile: Option<&TargetAbiProfile>,
    pending: &mut Vec<Node<'a>>,
) -> Result<()> {
    let node = graph.get("interfaces", &[hash])
        .ok_or_else(|| validation("missing bound interface"))?;
    let Row::UnifiedInterface(revision) = &node.object().row else {
        return Err(validation("expected a unified bound interface"));
    };
    pending.push(node);
    for name in graph.signature_structure_names(&revision.function_signature_hash) {
        let profile = profile.ok_or_else(|| validation("a shared signature requires a selected ABI"))?;
        pending.push(graph.structure_binding(Server::unified_version_hash(owner)?, name, profile)
            .ok_or_else(|| validation(format!("missing selected structure binding for {name}")))?);
    }
    Ok(())
}

/// The local publication has a single version. Graph admission checks
/// every binding's version edge and rejects duplicate primary keys.
fn record_binding<'a>(
    graph: &'a Graph, version: &str, name: &str, profile: &TargetAbiProfile,
) -> Option<(Node<'a>, &'a str)> {
    let node = graph.structure_binding(version, name, profile)?;
    let Row::ExactStructureBinding(row) = &node.object().row else { return None };
    Some((node, &row.type_hash))
}

/// A local record can be used without a public structure binding. Only the
/// checked operation determines which stored representation it consumes.
fn uses_local_record(function: Node<'_>, owner: &str) -> bool {
    function.outgoing().any(|(relation, child)| match relation {
        Relation::Structure => local_record(child, owner),
        Relation::Signature => child.outgoing().any(|(r, n)| r == Relation::Structure && local_record(n, owner)),
        _ => false,
    })
}

/// A package call pins the callee's arguments in its body. A loan of a
/// field also needs the caller's enclosing record. Resolve that record here,
/// before linking, without consulting provider bodies or proof obligations.
fn operation_layouts(
    graph: &Graph, package: &llmlang_spg::Package, owner: &str, row: &Value,
    foreign_target: (&str, &str),
) -> Result<BTreeMap<String, llmlang_spg::structure_layout::ExactLayout>> {
    // A direct C aggregate signature pins the declaration but carries no
    // field layout. Resolve it in its own package before linking providers.
    if crate::unified_source::is_foreign_row(package, row) {
        let signature = package.function_signature(row).map_err(validation)?;
        let abi = TargetAbiProfile::for_native_target(foreign_target).map_err(validation)?;
        let parameters = signature.typed["parameters"].as_array()
            .ok_or_else(|| validation("missing foreign signature parameters"))?;
        return Ok(package.foreign_layouts(
            &abi.abi,
            parameters.iter().map(|p| &p["type"]).chain([&signature.typed["result"]]),
        ).map_err(validation)?.exact);
    }
    if !crate::record_call::covers(row) || crate::record_call::external(row)?.is_none() {
        return Ok(crate::structural_result::checked_row(package, row)?
            .map(|checked| checked.layouts).unwrap_or_default());
    }
    let signature = package.function_signature(row).map_err(validation)?;
    let target = llmlang_spg::target_scope(row).map_err(validation)?;
    let (named, body) = crate::record_call::author(
        package, owner, &signature, string(row, "provided_contract_hash")?,
        string(&row["named_text"], "text")?, target,
    )?;
    if body != row["canonical_body"] || serde_json::to_value(named)? != row["named_text"] {
        return Err(validation("changed record call requirement"));
    }
    let profile = TargetAbiProfile::for_native_target(target).map_err(validation)?;
    let parameters = signature.typed["parameters"].as_array()
        .ok_or_else(|| validation("missing record parameters"))?;
    let mut layouts = BTreeMap::new();
    for kind in parameters.iter().map(|p| &p["type"]).chain([&signature.typed["result"]]) {
        let Some((pin, _)) = llmlang_spg::structure::receiver_type(kind) else { continue };
        let layout = graph.select_declaration_layout(&package.tables, pin, &profile).map_err(validation)?;
        if graph.exact_structure_type(&layout.type_hash().map_err(validation)?).is_none() {
            return Err(validation("missing checked record type"));
        }
        layouts.insert(pin.to_owned(), layout.clone());
    }
    Ok(layouts)
}

/// Complete the all-target selection from the actual implementations. A
/// declaration in a signature does not identify the chosen representation.
/// Keep only types not already pinned by a binding, body or enclosing layout.
pub(crate) fn complete_manifest<P: std::borrow::Borrow<llmlang_spg::Package>>(
    graph: &Graph, mut selection: PublicationSelection, owner: &str,
    tables: &llmlang_spg::Tables,
    package: impl FnOnce(&llmlang_spg::selected_manifest::SelectedManifest) -> Result<P>,
) -> Result<llmlang_spg::selected_manifest::SelectedManifest> {
    let (manifest, mut covered) = llmlang_spg::graph_membership::selected_manifest_and_layouts(
        graph, &selection,
    ).map_err(validation)?;
    // A nominal signature still reaches its declaration when the last
    // required type row is missing. Replay independently of stored types.
    if manifest.implementations.is_empty() || manifest.structures.is_empty() {
        return Ok(manifest);
    }
    let local = manifest.structures.iter().any(|pin| {
        graph.get("structures", &[pin]).is_some_and(|node| local_record(node, owner))
    });
    let cases = !manifest.bindings.is_empty()
        && tables["contract_rules"].values().any(|rule| rule["kind"] == "function_case");
    if !local && !cases {
        return Ok(manifest);
    }
    let package = package(&manifest)?;
    let package = package.borrow();
    if cases {
        crate::changes::check_bound_cases(package, graph, &manifest)?;
    }
    if !local {
        return Ok(manifest);
    }
    let mut required = BTreeMap::new();
    for id in &manifest.implementations {
        let function = graph.get("functions", &[id])
            .ok_or_else(|| validation("missing selected implementation"))?;
        if !uses_local_record(function, owner) {
            continue;
        }
        // Callback admission checks a concrete host representation even for
        // a portable body. The signature commits only to its declaration.
        if let Some(layout) = graph.checked_record_layout(id) {
            if !covered.contains(layout.layout_hash()) {
                required.entry(layout.layout_hash().to_owned()).or_insert(None);
            }
            continue;
        }
        let row = &tables["functions"][id];
        let foreign = crate::unified_source::is_foreign_row(package, row);
        let scope = llmlang_spg::target_scope(row).map_err(validation)?;
        // A binding can narrow a C declaration's scope (U-BND-3).
        // One declaration can require several ABI layouts in the publication.
        let mut targets = BTreeSet::new();
        if foreign && (scope.0.is_empty() || scope.1.is_empty()) {
            targets.extend(selection.bindings.iter().filter(|b| &b.impl_hash == id)
                .map(|b| (b.arch.as_str(), b.os.as_str())));
        }
        if targets.is_empty() || selection.entry_point.as_ref() == Some(id) {
            targets.insert(scope);
        }
        for target in targets {
            for (pin, layout) in operation_layouts(graph, package, owner, row, target)? {
                let declaration = graph.get("structures", &[&pin])
                    .ok_or_else(|| validation("missing checked record declaration"))?;
                if !covered.contains(layout.layout_hash()) && local_record(declaration, owner) {
                    // C aggregate arguments require an exact layout even if no
                    // structure type is stored. An ordinary use also pins the type.
                    let ty = required.entry(layout.layout_hash().to_owned()).or_insert(None);
                    if !foreign {
                        *ty = Some(layout.type_hash().map_err(validation)?);
                    }
                }
            }
        }
    }
    if required.is_empty() {
        return Ok(manifest);
    }
    let mut pending = required.keys().map(|hash| graph.get("structure_layouts", &[hash])
        .ok_or_else(|| validation("missing checked record layout"))).collect::<Result<Vec<_>>>()?;
    while let Some(node) = pending.pop() {
        for (relation, child) in node.outgoing() {
            if relation == Relation::StructureLayout && covered.insert(child.object().storage_key.clone()) {
                pending.push(child);
            }
        }
    }
    for (layout, ty) in required {
        if !covered.contains(&layout) {
            match ty {
                Some(ty) => selection.structure_type_roots.push(ty),
                None => selection.structure_layout_roots.push(layout),
            }
        }
    }
    selected_manifest_from_graph(graph, &selection).map_err(validation)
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
        seed: TargetRoot<'_>,
    ) -> Result<Edges> {
        let server = view.server;
        let root = seed.implementation();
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
            self.packages.insert(key.into(), llmlang_spg::Package::with_tables(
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
            if matches!(seed, TargetRoot::Package) {
                if owner.tables["functions"].is_empty() || storage_publication(owner) {
                    for pin in declared_constants(&owner.tables, Some(&owner.name)) {
                        pending.push(graph.get("constants", &[pin])
                            .ok_or_else(|| validation("missing declared constant"))?);
                    }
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
        if let TargetRoot::Declarations(pins) = seed {
            for pin in pins.literals.union(&pins.enums) {
                pending.push(graph.get("constants", &[pin])
                    .ok_or_else(|| validation("missing selected constant"))?);
            }
            for (hash, copied) in &pins.records {
                pending.push(graph.get("structures", &[hash])
                    .ok_or_else(|| validation("missing selected structure"))?);
                let selected = retained_layout(graph, owner, hash, profile.as_ref(), &mut pending)?;
                if copied.is_some() && *copied != selected {
                    return Err(validation(format!("retained structure layout differs for {hash}")));
                }
            }
        }
        if let TargetRoot::Function(_, Some(hash)) = seed {
            bound_interface(graph, owner, hash, profile.as_ref(), &mut pending)?;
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
            // Non-root functions were queued above. Only the reached
            // implementation can contribute executable call sites here.
            if matches!(&object.row, Row::UnifiedFunction(_)) {
                edges.runtime_packages.extend(node.package_references().iter().cloned());
            } else {
                edges.packages.extend(node.package_references().iter().cloned());
            }
            match &object.row {
                Row::Constant(constant) => {
                    if let Some(slot) = crate::changes::external_literal_owner(&owner.name, &owner.tables["constants"][hash]) {
                        edges.declarations.entry(slot.into()).or_default().literals.insert(hash.clone());
                    } else if constant.canonical_declaration["kind"] == "enum" {
                        if let Some((slot, _)) = constant.name.rsplit_once('.').filter(|(slot, _)| *slot != owner.name) {
                            edges.declarations.entry(slot.into()).or_default().enums.insert(hash.clone());
                        }
                    }
                }
                Row::StaticVariable(_) => {
                    self.lifecycle_features.insert("lang.static.package");
                }
                Row::UnifiedFunction(function) => {
                    let row = &owner.tables["functions"][hash];
                    let package = self.packages.get_mut(key)
                        .ok_or_else(|| validation("missing selected package view"))?;
                    if profile.is_some() && uses_local_record(node, &owner.name) {
                        if let Some(layout) = graph.checked_record_layout(hash) {
                            if Some(layout.target_abi_profile()) == profile.as_ref() {
                                pending.push(graph.get("structure_layouts", &[layout.layout_hash()])
                                    .ok_or_else(|| validation("missing checked callback layout"))?);
                            }
                        } else {
                            // Load the complete local view once per reached owner.
                            if package.tables["structures"].is_empty() {
                                *package = owner.package();
                            }
                            for layout in operation_layouts(graph, package, &owner.name, row, target)?.into_values() {
                                let selected = if crate::unified_source::is_foreign_row(package, row) {
                                    graph.get("structure_layouts", &[layout.layout_hash()])
                                } else {
                                    graph.get("structure_types", &[&layout.type_hash().map_err(validation)?])
                                };
                                pending.push(selected.ok_or_else(|| validation("missing checked record representation"))?);
                            }
                        }
                    }
                    let signature = package.function_signature(row).map_err(validation)?;
                    use llmlang_spg::CallableKind;
                    match signature.callable_kind() {
                        CallableKind::Async => { self.lifecycle_features.insert("lang.task_stackless"); }
                        CallableKind::Suspending => { self.lifecycle_features.insert("lang.task_stackful"); }
                        CallableKind::Synchronous => {}
                    }
                    if function.canonical_body["body"]["kind"] == llmlang_spg::canonical_ast::hosted::KIND {
                        let catalog = Server::native_catalog(owner)?;
                        for name in crate::hosted::workers(&function.canonical_body)?.keys() {
                            let binding = crate::hosted::worker_binding(&catalog, name)?;
                            let (scope, id) = binding.select(target, &owner.tables["functions"])?;
                            if scope != crate::native::LINUX_X86_64 || target != scope {
                                return Err(validation("wrong hosted callback target"));
                            }
                            let interface = &binding.pin.interface_hash;
                            bound_interface(graph, owner, interface, profile.as_ref(), &mut pending)?;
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
                Row::Contract(_) => {
                    pending.extend(node.incoming().filter_map(|(relation, source)| {
                        (relation == Relation::OwningContract
                            && matches!(source.object().row, Row::ContractRule(_)))
                        .then_some(source)
                    }));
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
                    if let Some((slot, _)) = name.rsplit_once('.').filter(|(slot, _)| *slot != owner.name) {
                        let layout = retained_layout(graph, owner, hash, profile.as_ref(), &mut pending)?;
                        edges.declarations.entry(slot.into()).or_default().records.insert(hash.clone(), layout);
                    }
                    if target != ("", "") && !owner.tables["structure_bindings"].is_empty() {
                        let version = Server::unified_version_hash(owner)?;
                        if let Some((binding, ty)) = profile.as_ref()
                            .and_then(|abi| record_binding(graph, version, name, abi))
                        {
                            if graph.exact_structure_type(ty)
                                .is_none_or(|(_, layout)| layout.declaration_hash() != hash)
                            {
                                return Err(validation(format!(
                                    "conflicting structure binding for {name} on {target:?}"
                                )));
                            }
                            pending.push(binding);
                        } else if graph.has_structure_binding(version, name) {
                            return Err(validation(format!(
                                "missing structure binding for {name} on {target:?}"
                            )));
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
                            bound_interface(graph, owner, &interface, profile.as_ref(), &mut pending)?;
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
        // A retained layout can be reached directly, without a type row.
        // Check one closure across all owners, using only the rows selected
        // for this target. An unrelated catalog entry cannot supply a pin.
        let mut layouts = BTreeMap::new();
        let mut types = Vec::new();
        for (owner, graph) in &self.graphs {
            let rows = &self.rows[owner];
            let selected = rows.get("structure_layouts");
            for ty in rows.get("structure_types").into_iter().flatten() {
                let (_, layout) = graph.exact_structure_type(ty)
                    .ok_or_else(|| validation(format!("missing exact structure type {owner}/{ty}")))?;
                if !selected.is_some_and(|hashes| hashes.contains(layout.layout_hash())) {
                    return Err(validation(format!("missing selected layout for {owner}/{ty}")));
                }
                types.push((layout.layout_hash(), format!("{owner}/{ty}")));
            }
            for hash in selected.into_iter().flatten() {
                let layout = graph.exact_structure_layout(hash)
                    .ok_or_else(|| validation(format!("missing selected layout {owner}/{hash}")))?;
                layouts.insert(hash.as_str(), (owner, layout));
            }
        }
        // Visit type roots first so a conflict through an inline field
        // retains the field path in the diagnostic.
        let direct = layouts.iter().map(|(&hash, (owner, _))| (hash, format!("{owner}/{hash}")));
        llmlang_spg::structure_layout::check_layout_closure(direct.chain(types), |hash| {
            layouts.get(hash).map(|(_, layout)| *layout)
        }).map_err(validation)?;
        // Count edges only between selected owners. Keep the same lexical
        // tie break each time a provider makes another owner ready.
        let mut ready = BTreeSet::new();
        let mut waiting = BTreeMap::new();
        let mut dependents = BTreeMap::<&str, Vec<&str>>::new();
        for owner in self.rows.keys() {
            let mut count = 0usize;
            for provider in self.dependencies.get(owner).into_iter().flatten() {
                if self.rows.contains_key(provider) {
                    dependents.entry(provider).or_default().push(owner);
                    count += 1;
                }
            }
            if count == 0 {
                ready.insert(owner.as_str());
            } else {
                waiting.insert(owner.as_str(), count);
            }
        }
        let mut order = vec![];
        while let Some(next) = ready.pop_first() {
            for hash in self.rows[next].get("static_variables").into_iter().flatten() {
                order.push((next.to_owned(), hash.clone()));
            }
            for &owner in dependents.get(next).into_iter().flatten() {
                let count = waiting.get_mut(owner)
                    .ok_or_else(|| validation("inconsistent initialization dependency count"))?;
                *count -= 1;
                if *count == 0 {
                    waiting.remove(owner);
                    ready.insert(owner);
                }
            }
        }
        if let Some(mut next) = waiting.keys().next().copied() {
            // A dependent can be blocked by a cycle without belonging to it.
            // Follow pending edges until the first repetition and omit the prefix.
            let mut path = Vec::new();
            let mut positions = BTreeMap::new();
            loop {
                if let Some(start) = positions.insert(next, path.len()) {
                    path.push(next);
                    return Err(validation(format!(
                        "initialization dependency cycle: {}", path[start..].join(" -> ")
                    )));
                }
                path.push(next);
                next = self.dependencies[next].iter().map(String::as_str)
                    .find(|name| waiting.contains_key(*name))
                    .ok_or_else(|| validation("missing initialization dependency"))?;
            }
        }
        Ok(order)
    }
}

/// Resolve a retained nominal declaration through its exact namespace slot.
/// The importer owns no cleanup implementation or runtime call pin here.
/// Returning a semantic requirement makes normal provider traversal include
/// the selected destructor, its dependencies, statics and receipts.
pub(crate) fn retained_cleanup(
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
    let graph = owner_graph(server, provider, None)?;
    let profile = TargetAbiProfile::for_native_target(target).map_err(validation)?;
    let version = Server::unified_version_hash(provider)?;
    let (_, ty) = record_binding(&graph, version, name, &profile)
        .ok_or_else(|| validation(format!("missing retained layout for {name}")))?;
    if graph.exact_structure_type(ty)
        .is_none_or(|(_, layout)| layout.declaration_hash() != hash)
    {
        return Err(validation(format!(
            "ambiguous or stale retained cleanup layout for {name}"
        )));
    }
    // The provider owns the representation. A nominal-only caller need not
    // duplicate it, but copied layout metadata must agree with the selection.
    let selected_type = provider.tables["structure_types"]
        .get(ty)
        .ok_or_else(|| validation(format!("missing retained type for {name}")))?;
    let selected_layout = string(selected_type, "layout_hash")?;
    let abi = serde_json::to_value(&profile)?;
    for (pin, row) in &owner.tables["structure_layouts"] {
        if row["struct_impl_hash"] == hash
            && row["target_abi_profile"] == abi
            && (pin != selected_layout
                || provider.tables["structure_layouts"].get(pin) != Some(row))
        {
            return Err(validation(format!(
                "retained cleanup layout differs for {name}"
            )));
        }
    }
    cleanup_reference(provider, hash, target).map(|(call, _)| Some(call))
}

/// Describe the selected owner's cleanup, including its public prototype.
/// A caller can observe this binding without retaining the declaration.
pub(crate) fn cleanup_reference(
    provider: &Program,
    hash: &str,
    target: (&str, &str),
) -> Result<(PackageCall, String)> {
    let record = provider.tables["structures"]
        .get(hash)
        .ok_or_else(|| validation("missing selected cleanup declaration"))?;
    let declaration = &record["canonical_declaration"];
    let name = string(declaration, "name")?;
    let operation = string(declaration, "cleanup")?;
    if name.rsplit_once('.').map(|(slot, _)| slot) != Some(provider.name.as_str()) {
        return Err(validation("cleanup declaration has a different owner"));
    }
    let (interface, implementation) = cleanup(provider, hash, name, operation, target)?;
    let public = &provider.tables["interfaces"][&interface];
    let call = PackageCall {
        package_slot: provider.name.clone(),
        qualified_interface: format!("{name}.{operation}"),
        required_interface_hash: interface,
        function_signature_hash: string(public, "function_signature_hash")?.into(),
        required_contract_hash: string(public, "public_contract_hash")?.into(),
    };
    call.validate().map_err(validation)?;
    Ok((call, implementation))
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
    let interface = &owner.tables["interfaces"][&binding.pin.interface_hash];
    let resolved = llmlang_spg::signature_bindings::check_binding(
        &package, interface, row, Some(&binding.pin.version_hash), target,
    ).map_err(validation)?;
    let signature = resolved.signature;
    let typed = &signature.typed;
    if !matches!(typed["parameters"].as_array().map(Vec::as_slice), Some([p]) if p["name"]=="self"
        && receiver_type(&p["type"]) == Some((hash,ReceiverMode::Exclusive)))
        || typed["result"] != "Unit"
        || typed.get("type_parameters").is_some()
        || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || row["canonical_body"].get("foreign").is_some()
        || super::super::native::requires_unsafe_call(&owner.manifest.language_version, typed, row)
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
    let mut retained = None;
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
                    let name = string(declaration, "name")?;
                    let (slot, _) = name
                        .rsplit_once('.')
                        .ok_or_else(|| validation("unqualified cleanup owner"))?;
                    if slot == owner.name {
                        cleanup(owner, &record.struct_impl_hash, name, operation, target)?;
                    } else {
                        // Imported fields retain their owner's cleanup. A catalog
                        // read can precede activation of the provider. The live
                        // target walk resolves the exact binding and its callees.
                        unified_imports::selected_package_version(graph.unified_imports(), slot)
                            .map_err(validation)?;
                        crate::stdio_entry::retained_descriptor_operation(
                            owner,
                            retained.get_or_insert_with(|| owner.package()),
                            &record.struct_impl_hash,
                            slot,
                            target,
                        )?;
                    }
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
