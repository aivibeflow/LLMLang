//! Exact execution slices of the selected File exports. A successful walk
//! of these slices is necessary but cannot establish a closed process.
use crate::{hash, native, owned_c_string, publication, validation, Program, Result, Server};
use llmlang_spg::canonical_ast::file_open_active;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Edge = (String, String, String);
type Nodes = BTreeSet<(String, String)>;

// Only primitive boundaries retain their external approval identities.
type Selection = BTreeMap<&'static str, (String, String)>;
const EDGES: [(&str, &str, &str); 11] = [
    ("open", "openat", "openat"),
    ("open", "stat", "stat"),
    ("open", "fstat", "fstat"),
    ("path", "trap", "trap"),
    ("reader", "read", "read"),
    ("cleanup", "close", "close"),
    ("openat", "syscall", "raw"),
    ("stat", "syscall", "raw"),
    ("fstat", "syscall", "raw"),
    ("read", "syscall", "raw"),
    ("close", "syscall", "raw"),
];

fn boundaries() -> Result<Selection> {
    use crate::syscall_contracts as review;
    let mut pins = Selection::new();
    for role in ["openat", "stat", "fstat", "read", "close"] {
        pins.insert(role, (review::descriptor_owner()?.into(), review::descriptor_implementation(role)?.into()));
    }
    let primitive = review::primitive_owner()?;
    pins.insert("raw", (primitive.into(), review::primitive_implementation()?.into()));
    pins.insert("trap", (primitive.into(), review::trap_implementation()?.into()));
    Ok(pins)
}

fn expected(root: &str, pins: &Selection) -> (Nodes, BTreeSet<Edge>) {
    // Cleanup is a retained lifecycle edge, even at a borrowed File type.
    let mut roles = BTreeSet::from([root, "cleanup"]);
    if root == "open" {
        roles.extend(["path", "scan", "append"]);
    }
    let mut edges = BTreeSet::new();
    for (caller, name, callee) in EDGES {
        if roles.contains(caller) {
            roles.insert(callee);
            edges.insert((
                pins[caller].1.clone(),
                format!("{}.{name}", pins[callee].0),
                pins[callee].1.clone(),
            ));
        }
    }
    (roles.into_iter().map(|r| pins[r].clone()).collect(), edges)
}
fn validate(root: &str, pins: &Selection, nodes: &Nodes, edges: &BTreeSet<Edge>) -> Result<()> {
    let (required, links) = expected(root, pins);
    if *nodes != required || *edges != links {
        return Err(validation(
            "unreviewed or missing File interval call, binding or owner",
        ));
    }
    Ok(())
}

pub(super) fn check(server: &Server, owner: &Program, report: &Value) -> Result<Value> {
    let fail = || validation("unresolved selected File interval");
    let scope = &report["lexical_check"];
    if scope["status"] != "REFUSED" || !owner.unified {
        return Err(validation("missing typed scoped caller"));
    }
    let package = owner.package();
    let mut pins = boundaries()?;
    for role in ["open", "reader", "cleanup"] {
        let id = scope["source"]["bindings"][role]["implementation"].as_str().ok_or_else(fail)?;
        let row = package.tables["functions"].get(id).ok_or_else(fail)?;
        llmlang_spg::semantic_identity::SemanticFunction::from_row(id, row).map_err(validation)?;
        pins.insert(role, (owner.name.clone(), id.into()));
    }
    let opener = &package.tables["functions"][&pins["open"].1];
    let inputs = file_open_active::Inputs::from_body(&opener["canonical_body"]).map_err(validation)?;
    inputs.check(&package, opener["named_text"]["text"].as_str().ok_or_else(fail)?).map_err(validation)?;
    let (helpers, trap) = owned_c_string::checked_row(
        &package, package.tables["functions"].get(&inputs.path.impl_hash).ok_or_else(fail)?,
    )?;
    let [scan, append] = helpers.as_slice() else { return Err(fail()) };
    if trap.qualified_interface != format!("{}.trap", pins["trap"].0) { return Err(fail()); }
    pins.insert("path", (owner.name.clone(), inputs.path.impl_hash));
    pins.insert("scan", (owner.name.clone(), scan.callee_impl_hash.clone()));
    pins.insert("append", (owner.name.clone(), append.callee_impl_hash.clone()));
    let mut slices = BTreeMap::new();
    for root in ["open", "reader", "cleanup"] {
        let id = pins[root].1.as_str();
        let members = publication::verification_members(
            server,
            owner,
            native::LINUX_X86_64,
            &BTreeSet::from([id]),
        )?;
        let functions = members.closed_functions()?;
        let links: BTreeSet<_> = members
            .links
            .iter()
            .map(|((caller, call), target)| {
                (
                    caller.clone(),
                    call.qualified_interface.clone(),
                    target.clone(),
                )
            })
            .collect();
        validate(root, &pins, functions, &links)?;
        if links.len() != members.links.len()
            || members.links.len() != members.requirements.len()
            || members
                .dependent_bindings
                .keys()
                .any(|key| !members.links.contains_key(key))
        {
            return Err(validation(
                "unexpected number of selected File interval edges",
            ));
        }
        for ((caller, call), target) in &members.links {
            // Builtin edges are ordinary package links. The production walk
            // records additional dependent-binding evidence at File edges.
            if !members.selects_binding(&call.package_slot, &call.required_interface_hash, target) {
                return Err(validation("wrong selected File interval interface"));
            }
            let (_, provider) = server
                .active_unified(&call.package_slot)?
                .ok_or_else(fail)?;
            let version = Server::unified_version_hash(provider)?;
            if (provider.name == crate::syscall_contracts::primitive_owner()?
                    && version != crate::syscall_contracts::primitive_version()?)
                || (provider.name == crate::syscall_contracts::descriptor_owner()?
                    && version != crate::syscall_contracts::descriptor_version()?)
            {
                return Err(validation("unreviewed File interval publication"));
            }
            let row = provider.tables["functions"].get(target).ok_or_else(fail)?;
            llmlang_spg::semantic_identity::SemanticFunction::from_row(target, row)
                .map_err(validation)?;
            if row["function_signature_hash"] != call.function_signature_hash
                || row["provided_contract_hash"] != call.required_contract_hash
            {
                return Err(validation("wrong File interval signature or contract"));
            }
            if call.package_slot == crate::syscall_contracts::descriptor_owner()?
                || members
                    .dependent_bindings
                    .contains_key(&(caller.clone(), call.clone()))
            {
                let b = members
                    .dependent_bindings
                    .get(&(caller.clone(), call.clone()))
                    .ok_or_else(fail)?;
                let inputs = provider.publication_inputs()?;
                if b.interface.interface_hash != call.required_interface_hash
                    || b.interface.required_contract_hash != call.required_contract_hash
                    || inputs["version_hash"] != b.interface.version_hash
                    || b.provider_inputs_hash
                        != Some(crate::obligations::dependent_provider_inputs(
                            &b.interface.version_hash,
                            &inputs["imports"],
                        )?)
                    || (b.target_arch.as_str(), b.target_os.as_str()) != native::LINUX_X86_64
                {
                    return Err(validation("stale File interval binding"));
                }
            }
        }
        let graph = members.capability_graph(server, owner, native::LINUX_X86_64, false)?;
        let incomplete = graph["inventory"]["owners"]
            .as_object()
            .ok_or_else(fail)?
            .values()
            .filter_map(|v| v["functions"].as_object())
            .flat_map(|m| m.values())
            .filter(|v| v["status"] == "incomplete")
            .count();
        slices.insert(root,json!({"root":id,"graph":graph["digest"],"incomplete_feature_rows":incomplete,
        "members":functions,"links":links,"providers":members.receipt(),"bindings":members.selected_bindings()}));
    }
    let premise = json!({"status":"ASSUMED","requires":"closed verified process",
   "excludes":"unverified external agents sharing or mutating the FD table or changing relevant mode flags",
   "interval":"acquisition through disposal including metadata, errors and retry gaps",
   "scope":"synchronous Linux x86-64 File read"});
    let mut result = json!({"status":"PROVIDER_SLICES_ONLY","admitted":false,"scope":scope["query_hash"],
    "entry_point":owner.selection.entry_point,"process_closure_established":false,"environment_applied":false,
    "environment":premise,"environment_hash":hash(&("adr052/closed-process-fd/v1",&premise))?,
    "slices":slices,"path_helpers":helpers,
    "phases":["path before acquisition","openat error has no owner","acquired then fstat or dispose",
              "exclusive read","resume after release including EINTR","dispose once on owned exit"]});
    result["query_hash"] = json!(hash(&("adr060/read-slices/v1", &result))?);
    Ok(result)
}

#[test]
fn closed_read_rejects_unreviewed_scope() {
    let mut pins = boundaries().unwrap();
    for role in ["open", "reader", "cleanup", "path", "scan", "append"] {
        pins.insert(role, ("provider".into(), role.into()));
    }
    for root in ["open", "reader", "cleanup"] {
        let (nodes, links) = expected(root, &pins);
        validate(root, &pins, &nodes, &links).unwrap();
        for name in [
            "dup3", "fcntl", "clone", "callback", "opaque", "close", "escape",
        ] {
            let mut bad = links.clone();
            bad.insert((root.into(), name.into(), pins["close"].1.clone()));
            assert!(validate(root, &pins, &nodes, &bad).is_err());
        }
        let mut stale = nodes.clone();
        stale.pop_first();
        assert!(validate(root, &pins, &stale, &links).is_err());
        let mut missing = links.clone();
        missing.pop_first();
        assert!(validate(root, &pins, &nodes, &missing).is_err());
    }
}
