"""Observe verified, exact provider changes and compiled move-only receiver calls."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = json.loads((HERE / "bodies.json").read_bytes())
ROOT = HERE.parents[3]
TESTS = "draft/build/server/tests"
sys.path.insert(0, str(ROOT / TESTS))
from associated_operations_target import EDITION, PLAIN, borrow, function, publish_as, version
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons
from state_mutation_target import binary, field


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def body(label, **values):
    source = BODIES[label]["canonicalBody"]
    for key, value in values.items():
        source = source.replace("@" + key + "@", value)
    return source


def state_contract(settled):
    low, high, phase = (field(name) for name in ("lower", "upper", "phase"))
    integer = lambda value: {"op": "int", "value": value}
    invariant = binary("and", binary("le", integer(0), low),
                       binary("and", binary("le", low, high), binary("le", high, integer(2))))
    phase_rule = (binary("eq", phase, integer(1)) if settled else
                  binary("and", binary("le", integer(0), phase), binary("le", phase, integer(1))))
    predicate = binary("and", invariant, phase_rule)
    rules = [{"kind": "invariant", "check_boundary": boundary, "predicate": predicate}
             for boundary in ("write", "operation_exit")]
    if not settled:
        rules.append({"kind": "transition", "check_boundary": "operation_exit",
                      "predicate": binary("le", field("phase", "before"), field("phase", "after"))})
    return {"op": "put_state_contract", "id": "settled_rules" if settled else "open_rules",
            "kind": "structure",
            "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
                {"path": [key], "type": "I64"} for key in ("lower", "upper", "phase")
            ]}}]}, "rules": rules}


def declare(package, name, padded):
    key = name.lower()
    qualified = f"{package}.{name}"
    fields = (["sentinel"] if padded else []) + ["lower", "upper", "phase"]
    return [
        {"op": "put_structure", "id": key, "name": qualified, "parents": [], "copy_policy": "forbidden",
         "fields": [{"name": item, "type": "I64"} for item in fields], "contract_hash": local(key + "_rules")},
        {"op": "bind_structure", "name": qualified, "structure": local(key), "expected_structure": None},
    ]


def edit(client, workspace, tag, changes):
    return client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], tag, changes))


def rebind(interface, implementation, previous):
    return {"op": "bind", "interface": interface, "implementation": local(implementation),
            "expected_implementation": previous}


def verify(client, workspace):
    result = client.call("verify_workspace", scope(workspace))
    return result["report"]["report"], result["failures"]


def version_receipt(client, workspace, snapshot, package, selected, wrapper, callee, plain):
    report, failures = verify(client, workspace)
    assert report["status"] == "VERIFIED" and not failures, failures
    wrapper_checks = [row for row in report["state_mutation_checks"] if row["implementation_hash"] == wrapper]
    provider_checks = [row for row in report["state_mutation_checks"] if row["implementation_hash"] == selected]
    scoped = [row for row in wrapper_checks if row.get("callee_impl_hash")]
    assert scoped and all(row["callee_impl_hash"] == callee and row["required_contract_hash"] == plain for row in scoped)
    assert provider_checks and all(row["status"] == "VERIFIED" for row in provider_checks)
    committed = client.call("commit_workspace", scope(workspace))
    if snapshot is not None:
        assert snapshot["snapshot_id"] != committed["snapshot_id"]
    record = f"llmlang://snapshot/{committed['snapshot_id']}/object/functions/"
    function = read_object(client, record + wrapper)["row"]
    assert function["canonical_body"] == body("drive", CALLEE=callee, CONTRACT=plain)
    return committed, {"snapshot": committed["snapshot_id"], "version": committed["version"],
                       "provider": selected, "wrapper": wrapper, "callee": callee, "required": plain,
                       "report_status": report["status"], "wrapper_checks": wrapper_checks,
                       "provider_checks": provider_checks, "saved_wrapper_body": function["canonical_body"],
                       "wrapper_signature_hash": function["function_signature_hash"]}


def unchanged_paths(snapshot):
    root = Path(snapshot["package_path"])
    return {str(path.relative_to(root)): digest(path) for path in root.rglob("*") if path.is_file()}


def author(client, layout):
    padded = layout == "padded"
    package = f"reborrow_{layout}"
    owned = f"Structure<{package}.Open>"
    receiver = f"(self: {borrow(owned, 'exclusive')}) -> Unit"
    workspace = client.call("create_package", {"name": package, "language_version": EDITION})
    sentinel = "sentinel: 13i64," if padded else ""
    changes = [
        version("1"), PLAIN, state_contract(False), state_contract(True),
        *declare(package, "Open", padded), *declare(package, "Settled", padded),
        function("make_open", f"() -> {owned}", body("make_open", PACKAGE=package, SENTINEL=sentinel)),
        *publish_as("make_open"),
        function("make_settled", f"() -> Structure<{package}.Settled>",
                 body("make_settled", PACKAGE=package, SENTINEL=sentinel)),
        *publish_as("make_settled"),
        function("provide", receiver, body("first")), *publish_as("provide"),
    ]
    initial = edit(client, workspace, "initial-provider", changes)
    ids = initial["identities"]
    first = selected = ids["provide"]
    plain = ids["plain"]
    initial = edit(client, initial, "exact-caller", [
        function("drive", receiver, body("drive", CALLEE=first, CONTRACT=plain), plain),
        *publish_as("drive", contract=plain),
    ])
    selected_wrapper = initial["identities"]["drive"]
    drive_api = initial["identities"]["drive_api"]
    committed, report = version_receipt(client, initial, None, package, selected, selected_wrapper, first, plain)
    versions = [(committed, report)]
    for number, provider in (("2", "second"), ("3", None), ("4", "third")):
        current = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
        mutations = [version(number, committed["version"])]
        if provider:
            mutations += [function(provider, receiver, body(provider), plain),
                          rebind(ids["provide_api"], provider, selected)]
        else:
            callee = selected
            mutations += [function("rebound_drive", receiver, body("drive", CALLEE=callee, CONTRACT=plain), plain),
                          rebind(drive_api, "rebound_drive", selected_wrapper)]
        updated = edit(client, current, f"publish-{number}", mutations)
        if provider:
            selected = updated["identities"][provider]
        else:
            selected_wrapper = updated["identities"]["rebound_drive"]
        callee = first if number == "2" else callee
        committed, report = version_receipt(client, updated, committed, package, selected, selected_wrapper, callee, plain)
        versions.append((committed, report))

    files_before = unchanged_paths(committed)
    bad = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    denied_candidate = edit(client, bad, "third-in-caller", [
        version("5", "4"), function("bad_drive", receiver, body("drive", CALLEE=selected, CONTRACT=plain), plain),
        rebind(drive_api, "bad_drive", selected_wrapper),
    ])
    bad_id = denied_candidate["identities"]["bad_drive"]
    refused = client.call("commit_workspace", scope(denied_candidate), succeeds=False)
    assert refused["code"] == "VerificationFailed"
    report = refused["verification"]["report"]["report"]
    failed = [item["evidence"] for item in refused["verification"]["failures"]
              if item["evidence"]["implementation_hash"] == bad_id]
    assert report["status"] == "REJECTED" and failed, refused
    assert unchanged_paths(committed) == files_before
    assert not (Path(committed["package_path"]).parent / "5").exists()

    identity = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    identity_candidate = edit(client, identity, "owned-identity", [
        version("identity", "4"), function("owned_identity", f"(owner: {owned}) -> {owned}",
                                          body("same_type_owner"), plain),
        *publish_as("owned_identity", contract=plain),
    ])
    identity_report, identity_failures = verify(client, identity_candidate)
    identity_status = identity_report["status"]
    identity_snapshot = None
    if not identity_failures:
        identity_snapshot = client.call("commit_workspace", scope(identity_candidate))
    else:
        identity_rejected = client.call("commit_workspace", scope(identity_candidate), succeeds=False)
        assert identity_rejected["code"] == "VerificationFailed"
    return package, versions, {
        "layout": layout, "structures": {key: ids[key] for key in ("open", "settled", "open_rules", "settled_rules")},
        "negative": {"status": report["status"], "wrapper": bad_id, "callee": selected, "failures": failed,
                     "ctx_checks": [row for row in report["state_mutation_checks"] if row["implementation_hash"] == bad_id],
                     "prior_package_unchanged": True},
        "owned_identity": {"status": identity_status, "failures": identity_failures,
                           "snapshot": identity_snapshot["snapshot_id"] if identity_snapshot else None},
    }, identity_snapshot


def run_native(client, snapshot, package, padded, rustc, scratch, optimize, *, identity=False, controls=False):
    imported = client.call("import_package", {"path": snapshot["package_path"]})
    assert imported["snapshot_id"] == snapshot["snapshot_id"]
    built = client.call("build_package", {"snapshot_id": imported["snapshot_id"],
                                          "target": "linux-x86_64", "optimize": optimize})
    assert built["snapshot_id"] == imported["snapshot_id"]
    archive = Path(built["artifact"])
    names = built["exports"]
    make, settled, drive, provide = (names[f"{package}.{name}"] for name in
                                    ("make_open", "make_settled", "drive", "provide"))
    code = scratch / "owned_probe.rs"
    probe = code.with_suffix("")
    common = [rustc, "--edition=2021", "-C", f"opt-level={3 if optimize else 0}",
              code, "--extern", f"llmlang_native={archive}"]
    initial = "let mut owner = original;"
    if identity:
        owner_identity = names[f"{package}.owned_identity"]
        initial = f"let mut owner = llmlang_native::{owner_identity}(original);"
    sentinel = "owner.sentinel" if padded else "-1"
    source = f"""
fn main() {{
    let original = llmlang_native::{make}();
    {initial}
    llmlang_native::{drive}(&mut owner);
    let mut direct = llmlang_native::{make}();
    llmlang_native::{provide}(&mut direct);
    let replacement = llmlang_native::{settled}();
    println!("{{}} {{}} {{}} {{}} {{}} {{}} {{}} {{}} {{}}", owner.lower, owner.upper,
             owner.phase, {sentinel}, std::mem::size_of_val(&owner),
             direct.lower, direct.upper, direct.phase, replacement.phase);
}}
"""
    try:
        code.write_text(source)
        subprocess.run([*common, "-o", probe], check=True, timeout=45)
        observations = subprocess.check_output([probe], text=True, timeout=10)
        result = {"version": snapshot["version"], "optimization": 3 if optimize else 0,
                  "artifact_sha256": digest(archive), "native_authoring_status": built["verification_status"],
                  "probe_sha256": digest(probe), "result": [int(value) for value in observations.split()]}
        probe.unlink()
        if controls:
            snippets = {
                "moved_open": (f"let mut original = llmlang_native::{make}(); let mut moved = original; "
                               f"llmlang_native::{drive}(&mut moved); llmlang_native::{drive}(&mut original);", "E0382"),
                "settled_receiver": (f"let mut owner = llmlang_native::{settled}(); "
                                     f"llmlang_native::{drive}(&mut owner);", "E0308"),
            }
            result["negative_compile"] = {}
            for label, (snippet, expected) in snippets.items():
                code.write_text("fn main() { " + snippet + " }\n")
                rejected = subprocess.run([*common, "--emit=metadata", "-o", probe], text=True,
                                          capture_output=True, timeout=30)
                found = re.findall(r"^error\[(E\d+)\]", rejected.stderr, re.M)
                assert rejected.returncode != 0 and found == [expected], rejected.stderr
                result["negative_compile"][label] = found
        return result
    finally:
        archive.unlink(missing_ok=True)
        probe.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    assert digest(args.server) == PROTOCOL["server_sha256"]
    maintained = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    assert not subprocess.check_output(
        ["git", "diff", "--name-only", PROTOCOL["server_source"], PROTOCOL["baseline"], "--", *maintained], cwd=ROOT)
    files = [f"{TESTS}/{name}" for name in ("associated_operations_target.py", "mcp_e2e.py",
                                          "mcp_test_daemon.py", "state_mutation_target.py")]
    files += ["draft/build/server/mcp_client.py", "draft/build/server/run_timing.py"]
    pins = {}
    for name in files:
        exact = subprocess.check_output(["git", "show", f"{PROTOCOL['baseline']}:{name}"], cwd=ROOT)
        assert (ROOT / name).read_bytes() == exact
        pins[name] = sha256(exact).hexdigest()
    rustc = os.environ.get("RUSTC", "rustc")
    evidence = {"baseline": PROTOCOL["baseline"], "server_sha256": PROTOCOL["server_sha256"], "helpers": pins,
                "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
                "inputs_sha256": {name: digest(HERE / name) for name in ("protocol.json", "bodies.json", "check.py")},
                "layouts": {}}
    with TemporaryDirectory(prefix="rt04-reborrow-") as folder:
        scratch = Path(folder)
        try:
            with server(args.server, scratch / "author") as client:
                authors = [author(client, layout) for layout in PROTOCOL["layouts"]]
            with server(args.server, scratch / "fresh") as client:
                for package, versions, receipt, identity_snapshot in authors:
                    results = []
                    for snapshot, _ in versions:
                        for optimize in (False, True):
                            results.append(run_native(client, snapshot, package, receipt["layout"] == "padded", rustc,
                                                      scratch, optimize, controls=snapshot["version"] == "3" and not optimize))
                    if identity_snapshot is not None:
                        results.append(run_native(client, identity_snapshot, package, receipt["layout"] == "padded", rustc,
                                                  scratch, False, identity=True))
                    evidence["layouts"][receipt["layout"]] = receipt | {
                        "versions": [report for _, report in versions], "native": results}
        finally:
            shutdown_suite_daemons()
    print(json.dumps(evidence, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
