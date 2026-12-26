use super::{invalid, missing, validation, Program, Result, Server};
use llmlang_spg::{Graph, Node, Package, Relation};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    package_name: Option<String>,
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
    /// Inspect a selected package or list the server's published packages.
    pub(super) fn inspect_spg(&self, input: Value) -> Result<Value> {
        if ["package_name", "snapshot_id", "workspace_id", "table", "key"].iter()
            .any(|key| input.get(key).is_some_and(Value::is_null))
        {
            return Err(invalid("SPG selectors cannot be null"));
        }
        let selection: Selection = serde_json::from_value(input)?;
        let published = selection.package_name.is_some() || selection.snapshot_id.is_some();
        if selection.include_record_graph
            && (!matches!(selection.mode, Mode::Raw)
                || selection.table.is_some()
                || selection.key.is_some()
                || (!published && selection.workspace_id.is_none()))
        {
            return Err(invalid("record graph requires a full raw publication or workspace"));
        }
        let (program, revision) = match (published, selection.workspace_id.as_deref()) {
            (true, None) => {
                let key = self.selection_key(selection.package_name.as_deref(), selection.snapshot_id.as_deref())?;
                let program = self.state.snapshots.get(&key)
                    .ok_or_else(|| missing("unknown publication"))?;
                (program, None)
            }
            (false, Some(id)) => {
                let workspace = self.workspace(id)?;
                (&workspace.program, Some(workspace.revision))
            }
            (false, None) if selection.table.is_none() && selection.key.is_none() => {
                let mut entries: Vec<_> = self.state.snapshots.iter()
                    .filter(|(_, program)| program.unified || program.selection.binding_version.is_some())
                    .collect();
                entries.sort_unstable_by_key(|(id, program)| (&program.name, &program.selection.binding_version, id.as_str()));
                let mut packages = Vec::with_capacity(entries.len());
                for (id, program) in entries {
                    let mut entry = if program.unified {
                        program.publication_inputs()?
                    } else {
                        json!({"snapshot_id": id})
                    };
                    entry["name"] = json!(program.name);
                    entry["version"] = json!(program.selection.binding_version);
                    packages.push(entry);
                }
                return Ok(json!({"packages": packages}));
            }
            _ => return Err(invalid("select exactly one package_name, historical snapshot_id or workspace_id")),
        };
        let table = selection.table.as_deref();
        let key = selection.key.as_deref();
        if key.is_some() && table.is_none() {
            return Err(invalid("key requires table"));
        }
        let projection = table == Some("function_features") && program.unified;
        if let Some(table) = table.filter(|_| !projection) {
            let rows = program
                .tables
                .get(table)
                .ok_or_else(|| invalid("unknown SPG table"))?;
            if key.is_some_and(|key| !rows.contains_key(key)) {
                return Err(missing("unknown SPG row in selected package"));
            }
        }

        // Even a single raw table includes the resolved call graph and
        // publication inputs. Authenticate the root and every provider
        // before exposing them. Incomplete drafts retain raw diagnostics.
        if published && program.unified {
            self.check_live_inputs(program)?;
        }
        let inline = match selection.mode {
            Mode::Raw => None,
            Mode::Inline => {
                let mut package = self.combined_package(program)?;
                let graph = resolved_graph(&program.name, &mut package)?;
                Some((package, graph))
            }
        };
        let mut tables = Map::new();
        if projection && !published && program.tables["functions"].is_empty() {
            if key.is_some() {
                return Err(missing("unknown function feature context"));
            }
            tables.insert("function_features".into(), json!({}));
        } else if projection {
            let index = program.feature_index()?;
            if published {
                index.check_stored(&self.package_path(program)?).map_err(validation)?;
            }
            let rows = index.rows();
            let result = match key {
                Some(k) => {
                    let row = rows.get(k).ok_or_else(|| missing("unknown function feature context"))?;
                    json!({(k):row})
                }
                None => json!(rows),
            };
            tables.insert("function_features".into(), result);
        }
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
                    None => raw_row(program, name, id, row)?,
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
            "version": program.selection.binding_version,
            "manifest": program.manifest,
            "tables": tables,
            "call_graph": call_graph(program, dependencies.values().copied())?,
        });
        if selection.include_record_graph {
            let graph = match self.combined_package(program).and_then(|mut package| resolved_graph(&program.name, &mut package)) {
                Ok(graph) => Some(graph),
                Err(error) if revision.is_some() => {
                    result["record_graph_error"] = json!(error.message);
                    None
                }
                Err(error) => return Err(error),
            };
            result["record_graph"] =
                record_graph(program, &dependencies, &result["call_graph"], graph.as_ref())?;
        }
        if let Some(revision) = revision {
            result["revision"] = json!(revision);
        } else if program.unified {
            let inputs = program.publication_inputs()?;
            result["version_hash"] = inputs["version_hash"].clone();
            result["imports"] = inputs["imports"].clone();
        }
        Ok(result)
    }
}

type DependencyRecords = BTreeMap<&'static str, BTreeMap<String, Value>>;

fn raw_row(program: &Program, table: &str, key: &str, row: &Value) -> Result<Value> {
    if program.unified {
        llmlang_spg::unified_record_proto_json(&program.manifest, table, key, row)
    } else {
        llmlang_spg::package_record_proto_json(&program.manifest, &program.tables, table, key, row)
    }.map_err(validation)
}

fn add_dependency_record(
    records: &mut DependencyRecords,
    dependencies: &BTreeMap<String, &Program>,
    table: &'static str,
    key: &str,
) -> Result<()> {
    let entries = records.entry(table).or_default();
    if !entries.contains_key(key) {
        let (id, dependency, row) = dependencies
            .iter()
            .find_map(|(id, dependency)| Some((id, dependency, dependency.tables.get(table)?.get(key)?)))
            .ok_or_else(|| validation("record graph target is missing from dependencies"))?;
        let row = raw_row(dependency, table, key, row)?;
        let mut record = json!({
            "package": dependency.name,
            "version": dependency.selection.binding_version,
            "row": row,
        });
        if dependency.unified {
            record["version_hash"] = json!(Server::unified_version_hash(dependency)?);
        } else {
            record["snapshot_id"] = json!(id);
        }
        entries.insert(key.into(), record);
    }
    Ok(())
}

fn record_graph(
    program: &Program,
    dependencies: &BTreeMap<String, &Program>,
    calls: &Value,
    graph: Option<&Graph>,
) -> Result<Value> {
    let mut edges = Vec::new();
    let mut dependency_records = DependencyRecords::new();
    let external_functions: BTreeSet<_> = calls["nodes"]
        .as_array()
        .expect("call graph has a node list")
        .iter()
        .filter_map(|node| node["id"].as_str())
        .filter(|key| !program.tables["functions"].contains_key(*key))
        .collect();
    for key in &external_functions {
        add_dependency_record(&mut dependency_records, dependencies, "functions", key)?;
    }
    for source in graph.into_iter().flat_map(Graph::objects) {
        let record = source.object();
        if !program.tables.get(record.table).is_some_and(|rows| rows.contains_key(&record.storage_key))
            && !(record.table == "functions" && external_functions.contains(record.storage_key.as_str()))
        {
            continue;
        }
        for (relation, target) in source.outgoing() {
            let target = target.object();
            if !program.tables.get(target.table).is_some_and(|rows| rows.contains_key(&target.storage_key)) {
                add_dependency_record(&mut dependency_records, dependencies, target.table, &target.storage_key)?;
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
pub(super) fn resolved_graph(owner: &str, package: &mut Package) -> Result<Graph> {
    let dependencies = std::mem::take(&mut package.manifest.dependencies);
    let graph = Graph::from_linked_package(package, Some(owner)).map_err(validation);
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
                // A package caller also has edges to required signatures.
                // Only inline the prototype declared on this row.
                if row["function_signature_hash"] != target.object().storage_key {
                    continue;
                }
                row["function_signature"] = json!({
                    "text": logical_row(package, target)["function_signature_content"],
                    "typed": package.function_signature(&row).map_err(validation)?.typed,
                });
                continue;
            }
            Relation::Import => "import",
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
        if super::unified_source::is_foreign_row(package, &row) {
            row["foreign_source"] = json!(package.foreign_function_source(&node.object().storage_key)
                .map_err(validation)?);
        }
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

fn package_levels(packages: &[&Program]) -> Result<Vec<usize>> {
    // dependency_packages already checks each native_package version and
    // resolves even an unpinned draft slot to the one live provider.
    // Historical catalogs can instead contain several labels per name.
    let by_pin: BTreeMap<_, _> = packages.iter().enumerate().skip(1)
        .map(|(index, program)| {
            let label = if program.unified { None } else { program.selection.binding_version.as_deref() };
            ((program.name.as_str(), label), index)
        })
        .collect();
    let mut dependents = vec![Vec::new(); packages.len()];
    let mut remaining = vec![0; packages.len()];
    for (index, package) in packages.iter().enumerate() {
        let mut link = |name: &str, label: Option<&str>| -> Result<()> {
            let dependency = *by_pin.get(&(name, label))
                .ok_or_else(|| validation(format!("missing package dependency {name}")))?;
            dependents[dependency].push(index);
            remaining[index] += 1;
            Ok(())
        };
        if package.unified {
            use llmlang_spg::unified_imports::{from_rows, ImportType};
            for import in from_rows(&package.tables["imports"], false).map_err(validation)? {
                if import.kind == ImportType::NativePackage {
                    link(&import.library, None)?;
                }
            }
        } else {
            for (name, version) in &package.manifest.dependencies {
                link(name, Some(version))?;
            }
        }
    }
    let mut levels = vec![0; packages.len()];
    let mut ready: Vec<_> = (0..packages.len()).filter(|&index| remaining[index] == 0).collect();
    let mut ranked = 0;
    while let Some(dependency) = ready.pop() {
        ranked += 1;
        for &index in &dependents[dependency] {
            levels[index] = levels[index].max(levels[dependency] + 1);
            remaining[index] -= 1;
            if remaining[index] == 0 {
                ready.push(index);
            }
        }
    }
    if ranked != packages.len() {
        return Err(validation("cyclic package dependencies"));
    }
    Ok(levels)
}

fn call_graph<'a>(program: &'a Program, dependencies: impl Iterator<Item = &'a Program>) -> Result<Value> {
    let packages: Vec<_> = std::iter::once(program).chain(dependencies).collect();
    let levels = package_levels(&packages)?;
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
    for (owner, level) in packages.into_iter().zip(levels) {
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
                    "package_level": level,
                })
            });
        }
    }
    let nodes: Vec<_> = labels.into_values().collect();
    Ok(json!({"nodes": nodes, "edges": edges}))
}

/// A filtered table still carries the call graph of the selected publication.
#[test]
fn raw_table_inspection_rechecks_stored_root_and_provider() -> Result<()> {
    use std::{fs, path::Path};
    let state = crate::tests::private_state_directory();
    let mut server = Server::open(state.path())?;
    let providers = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/profiles/linux-framing");
    for name in ["builtin", "syscalls"] {
        server.call("import_package", json!({"path": providers.join(name)}))?;
    }
    let request = json!({"package_name": "syscalls", "table": "versions"});
    let before = server.call("inspect_spg", request.clone())?;
    assert!(before["call_graph"].is_object());
    for name in ["builtin", "syscalls"] {
        let path = state.path().join("packages").join(name).join("@unified/manifest.pb");
        let original = fs::read(&path)?;
        let mut malformed = original.clone();
        malformed.extend([0x78, 1]); // Unknown protobuf field.
        fs::write(&path, malformed)?;
        let error = server.call("inspect_spg", request.clone()).unwrap_err();
        assert_eq!(error.code, "ValidationFailed");
        assert!(error.message.contains(&format!("live publication {name}")));
        fs::write(&path, original)?;
        assert_eq!(server.call("inspect_spg", request.clone())?, before);
    }
    Ok(())
}
