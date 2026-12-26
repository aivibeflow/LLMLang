//! Exact execution slices of the selected File exports. A successful walk
//! of these slices is necessary but cannot establish a closed process.
use crate::{hash, native, owned_c_string, publication, validation, Program, Result, Server};
use llmlang_spg::canonical_ast::file_open_active::PATH;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Edge = (String, String, String);
type Nodes = BTreeSet<(String, String)>;

// Exact reviewed implementations only. Never assign an effect to an
// unknown call by the spelling of a qualified interface.
const PINS: [(&str, &str, &str); 13] = [
    (
        "stdlib",
        "open",
        "99e3f573bb183f80757195eaa38eb2b2124b478e11eddf346f2988926e51c57e",
    ),
    (
        "stdlib",
        "reader",
        "90fe191633b62f2cb8405586009c94d3ed6c22ecb44b9bbe6058d0651bccdd2e",
    ),
    (
        "stdlib",
        "cleanup",
        "d38325f79efe330b761c7b671a5abc4a77d6808db0c79a98d808f6b10524a276",
    ),
    ("stdlib", "path", PATH),
    (
        "stdlib",
        "scan",
        "fa38e20e0acf48d234b60979c9f7ffab78184c40e05ee18793e266caf2fac1fc",
    ),
    (
        "stdlib",
        "append",
        "c9272f7797e3d75f84560efffdd7dec6bfcd8e4295d5076bd1cf6a5bb0cfb18a",
    ),
    (
        "syscalls",
        "openat",
        "16ed5b5bd490177652aaecbef79ed4815a697e760cc999b8caf381ecff601d06",
    ),
    (
        "syscalls",
        "stat",
        "c34b83bd8c36d3c5d07e0a045714fb7510eff7fcfaa5fa97a0d8e31a37616c8c",
    ),
    (
        "syscalls",
        "fstat",
        "a0515dde50c8f1bc9f4425141dadc35f776634d9ee41ef036a79560bfa07e2f5",
    ),
    (
        "syscalls",
        "read",
        "ee30be7192c42af4629e78a1e56f32b68c6d21f1df37be1d25039d0746b91627",
    ),
    (
        "syscalls",
        "close",
        "7b792bc42d2d36f1c6b0cd4a8e1910ac91f5c740d775c073811dd15d177cbcba",
    ),
    (
        "builtin",
        "raw",
        "7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037",
    ),
    (
        "builtin",
        "trap",
        "211017b738173b852d702f73b7b2626c5e0acbea3a37d408198be12f49d7f8a2",
    ),
];
const EDGES: [(&str, &str, &str); 11] = [
    ("open", "syscalls.openat", "openat"),
    ("open", "syscalls.stat", "stat"),
    ("open", "syscalls.fstat", "fstat"),
    ("path", "builtin.trap", "trap"),
    ("reader", "syscalls.read", "read"),
    ("cleanup", "syscalls.close", "close"),
    ("openat", "builtin.syscall", "raw"),
    ("stat", "builtin.syscall", "raw"),
    ("fstat", "builtin.syscall", "raw"),
    ("read", "builtin.syscall", "raw"),
    ("close", "builtin.syscall", "raw"),
];

fn expected(root: &str) -> (Nodes, BTreeSet<Edge>) {
    let pins: BTreeMap<_, _> = PINS
        .into_iter()
        .map(|(o, r, id)| (r, (o.to_owned(), id.to_owned())))
        .collect();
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
                name.to_owned(),
                pins[callee].1.clone(),
            ));
        }
    }
    (roles.into_iter().map(|r| pins[r].clone()).collect(), edges)
}
fn validate(root: &str, nodes: &Nodes, edges: &BTreeSet<Edge>) -> Result<()> {
    let (required, links) = expected(root);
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
    if scope["status"] != "REFUSED" || owner.name != "stdlib" || !owner.unified {
        return Err(validation("missing typed scoped caller"));
    }
    let package = owner.package();
    let (helpers, trap) = owned_c_string::checked_row(
        &package,
        package.tables["functions"].get(PATH).ok_or_else(fail)?,
    )?;
    if helpers
        .iter()
        .map(|c| c.callee_impl_hash.as_str())
        .collect::<Vec<_>>()
        != [PINS[4].2, PINS[5].2]
        || trap.qualified_interface != "builtin.trap"
    {
        return Err(validation("wrong path helpers"));
    }
    let mut slices = BTreeMap::new();
    for (_, root, id) in &PINS[..3] {
        let binding = &scope["source"]["bindings"][*root];
        if binding["implementation"] != *id {
            return Err(validation("wrong selected scope implementation"));
        }
        let members = publication::verification_members(
            server,
            owner,
            native::LINUX_X86_64,
            &BTreeSet::from([*id]),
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
        validate(root, functions, &links)?;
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
            let row = provider.tables["functions"].get(target).ok_or_else(fail)?;
            llmlang_spg::semantic_identity::SemanticFunction::from_row(target, row)
                .map_err(validation)?;
            if row["function_signature_hash"] != call.function_signature_hash
                || row["provided_contract_hash"] != call.required_contract_hash
            {
                return Err(validation("wrong File interval signature or contract"));
            }
            if call.package_slot == "syscalls"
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
        slices.insert(*root,json!({"root":id,"graph":graph["digest"],"incomplete_feature_rows":incomplete,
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
    for root in ["open", "reader", "cleanup"] {
        let (nodes, links) = expected(root);
        validate(root, &nodes, &links).unwrap();
        for name in [
            "dup3", "fcntl", "clone", "callback", "opaque", "close", "escape",
        ] {
            let mut bad = links.clone();
            bad.insert((root.into(), name.into(), PINS[10].2.into()));
            assert!(validate(root, &nodes, &bad).is_err());
        }
        let mut stale = nodes.clone();
        stale.pop_first();
        assert!(validate(root, &stale, &links).is_err());
        let mut missing = links.clone();
        missing.pop_first();
        assert!(validate(root, &nodes, &missing).is_err());
    }
}
