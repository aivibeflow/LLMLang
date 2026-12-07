use super::{invalid, missing, validation, Program, Result, Server};
use llmlang_spg::{Graph, Node, Package, Relation};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    snapshot_id: Option<String>,
    workspace_id: Option<String>,
    table: Option<String>,
    key: Option<String>,
    #[serde(default)]
    mode: Mode,
    #[serde(default)]
    include_record_graph: bool,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    #[default]
    Raw,
    Inline,
}

impl Server {
    /// Inspect a selected package or list the server's published snapshots.
    pub(super) fn inspect_spg(&self, input: Value) -> Result<Value> {
        let selection: Selection = serde_json::from_value(input)?;
        if selection.include_record_graph
            && (!matches!(selection.mode, Mode::Raw)
                || selection.table.is_some()
                || selection.key.is_some()
                || (selection.snapshot_id.is_none() && selection.workspace_id.is_none()))
        {
            return Err(invalid("record graph requires a full raw snapshot or workspace"));
        }
        let (program, revision) = match (
            selection.snapshot_id.as_deref(),
            selection.workspace_id.as_deref(),
        ) {
            (Some(id), None) => (
                self.state
                    .snapshots
                    .get(id)
                    .ok_or_else(|| missing("unknown snapshot"))?,
                None,
            ),
            (None, Some(id)) => {
                let workspace = self.workspace(id)?;
                (&workspace.program, Some(workspace.revision))
            }
            (None, None) if selection.table.is_none() && selection.key.is_none() => {
                let mut packages: Vec<_> = self
                    .state
                    .snapshots
                    .iter()
                    .filter_map(|(id, program)| {
                        Some((&program.name, program.selection.version.as_deref()?, id))
                    })
                    .collect();
                packages.sort_unstable();
                let packages: Vec<_> = packages.into_iter()
                    .map(|(name, version, id)| json!({"name": name, "version": version, "snapshot_id": id}))
                    .collect();
                return Ok(json!({"packages": packages}));
            }
            _ => return Err(invalid("select exactly one snapshot_id or workspace_id")),
        };
        let table = selection.table.as_deref();
        let key = selection.key.as_deref();
        if key.is_some() && table.is_none() {
            return Err(invalid("key requires table"));
        }
        if let Some(table) = table {
            let rows = program
                .tables
                .get(table)
                .ok_or_else(|| invalid("unknown SPG table"))?;
            if key.is_some_and(|key| !rows.contains_key(key)) {
                return Err(missing("unknown SPG row in selected package"));
            }
        }

        let inline = match selection.mode {
            Mode::Raw => None,
            Mode::Inline => {
                let mut package = self.combined_package(program)?;
                let graph = resolved_graph(&mut package)?;
                Some((package, graph))
            }
        };
        let mut tables = Map::new();
        for (name, rows) in &program.tables {
            if table.is_some_and(|table| table != name) {
                continue;
            }
            let mut projected = Map::new();
            for (id, row) in rows {
                if key.is_some_and(|key| key != id) {
                    continue;
                }
                let row = match &inline {
                    None => llmlang_spg::record_proto_json(name, id, row).map_err(validation)?,
                    Some((package, graph)) => {
                        let node = graph
                            .get(name, &[id])
                            .or_else(|| {
                                let parts: Vec<_> = id.split(':').collect();
                                graph.get(name, &parts)
                            })
                            .ok_or_else(|| {
                                validation("local SPG row is missing from resolved graph")
                            })?;
                        inline_row(package, program, node, row)?
                    }
                };
                projected.insert(id.clone(), row);
            }
            tables.insert(name.clone(), Value::Object(projected));
        }

        let dependencies = self.dependency_packages(program)?;
        let mut result = json!({
            "name": program.name,
            "version": program.selection.version,
            "manifest": program.manifest,
            "tables": tables,
            "call_graph": call_graph(program, dependencies.values().copied()),
        });
        if selection.include_record_graph {
            let graph = self.combined_package(program).and_then(|mut package| resolved_graph(&mut package));
            match graph {
                Ok(graph) => result["record_graph"] = record_graph(program, &dependencies, &graph)?,
                Err(error) if revision.is_some() => result["record_graph_error"] = json!(error.message),
                Err(error) => return Err(error),
            }
        }
        if let Some(revision) = revision {
            result["revision"] = json!(revision);
        }
        Ok(result)
    }
}

fn record_graph(program: &Program, dependencies: &BTreeMap<String, &Program>, graph: &Graph) -> Result<Value> {
    let mut edges = Vec::new();
    let mut dependency_records: BTreeMap<&str, BTreeMap<&str, Value>> = BTreeMap::new();
    for source in graph.objects() {
        let record = source.object();
        if !program.tables[record.table].contains_key(&record.storage_key) {
            continue;
        }
        for (relation, target) in source.outgoing() {
            let target = target.object();
            if !program.tables[target.table].contains_key(&target.storage_key) {
                let entries = dependency_records.entry(target.table).or_default();
                if let std::collections::btree_map::Entry::Vacant(entry) =
                    entries.entry(&target.storage_key)
                {
                    let (id, dependency, row) = dependencies
                        .iter()
                        .find_map(|(id, dependency)| Some((id, dependency, dependency.tables[target.table].get(&target.storage_key)?)))
                        .ok_or_else(|| validation("record graph target is missing from dependencies"))?;
                    let row = llmlang_spg::record_proto_json(target.table, &target.storage_key, row)
                        .map_err(validation)?;
                    entry.insert(json!({
                        "package": dependency.name,
                        "version": dependency.selection.version,
                        "snapshot_id": id,
                        "row": row,
                    }));
                }
            }
            edges.push(json!({
                "source": {"table": record.table, "key": record.storage_key},
                "relation": format!("{relation:?}"),
                "target": {"table": target.table, "key": target.storage_key},
            }));
        }
    }
    Ok(json!({"edges": edges, "dependency_records": dependency_records}))
}

/// The combined package already includes the exact pinned dependency rows.
pub(super) fn resolved_graph(package: &mut Package) -> Result<Graph> {
    let dependencies = std::mem::take(&mut package.manifest.dependencies);
    let graph = Graph::from_package(package).map_err(validation);
    package.manifest.dependencies = dependencies;
    graph
}

fn logical_row<'a>(package: &'a Package, node: Node<'_>) -> &'a Value {
    let object = node.object();
    &package.tables[object.table][&object.storage_key]
}

fn contract(package: &Package, node: Node<'_>) -> Value {
    let mut row = logical_row(package, node).clone();
    row["rules"] = json!(node
        .incoming()
        .filter(|(relation, _)| *relation == Relation::OwningContract)
        .filter(|(_, rule)| rule.object().table == "contract_rules")
        .map(|(_, rule)| logical_row(package, rule))
        .collect::<Vec<_>>());
    row
}

fn inline_row(package: &Package, program: &Program, node: Node<'_>, row: &Value) -> Result<Value> {
    let mut row = row.clone();
    if node.object().table == "contracts" {
        return Ok(contract(package, node));
    }
    for (relation, target) in node.outgoing() {
        let field = match relation {
            Relation::Signature => {
                row["function_signature"] = json!({
                    "text": logical_row(package, target)["function_signature_content"],
                    "typed": package.function_signature(&row).map_err(validation)?.typed,
                });
                continue;
            }
            Relation::ProvidedContract => "provided_contract",
            Relation::PublicContract => "public_contract",
            Relation::RequiredContract if node.object().table == "verification_obligations" => {
                "caller_required_contract"
            }
            Relation::OwningContract if node.object().table == "structures" => "contract",
            Relation::StructureType
                if matches!(node.object().table, "structures" | "structure_layouts") =>
            {
                row["structure_type"] = logical_row(package, target).clone();
                continue;
            }
            _ => continue,
        };
        row[field] = contract(package, target);
    }
    if node.object().table == "functions" {
        let verifications: Vec<_> = node
            .incoming()
            .filter(|(relation, _)| *relation == Relation::Caller)
            .filter_map(|(_, obligation)| {
                let local = program.tables["verification_obligations"]
                    .get(&obligation.object().storage_key)?;
                let runs: Vec<_> = obligation
                    .incoming()
                    .filter(|(relation, _)| *relation == Relation::Obligation)
                    .map(|(_, run)| logical_row(package, run))
                    .collect();
                Some(json!({"obligation": local, "runs": runs}))
            })
            .collect();
        row["verifications"] = json!(verifications);
    }
    Ok(row)
}

fn call_graph<'a>(program: &'a Program, dependencies: impl Iterator<Item = &'a Program>) -> Value {
    let packages: Vec<_> = std::iter::once(program).chain(dependencies).collect();
    let mut owners = BTreeMap::new();
    for (index, owner) in packages.iter().enumerate() {
        for id in owner.tables["functions"].keys() {
            owners.entry(id.as_str()).or_insert(index);
        }
    }
    let mut by_caller: BTreeMap<&str, BTreeSet<(&str, &str)>> = BTreeMap::new();
    for (index, owner) in packages.iter().enumerate() {
        // Admission validates obligations against source calls. Shared implementation
        // hashes use the same package precedence for their edges and node labels.
        let calls = owner.tables["verification_obligations"]
            .values()
            .filter(|row| row["kind"] == "call_compatibility")
            .filter_map(|row| {
                Some((
                    row["caller_impl_hash"].as_str()?,
                    row["callee_impl_hash"].as_str()?,
                    row["caller_required_contract_hash"].as_str()?,
                ))
            });
        for (caller, callee, contract) in calls {
            if owners.get(caller) == Some(&index) {
                by_caller.entry(caller).or_default().insert((callee, contract));
            }
        }
    }
    let mut ids: BTreeSet<_> = program.tables["functions"]
        .keys()
        .map(String::as_str)
        .collect();
    let mut pending: Vec<_> = ids.iter().copied().collect();
    let mut calls = BTreeSet::new();
    while let Some(caller) = pending.pop() {
        if let Some(outgoing) = by_caller.get(caller) {
            for &(callee, contract) in outgoing {
                calls.insert((caller, callee, contract));
                if ids.insert(callee) {
                    pending.push(callee);
                }
            }
        }
    }
    let edges: Vec<_> = calls
        .into_iter()
        .map(|(caller, callee, contract)| {
            json!({"caller": caller, "callee": callee, "required_contract_hash": contract})
        })
        .collect();

    let mut labels = BTreeMap::new();
    for owner in packages {
        let mut names: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (id, name) in owner.tables["bindings"].values().filter_map(|binding| {
            let id = binding["impl_hash"]
                .as_str()
                .filter(|id| ids.contains(id))?;
            let interface = binding["interface_hash"].as_str()?;
            let name = owner.tables["interfaces"].get(interface)?["name"].as_str()?;
            Some((id, name))
        }) {
            names.entry(id).or_default().insert(name);
        }
        for id in owner.tables["functions"]
            .keys()
            .filter(|id| ids.contains(id.as_str()))
        {
            labels.entry(id.as_str()).or_insert_with(|| {
                json!({
                    "id": id,
                    "name": names.get(id.as_str()).map(|names| names.iter().copied().collect::<Vec<_>>().join(", "))
                        .unwrap_or_else(|| id.chars().take(12).collect()),
                    "package": owner.name,
                })
            });
        }
    }
    let nodes: Vec<_> = labels.into_values().collect();
    json!({"nodes": nodes, "edges": edges})
}
