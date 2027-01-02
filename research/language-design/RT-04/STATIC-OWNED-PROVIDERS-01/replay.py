"""Run the ordinary static receiver/provider comparison and native witness."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODIES = json.loads((HERE / "bodies.json").read_text())
HELPERS = ("associated_operations_target.py", "mcp_e2e.py", "mcp_test_daemon.py")


def digest(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def body(key, **parameters):
    text = BODIES[key]["canonicalBody"]
    for name, value in parameters.items():
        text = text.replace("{" + name + "}", str(value))
    return text.replace("{{", "{").replace("}}", "}")


def define_structure(name, state, fields, copy_policy, contract=None):
    qualified = f"{name}.{state}"
    key = state.lower()
    record = {"op": "put_structure", "id": key, "name": qualified, "parents": [],
              "fields": fields, "copy_policy": copy_policy}
    if contract:
        record["contract_hash"] = local(contract)
    return [record, {"op": "bind_structure", "name": qualified, "structure": local(key),
                     "expected_structure": None}]


def field(path):
    return {"op": "field", "role": "self", "state": "current", "path": path}


def integer(value):
    return {"op": "int", "value": value}


def binary(operator, left, right):
    return {"op": "binary", "operator": operator, "left": left, "right": right}


def invariant(prefix, settled):
    lower, upper = (prefix + [name] for name in ("lower", "upper"))
    rule = binary("and", binary("le", integer(0), field(lower)),
                  binary("and", binary("le", field(upper), integer(2)),
                         binary("eq" if settled else "le", field(lower), field(upper))))
    return {"op": "put_state_contract", "id": "settled_rules" if settled else "open_rules",
            "kind": "structure", "state_signature": {"roles": [{"name": "self", "shape": {
                "fields": [{"path": path, "type": "I64"} for path in (lower, upper)]
            }}]}, "rules": [
                {"kind": "invariant", "check_boundary": boundary, "predicate": rule}
                for boundary in (["operation_exit"] if settled else ["write", "operation_exit"])
            ]}


def verify_and_commit(client, change):
    verification = client.call("verify_workspace", scope(change))
    report = verification["report"]["report"]
    assert verification["report"]["ok"] and report["status"] == "VERIFIED", verification
    return client.call("commit_workspace", scope(change)), report


def edit(client, workspace, label, operations):
    return client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], label, operations))


def rebind(identity, implementation, previous):
    return {"op": "bind", "interface": identity, "implementation": local(implementation),
            "expected_implementation": previous}


def compare_report(report, implementation, prefix, revision):
    rows = [row for row in report["state_mutation_checks"] if row["implementation_hash"] == implementation]
    writes = [prefix + [path] for path in PROTOCOL["expected"][revision]["write_labels"]]
    exit_row, = [row for row in rows if row["check_boundary"] == "operation_exit"]
    assert exit_row["writes"] == writes and exit_row["reads"] == [], exit_row
    write_paths = [row["write"] for row in sorted(
        (row for row in rows if row["check_boundary"] == "write"), key=lambda row: row["step"])]
    assert write_paths == writes, rows
    return rows


def phase_value(values, path):
    joined = ".".join(path)
    if joined in values:
        return values[joined]
    if len(path) == 2 and path[-1] in values:
        return values[path[-1]]
    for segment in path:
        values = values[segment]
    return values


def package_files(snapshot):
    root = Path(snapshot["package_path"])
    return {str(path.relative_to(root)): digest(path) for path in root.rglob("*") if path.is_file()}


def rejected_order(client, published, ids, active_impl, signature, prefix, selector):
    before_files = package_files(published)
    sibling = Path(published["package_path"]).parent / "order"
    assert not sibling.exists(), sibling
    workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
    rejected = edit(client, workspace, "lower_first", [
        version("order", "2"),
        function("lower_first", signature, body("invalid_order", prefix=selector), ids["plain"]),
        rebind(ids["advance_api"], "lower_first", active_impl),
    ])
    refusal = client.call("commit_workspace", scope(rejected), succeeds=False)
    assert refusal["code"] == "VerificationFailed", refusal
    verification = refusal["verification"]
    assert verification["report"]["report"]["status"] == "REJECTED", verification
    evidence, = [item["evidence"] for item in verification["failures"]
                 if item.get("evidence", {}).get("check_boundary") == "write"
                 and item.get("evidence", {}).get("write") == prefix + ["lower"]]
    assert evidence["implementation_hash"] == rejected["identities"]["lower_first"], evidence
    before, after = evidence["before"], evidence["after"]
    lo, hi = (phase_value(before, prefix + [key]) for key in ("lower", "upper"))
    assert 0 <= lo <= hi < 2, evidence
    assert phase_value(after, prefix + ["lower"]) == 2, evidence
    assert phase_value(after, prefix + ["upper"]) == hi, evidence
    repeated = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
    assert repeated["revision"] == 0, repeated
    assert package_files(published) == before_files and not sibling.exists(), sibling
    return {"code": refusal["code"], "evidence": evidence, "published_files_unchanged": True,
            "still_openable": published["snapshot_id"], "provider": active_impl}


def observe_owned_boundary(client, published, name, layout, ids):
    workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
    changed = edit(client, workspace, "direct_settle", [
        version("direct", "2"),
        function("settle", f"(owner: Structure<{name}.Open>) -> Structure<{name}.Settled>",
                 body(f"settle_{layout}", package=name), ids["plain"]),
        *publish_as("settle", contract=ids["plain"]),
    ])
    proof = client.call("verify_workspace", scope(changed))["report"]
    report = proof["report"]
    provider = changed["identities"]["settle"]
    if proof["ok"]:
        committed = client.call("commit_workspace", scope(changed))
        return {"status": report["status"], "snapshot": committed["snapshot_id"],
                "trust_boundary": "new exact route requires a semantic analysis",
                "implementation": provider}
    refusal = client.call("commit_workspace", scope(changed), succeeds=False)
    assert refusal["code"] == "VerificationFailed", refusal
    return {
        "status": report["status"], "code": refusal["code"], "implementation": provider,
        "proof": [item for item in report.get("unsupported", report.get("checks", []))
                  if item.get("implementation_hash") == provider],
        "failures": refusal["verification"]["failures"],
    }


def author(client, layout):
    name = f"static_owned_{layout}"
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    prefix = [] if layout == "flat" else ["cell"]
    selector = ".".join(prefix) + "." if prefix else ""
    signature = f"(self: {borrow(f'Structure<{name}.Open>', 'exclusive')}) -> Unit"
    scalar_fields = [{"name": key, "type": "I64"} for key in ("lower", "upper")]
    cell = define_structure(name, "Cell", scalar_fields, "copyable") if prefix else []
    fields = [{"name": "cell", "type": {"struct_impl_hash": local("cell")}}] if prefix else scalar_fields
    declarations = [
        version("1"), PLAIN, invariant(prefix, False), invariant(prefix, True), *cell,
        *define_structure(name, "Open", fields, "forbidden", "open_rules"),
        *define_structure(name, "Settled", fields, "forbidden", "settled_rules"),
        function("make_open", f"() -> Structure<{name}.Open>",
                 body(f"construct_{layout}", package=name, state="Open", value=0)),
        *publish_as("make_open"),
        function("make_settled", f"() -> Structure<{name}.Settled>",
                 body(f"construct_{layout}", package=name, state="Settled", value=2)),
        *publish_as("make_settled"),
    ]
    embedded_refusals = []
    if prefix:
        for mutation in ("pilot_v1", "v1", "v2"):
            control = client.call("create_package", {"name": name, "language_version": EDITION})
            changed = edit(client, control, mutation, [
                *declarations,
                function("advance", signature, body(mutation, prefix=selector)),
                *publish_as("advance", f"{name}.Open.advance"),
            ])
            refused = client.call("commit_workspace", scope(changed), succeeds=False)
            assert refused["code"] == "VerificationFailed", refused
            proof = refused["verification"]
            assert proof["report"]["report"]["status"] == "UNSUPPORTED", proof
            rows = [item["evidence"] for item in proof["failures"]]
            assert {row["implementation_hash"] for row in rows} == {
                changed["identities"][label] for label in ("make_open", "make_settled", "advance")
            }, rows
            assert all(row.get("reason", "").startswith("the verifier has no model") for row in rows), rows
            embedded_refusals.append({"body": mutation, "status": "UNSUPPORTED",
                                      "ids": changed["identities"], "rows": rows})
        declarations = [
            {**op, "copy_policy": "copyable"} if op.get("copy_policy") == "forbidden" else op
            for op in declarations
        ]
    pilot_workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    pilot = edit(client, pilot_workspace, "original", [
        *declarations,
        function("advance", signature, body("pilot_v1", prefix=selector)),
        *publish_as("advance", f"{name}.Open.advance"),
    ])
    pilot_result = client.call("commit_workspace", scope(pilot), succeeds=False)
    assert pilot_result["code"] == "VerificationFailed", pilot_result
    pilot_rows = [item["evidence"] for item in pilot_result["verification"]["failures"]
                  if "evidence" in item]
    matching = [row for row in pilot_rows if row.get("check_boundary") == "write"
                and row.get("struct_impl_hash") == pilot["identities"]["open"]
                and row.get("write") == prefix + ["upper"]]
    assert matching, (layout, pilot_rows)
    pilot_failure = matching[0]
    assert pilot_failure["write"] == prefix + ["upper"], pilot_failure
    assert [phase_value(pilot_failure["before"], prefix + [key])
            for key in ("lower", "upper")] == [2, 2], pilot_failure
    assert [phase_value(pilot_failure["after"], prefix + [key])
            for key in ("lower", "upper")] == [2, 1], pilot_failure
    declared = edit(client, workspace, "first", [
        *declarations,
        function("advance", signature, body("v1", prefix=selector)),
        *publish_as("advance", f"{name}.Open.advance"),
    ])
    first, first_report = verify_and_commit(client, declared)
    ids = declared["identities"]
    opened = client.call("open_workspace", {"snapshot_id": first["snapshot_id"]})
    revised = edit(client, opened, "second", [
        version("2", "1"), function("second", signature, body("v2", prefix=selector), ids["plain"]),
        rebind(ids["advance_api"], "second", ids["advance"]),
    ])
    second, second_report = verify_and_commit(client, revised)
    second_impl = revised["identities"]["second"]
    function_rows = [
        read_object(client, f"llmlang://snapshot/{snapshot['snapshot_id']}/object/functions/{implementation}")["row"]
        for snapshot, implementation in ((first, ids["advance"]), (second, second_impl))
    ]
    assert len({row["function_signature_hash"] for row in function_rows}) == 1, function_rows
    proofs = [compare_report(report, implementation, prefix, revision)
              for report, implementation, revision in
              ((first_report, ids["advance"], "1"), (second_report, second_impl, "2"))]
    proof_ids = set()
    for version_proofs in proofs:
        proof_ids |= {item["struct_impl_hash"] for item in version_proofs}
    assert proof_ids == {ids["open"]}, proofs
    evidence = {
        "pilot_failure": pilot_failure,
        "embedded_move_only_refusals": embedded_refusals,
        "published_copy_policy": "copyable" if prefix else "forbidden",
        "providers": [ids["advance"], second_impl],
        "snapshots": [first["snapshot_id"], second["snapshot_id"]],
        "structures": {key: ids[key] for key in ("open", "settled", "open_rules", "settled_rules")},
        "signature": signature,
        "interface": ids["advance_api"],
        "signature_hash": function_rows[0]["function_signature_hash"],
        "mutation_proofs": proofs,
        "construction_proofs": [report["state_construction_checks"] for report in (first_report, second_report)],
        "invalid_order": rejected_order(client, second, ids, second_impl, signature, prefix, selector),
        "authored_owned_transition": observe_owned_boundary(client, second, name, layout, ids),
    }
    return name, selector, (first, second), evidence


def native_witness(client, snapshot, name, selector, optimize, rustc, scratch, run_controls):
    imported = client.call("import_package", {"path": snapshot["package_path"]})
    assert imported["snapshot_id"] == snapshot["snapshot_id"], imported
    artifact = client.call("build_package", {"snapshot_id": imported["snapshot_id"],
                                             "target": "linux-x86_64", "optimize": optimize})
    built = Path(artifact["artifact"])
    symbols = artifact["exports"]
    make, done, advance = (symbols[f"{name}.{suffix}"] for suffix in
                           ("make_open", "make_settled", "Open.advance"))
    source = scratch / "probe.rs"
    executable = scratch / "probe"
    common = [rustc, "--edition=2021", source, "--extern", f"llmlang_native={built}"]
    capture = {
        "artifact_sha256": digest(built), "symbols": [make, done, advance],
        "optimize": optimize, "version": snapshot["version"],
    }
    try:
        source.write_text(f"""fn main() {{
    let original = llmlang_native::{make}();
    let mut owner = original;
    let initial = (owner.{selector}lower, owner.{selector}upper);
    llmlang_native::{advance}(&mut owner);
    let final_state = (owner.{selector}lower, owner.{selector}upper);
    {'let _ = owner;' if selector else 'drop(owner);'}
    let settled = if final_state == (2, 2) {{
        let owner = llmlang_native::{done}();
        owner.{selector}lower == 2 && owner.{selector}upper == 2
    }} else {{ false }};
    println!("{{}} {{}} {{}} {{}} {{}}", initial.0, initial.1, final_state.0, final_state.1, u8::from(settled));
}}
""")
        capture["probe_source"] = source.read_text()
        subprocess.run([*common, "-o", executable], check=True, timeout=60)
        capture["probe_sha256"] = digest(executable)
        output = subprocess.check_output([executable], timeout=10, text=True)
        numbers = [int(word) for word in output.split()]
        assert numbers == PROTOCOL["expected"][snapshot["version"]]["native"], numbers
        capture["observation"] = numbers
        executable.unlink()
        if run_controls:
            wrong_phase = f"""fn main() {{
                let mut value = llmlang_native::{done}();
                llmlang_native::{advance}(&mut value);
            }}"""
            moves_source = f"""fn main() {{
                let old = llmlang_native::{make}();
                let moved = old;
                println!("{{}} {{}}", moved.{selector}lower, old.{selector}lower);
            }}"""
            controls = [("settled_receiver", wrong_phase, "E0308")]
            if not selector:
                controls.append(("source_reuse", moves_source, "E0382"))
            for label, source_text, expected in controls:
                source.write_text(source_text + "\n")
                result = subprocess.run([*common, "--emit=metadata", "-o", scratch / "negative.rmeta"],
                                        capture_output=True, text=True, timeout=30)
                codes = re.findall(r"^error\[(E\d+)\]", result.stderr, re.M)
                assert result.returncode and codes == [expected], (label, result.stderr)
                diagnostic = [line.strip() for line in result.stderr.splitlines()
                              if any(token in line for token in ("moved value", "expected", "found"))]
                capture[label] = {"source": source.read_text(), "codes": codes, "diagnostic": diagnostic}
    finally:
        built.unlink()
        executable.unlink(missing_ok=True)
    return capture


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    helper_base = "draft/build/server/tests"
    root = args.repo.resolve()
    versioned = [f"{helper_base}/{name}" for name in HELPERS]
    versioned.extend(("draft/build/server/mcp_client.py", "draft/build/server/run_timing.py"))
    pinned = {}
    for path in versioned:
        baseline = subprocess.check_output(
            ["git", "show", f"{PROTOCOL['baseline']}:{path}"], cwd=root)
        assert (root / path).read_bytes() == baseline, path
        pinned[path] = hashlib.sha256(baseline).hexdigest()
    sys.path.insert(0, str(root / helper_base))
    global EDITION, PLAIN, borrow, function, publish_as, version, apply_request, local, scope, read_object
    from associated_operations_target import EDITION, PLAIN, borrow, function, publish_as, version
    from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons
    rustc = os.environ.get("RUSTC", "rustc")
    evidence = {
        "server_sha256": digest(args.server), "rustc_version": subprocess.check_output(
            [rustc, "--version"], text=True).strip(),
        "helpers": pinned,
        "files": {name: digest(HERE / name) for name in ("protocol.json", "bodies.json")},
        "layouts": {},
    }
    with TemporaryDirectory(prefix="static-owned-providers-") as temporary:
        scratch = Path(temporary)
        try:
            with server(args.server, scratch / "author") as client:
                entries = [author(client, layout) for layout in PROTOCOL["matrix"]["representations"]]
            with server(args.server, scratch / "fresh") as fresh:
                for layout, (name, selector, snapshots, receipts) in zip(
                        PROTOCOL["matrix"]["representations"], entries, strict=True):
                    receipts["native"] = [native_witness(
                        fresh, snapshot, name, selector, optimize, rustc, scratch,
                        run_controls=snapshot["version"] == "2" and not optimize,
                    ) for snapshot in snapshots for optimize in (False, True)]
                    evidence["layouts"][layout] = receipts
        finally:
            shutdown_suite_daemons()
    print(json.dumps(evidence, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
