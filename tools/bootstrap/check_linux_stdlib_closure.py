"""Build and recover the returning-ByteVec stdlib profile via ordinary MCP."""
import argparse
from pathlib import Path
import subprocess

import active_size_closure as active
import check_linux_arithmetic as arithmetic
import check_linux_checked_integer as checked
import check_linux_iterators as iterators
import check_linux_result as portable
from unified_cycle_e2e import verify
from unified_first_block_e2e import archived, stock_body, package_tables

io = active.io
size = active.size
frames = active.frames
ROLES = ("and_then", "position_iter", "join")
MUTATIONS = {
    "position_iter": [("Some(index)", "None"), ("index + 1", "index + 2"),
                      ("predicate(item)", "predicate(&item)")],
    "join": [("output, separator", "output, 0u8"), ("&mut output, value", "&output, value"),
             ("capacity + count", "capacity"), ("into_values(output)", "into_values(&output)")],
    "and_then": [("other(item)", "None"), ("other(item)", "other(&item)")],
}


def operations(role):
    signature, source, predicate = iterators.provider(role)
    author = io.linux_function if role == "join" else io.public_function
    return [dict(io.PLAIN, rules=[dict(kind="ensures", predicate=predicate)]),
            *author("stdlib", role, signature, source)]


def refuse_read_exact(client, ws, *, expected_site=None, inspect_progress=None):
    signature, body, contract = stock_body("f6b04326d0dd27a4d97620f5e6db2e840b4063a1eea3e97f685f10afb3a10496")
    # Rebind the historical File and TransferError layouts to this edition.
    def current(text):
        return (text.replace("b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae",
                             "123cf93420a8b078daad5c5c1ef8ee9e8b12ccc231260263a8dc777552d70909")
                    .replace("8d4877a2a761915f823c768bbc0aec04b211a6fb56f1257baec5ca1f6b39eb8f",
                             "352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd")
                    .replace("Usize", "USize"))
    fn, _, _ = io.linux_function("stdlib", "read_exact", current(signature), current(body))
    fn["provided_contract"] = contract
    error = io.apply(client, ws, "read-exact", [fn], succeeds=False)
    from check_linux_loans import check_digest, stale_imports
    evidence = error.pop("verification")
    assert error == {"code": "ValidationFailed", "message": "read_exact requires caller provenance, exclusive storage, descriptor applicability and observation isolation"}, error
    frame, site = evidence["returning_frame"], evidence["site"]
    assert frame.get("status") == "CHECKED_CONDITIONAL" and frame["admitted"] is False, frame
    kernel = frame["kernel"]
    assert kernel["status"] == "ASSUMED" and kernel["errno_suffix"] == "unspecified"
    assert kernel["every_normal_return"] == dict(writes_only="[base+p,base+n)", retained=False, deferred=False)
    assert kernel["errno"] == [-4095, -1] and kernel["success_count_max"] == "min(n-p,0x7ffff000)"
    assert frame["termination"] == frame["stream_position_and_content_isolation"] == "unproved"
    assert frame["progress_query"] == evidence["conditional_progress"]["query_hash"]
    assert frame["fingerprint"] and frame["solver"]
    check_digest("adr059/synchronous-read/v1", kernel)
    check_digest("adr060/conditional-read-frame/v1", frame)
    check_digest("linux-read-exact-loan/v2", site)
    assert site["requirement"] == evidence["conditional_progress"]["reader_call"]
    for path in ("progress", "eof", "retry", "error"):
        for case in ("frame", "unbounded_write", "deferred_write", "interfering_write"):
            assert frame["checks"][path + "/" + case]["result"] == ("unsat" if case == "frame" else "sat")
        for case in ("preserve", "missing_frame", "overreported_count"):
            assert frame["prefix_induction"][path + "/" + case]["result"] == ("unsat" if case == "preserve" else "sat")
    for path in ("retry", "error"):
        assert frame["checks"][path + "/dirty_suffix"]["result"] == "sat"
    assert site["reader"]["impl_hash"] == "90fe191633b62f2cb8405586009c94d3ed6c22ecb44b9bbe6058d0651bccdd2e"
    assert site["receiver"] == dict(parameter=0, role="exclusive_file")
    assert site["destination"] == dict(parameter=1, role="exclusive_suffix", range="[base+p,base+n)")
    assert site["errno_suffix"] == "unspecified"
    bounds = site["conditional_bounds"]
    assert bounds["status"] == "CONDITIONAL_ARITHMETIC_ONLY"
    assert bounds["variables"] == ["base", "progress", "length"]
    limit = (1 << 63) - 1
    def vector(row):
        assert set(row) == {"coefficients", "upper"}
        return [*row["coefficients"], row["upper"]]
    premises = list(map(vector, bounds["premises"]))
    assert premises == [[-1,0,0,0],[0,-1,0,0],[0,1,-1,-1],[0,0,1,limit],[1,0,1,limit]]
    assert [vector(row) for _,row in bounds["consequences"]] == [
        [-1,-1,0,0],[1,1,0,limit-1],[0,1,-1,-1],[0,-1,1,limit],[0,0,1,limit]]
    for terms, goal in bounds["consequences"]:
        assert all(0 <= i < len(premises) for i in terms)
        assert [sum(premises[i][j] for i in terms) for j in range(4)] == vector(goal)
    assert bounds["required_entry"] and bounds["required_provider"]
    if expected_site is not None:
        assert site["query_hash"] == expected_site
    from check_memory_read_exact import local_suffix
    reborrow = dict(fn, canonical_body=local_suffix(fn["canonical_body"]))
    second = io.apply(client, ws, "read-exact-reborrow", [reborrow], succeeds=False)
    assert second == dict(error, verification=evidence), second
    stale_imports(client, ws, "read-exact", [fn])
    if inspect_progress is not None:
        inspect_progress(fn, evidence)
    print("read_exact", error, flush=True)
    return error["message"]


def trap_assumption(report, inputs):
    """Check the selected Linux abort primitive against this checkout's runtime."""
    pin = "211017b738173b852d702f73b7b2626c5e0acbea3a37d408198be12f49d7f8a2"
    contract = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
    trap, = (row for row in report["primitive_boundaries"] if row["primitive"] == "builtin__trap")
    target = {"arch": "x86_64", "os": "linux"}
    model = dict(primitive="builtin__trap", provided_contract_hash=contract, requires=[],
                 effects=["terminate_process"], outcomes=[dict(kind="aborts_process")])
    assert trap["implementation_hash"] == pin and trap["contract_hash"] == contract
    assert trap["primitive_contract"] == model and trap["status"] == "ASSUMED"
    runtime = active.catalog.runtime_digest()
    assert trap["target"] == target and trap["primitive_runtime_digest"] == runtime
    expected = active.catalog.identity(["llmlang-primitive-contracts/v1", target, pin, runtime,
                                        inputs["language_version"], inputs["language_component_registry_digest"], model])
    assert trap["primitive_contract_hash"] == expected
    return expected


def author(client, base, work):
    providers, _, _ = frames.linux_providers(client, base)
    arithmetic.author(client, "stdlib")
    portable.author(client)
    portable.portable_operations(client, combined=True)
    before = checked.author(client, True)
    assert before["version_hash"] == "f96461741c526807ab4eed20ccc1bde2ffbaa566769be0078d93f5aa0713db39"
    refusals = {}
    ws = client.call("open_workspace", dict(package_name="stdlib"))
    refusals["read_exact"] = refuse_read_exact(client, ws)
    for role in ROLES:
        rule, fn, api, bind = operations(role)
        for i, (old, new) in enumerate(MUTATIONS[role]):
            assert old in fn["canonical_body"]
            wrong = dict(fn, canonical_body=fn["canonical_body"].replace(old, new))
            label = role + str(i)
            error = io.apply(client, ws, label, [rule, wrong, api, bind], succeeds=False)
            assert error["code"] == "ValidationFailed", error
            refusals[label] = error["message"]
        if role == "and_then":
            error = io.apply(client, ws, "empty", [io.PLAIN, fn, api, bind], succeeds=False)
            assert error["message"] == "missing exact sequence provider postcondition", error
            refusals["empty"] = error["message"]
    assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    intermediate = iterators.author(client, True)
    ws = client.call("open_workspace", dict(package_name="stdlib"))
    pins = {}
    for role in ROLES[1:]:
        ws = io.apply(client, ws, role, operations(role))
        pins[role] = ws["identities"][role]
        print(role, pins[role], flush=True)
    initial = verify(client, ws)
    warm = verify(client, ws)
    report = warm["report"]["report"]
    assert report["status"] == "PARTIALLY_VERIFIED"
    assert warm["cache_stats"]["verdicts"]["hits"] > 0
    assert warm["cache_stats"]["verdicts"]["misses"] == 0
    pub = io.publish(client, ws)
    tables = package_tables(client, "stdlib")
    proofs = {}
    for role in ROLES:
        api, = [a for a in tables["interfaces"].values() if a["name"] == "stdlib." + role]
        binding, = [b for b in tables["bindings"].values() if b["interfaceHash"] == api["interfaceHash"]]
        pin = binding["implHash"]
        assert pins.setdefault(role, pin) == pin
        original, = [a for a in archived("interfaces") if a["name"] == api["name"]]
        assert (original["publicContractHash"] == api["publicContractHash"]) == (role != "and_then")
        checks = [c for c in report["sequence_checks"] if c["implementation_hash"] == pin]
        assert sorted((c["kind"], c["status"]) for c in checks) == [
            ("body_conformance", "VERIFIED"), ("public_refinement", "VERIFIED")]
        assert all(c["contract_hash"] == api["publicContractHash"] for c in checks)
        assert all(bool(c.get("primitive_assumptions")) == (role == "join") for c in checks)
        def identities(rows):
            fields = ("contract_hash", "rule_hash", "interface_hash", "history_query_digest",
                      "primitive_assumptions", "join_providers")
            return {c["kind"]: {k: c[k] for k in fields if k in c}
                    for c in rows if c["implementation_hash"] == pin}
        proofs[role] = identities(checks)
        assert proofs[role] == identities(initial["report"]["report"]["sequence_checks"])
        assert all(c["solver_check"] is False for c in checks)
        if role != "join":
            assert proofs[role]["body_conformance"]["history_query_digest"]
        else:
            append = tables["functions"][pin]["semanticBody"]["body"]["copy"]["reference"]["impl_hash"]
            for check in checks:
                provider, = check["join_providers"]
                assert provider["implementation_hash"] == append
                assert any(c["implementation_hash"] == append and c["kind"] == "body_conformance"
                           and c["rule_hash"] == provider["rule_hash"] and c["status"] == "VERIFIED"
                           for c in report["sequence_checks"])
            trap = trap_assumption(report, io.build(client, providers[0], False)["build_inputs"])
            assert all(c["primitive_assumptions"] == [trap] for c in checks)
    active.recipe.export_catalog(work, [*providers[:2], pub])
    print("Committed", pub["version_hash"], flush=True)
    return dict(pins=pins, proofs=proofs, refusals=refusals, previous=intermediate["version_hash"],
                initial=initial["cache_stats"], warm=warm["cache_stats"])


def witness(folder, built):
    imports = "".join(f"use restored::{built['exports']['stdlib.'+name]} as {name};\n" for name in ROLES)
    source = imports + r"""
fn main() {
    let mut calls = 0;
    let mut take = |x:Box<i32>| { calls+=1; Some(*x+1) };
    assert_eq!(and_then::<Box<i32>,i32>(None,&mut take),None);
    assert_eq!(and_then::<Box<i32>,i32>(Some(Box::new(2)),&mut take),Some(3));
    assert_eq!(calls,1);
    for n in 0..=12 {
        for stop in 0..=n {
            let mut it=(0..n).map(Box::new);
            let mut seen=Vec::new();
            let result: Option<u64>=position_iter::<Box<i32>>(&mut it,|x|{seen.push(*x);*x==stop});
            assert_eq!(result,(stop<n).then_some(stop as u64));
            assert_eq!(seen,(0..n.min(stop+1)).collect::<Vec<_>>());
            assert_eq!(it.next().map(|x|*x),(stop+1<n).then_some(stop+1));
        }
    }
    let mut gap = [Some(1),None,Some(3)].into_iter();
    let mut it=std::iter::from_fn(||gap.next().flatten());
    assert_eq!(position_iter::<i32>(&mut it,|x|x==3),None);
    assert_eq!(it.next(),Some(3));
    for parts in [vec![],vec![vec![]],vec![vec![],vec![],vec![]],
                  vec![vec![],vec![0,255],vec![1],vec![]],vec![vec![1;10000],vec![42]]] {
        for sep in 0..=255u8 {
            let mut result=join(&parts,sep).unwrap();
            assert_eq!(result,parts.join(&sep));
            result.push(1);
            assert_eq!(result.len(),parts.join(&sep).len()+1);
        }
    }
}
"""
    subprocess.run([io.compile_witness(folder, built, "O0", "residual", source)], timeout=30, check=True)


def recover(server, root, store, evidence, expected=None):
    folder = root / store
    folder.mkdir()
    graph = {}
    catalog = root / "catalog"
    publications = size.read(catalog / "replay.json")["publications"]
    for name in ("builtin", "syscalls", "stdlib"):
        path = catalog / "packages" / name / "@unified"
        item = publications[name]
        assert item["archive_files"] == io.archive_files(path)
        graph[name] = dict(item, package_name=name, package_path=path)
    item = graph["stdlib"]
    with frames.graph_session(server, folder / "state", store) as client:
        active.linux.roster.restore(client, graph)
        active.catalog.refuse(client, item, expected_version_hash=evidence["previous"])
        active.catalog.refuse(client, item, expected_imports={})
        built = io.build(client, item, False, expected)
        assert built["verification_status"] == "unchecked"
        row = active.catalog.check_rows(client, item, built)
        for edge in row["build_inputs"]["resolved_dependencies"]:
            dependency = graph[edge["library"]]
            assert (edge["version_hash"], edge["imports"]) == (dependency["version_hash"], dependency["imports"])
        assert len(row["implementations"]) == 44 and len(row["selected"]) == 42
        assert set(evidence["pins"].values()) <= set(row["selected"])
        assert "90fe191633b62f2cb8405586009c94d3ed6c22ecb44b9bbe6058d0651bccdd2e" in row["selected"]
        assert set(active.catalog.GENERIC_PINS.values()) <= set(row["implementations"])
        historical = {api["name"] for api in archived("interfaces") if any(
            b["interfaceHash"] == api["interfaceHash"] and b["os"] in ("", "linux") for b in archived("bindings"))}
        current = {api["name"] for api in package_tables(client, "stdlib")["interfaces"].values()
                   if api["name"].startswith("stdlib.")}
        assert historical - current == {"stdlib.io.read_exact"}
        assert current - historical == {"stdlib.result_ok"}
        witness(folder, built)
        print(store, len(historical), len(current), row["version_hash"], flush=True)
        return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("catalog", type=Path)
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    server = args.server.resolve()
    root = args.work.resolve()
    root.mkdir()
    with frames.graph_session(server, root / "author", "file") as client:
        evidence = author(client, args.catalog.resolve(), root)
    size.save(root / "author.json", evidence)
    row = recover(server, root, "file", evidence)
    assert row == recover(server, root, "sqlite", evidence, row["build_inputs"])
    evidence.update(version=row["version_hash"], imports=row["imports"],
                    selected=row["selected"], implementations=row["implementations"],
                    build_inputs=active.catalog.fingerprint(row["build_inputs"]),
                    semantic_files=row["semantic_files_sha256"], verification_status=row["verification_status"])
    size.save(root / "summary.json", evidence)


if __name__ == "__main__":
    main()
