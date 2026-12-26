"""Collect exact ordinary MCP and native observations for the owned handoff matrix."""
import argparse
import gzip
from hashlib import file_digest
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BODIES = json.loads((HERE / "bodies.json").read_bytes())
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from associated_operations_target import EDITION, PLAIN, borrow, function, publish_as, version
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons
from state_mutation_target import binary, field


def digest(path):
    with Path(path).open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def body(label, package, extended):
    return BODIES[label]["canonicalBody"].replace("@PACKAGE@", package).replace(
        "@SENTINEL@", "sentinel: 31i64," if extended else "")


def rules(name):
    phase, credit = field("phase"), field("credit")
    zero, one, nine = ({"op": "int", "value": value} for value in (0, 1, 9))
    phase_rule = (binary("eq", phase, one) if name == "Sealed" else
                  binary("and", binary("le", zero, phase), binary("le", phase, one)))
    predicate = binary("and", phase_rule,
                       binary("and", binary("le", zero, credit), binary("le", credit, nine)))
    return {"op": "put_state_contract", "id": name.lower() + "_rule", "kind": "structure",
            "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
                {"path": [key], "type": "I64"} for key in ("phase", "credit")
            ]}}]}, "rules": [{"kind": "invariant", "check_boundary": "operation_exit",
                             "predicate": predicate}]}


def declaration(package, name, fields, contracted):
    key = name.lower()
    qualified = f"{package}.{name}"
    entry = {"op": "put_structure", "id": key, "name": qualified, "parents": [],
             "copy_policy": "forbidden", "fields": [{"name": field, "type": "I64"} for field in fields]}
    if contracted:
        entry["contract_hash"] = local(key + "_rule")
    return [entry, {"op": "bind_structure", "name": qualified, "structure": local(key),
                    "expected_structure": None}]


def observe(client, row, method, arguments):
    result = client.client.call_tool(method, arguments)
    row["calls"].append({"method": method, "arguments": arguments, "result": result})
    response = result.get("structuredContent")
    return None if result.get("isError") else response


def edit(client, row, ws, tag, operations):
    return observe(client, row, "apply_change_set",
                   apply_request(ws["workspace_id"], ws["revision"], tag, operations))


def verify_commit(client, row, workspace):
    if workspace is None:
        return None
    observe(client, row, "verify_workspace", scope(workspace))
    return observe(client, row, "commit_workspace", scope(workspace))


def binding(interface, operation, previous):
    return {"op": "bind", "interface": interface, "implementation": local(operation),
            "expected_implementation": previous}


def tree(package_path):
    root = Path(package_path)
    return {str(path.relative_to(root)): digest(path) for path in sorted(root.rglob("*")) if path.is_file()}


def native(client, row, snapshot, package, extended, scratch):
    imported = observe(client, row, "import_package", {"path": snapshot["package_path"]})
    if imported is None:
        return
    built = observe(client, row, "build_package", {"snapshot_id": imported["snapshot_id"],
                                                   "target": "linux-x86_64", "optimize": False})
    if built is None:
        return
    archive = Path(built["artifact"])
    old, advance, finish = (f"llmlang_native::{built['exports'][package + '.' + name]}"
                            for name in ("make", "advance", "handoff"))
    source = scratch / "probe.rs"
    output = scratch / "probe"
    base = f"let mut initial = {old}(); {advance}(&mut initial); let mut sealed = {finish}(initial);"
    sample = "sealed.sentinel" if extended else "-1"
    positive = (base + ' println!("{} {} {} {}", sealed.phase, sealed.credit, ' + sample
                + ", std::mem::size_of_val(&sealed));")
    probes = {"positive": positive}
    if row["case"] == "projected":
        probes |= {"moved": f"{base} {advance}(&mut initial);",
                   "nominal": f"{base} {advance}(&mut sealed);"}
    row["native"] = {"archive_sha256": digest(archive), "probes": {}}
    for label, statements in probes.items():
        probe_source = f"fn main() {{ {statements} }}\n"
        source.write_text(probe_source)
        args = ["rustc", "--edition=2021", "-C", "opt-level=0", "--error-format=json",
                str(source), "--extern", f"llmlang_native={archive}", "-o", str(output)]
        if label != "positive":
            args += ["--emit=metadata"]
        compile_result = subprocess.run(args, capture_output=True, text=True, timeout=45)
        receipt = {"source": probe_source, "compile": process_result(compile_result)}
        if label == "positive" and compile_result.returncode == 0:
            receipt["run"] = process_result(subprocess.run([str(output)], capture_output=True,
                                                          text=True, timeout=10))
        row["native"]["probes"][label] = receipt


def process_result(result):
    return {"command": result.args, "exit": result.returncode,
            "stdout": result.stdout, "stderr": result.stderr}


def case(evidence, layout, mask, name):
    row = {"layout": layout, "mask": mask, "case": name, "calls": []}
    evidence["trials"].append(row)
    return row


def run_lane(author, fresh, evidence, layout, mask, scratch, *, setup_only=False):
    package = f"handoff_{layout}_{mask}"
    extended = layout == "extended"
    fields = PLAN["representations"][layout]
    contracts = PLAN["contract_masks"][mask]
    opened, sealed = (f"Structure<{package}.{name}>" for name in ("Open", "Sealed"))
    receiver = f"(self: {borrow(opened, 'exclusive')}) -> Unit"
    first = case(evidence, layout, mask, "1")
    initial = observe(author, first, "create_package", {"name": package, "language_version": EDITION})
    if initial is None:
        return
    changes = [version("1"), PLAIN, *(rules(name) for name in contracts)]
    for name in ("Open", "Sealed"):
        changes += declaration(package, name, fields, name in contracts)
    changes += [function("make", f"() -> {opened}", body("make", package, extended)),
                *publish_as("make"), function("advance", receiver, body("first", package, extended)),
                *publish_as("advance")]
    authored = edit(author, first, initial, "first", changes)
    initial_snapshot = verify_commit(author, first, authored)
    if initial_snapshot is None:
        return
    ids = authored["identities"]
    second = case(evidence, layout, mask, "2")
    work = observe(author, second, "open_workspace", {"snapshot_id": initial_snapshot["snapshot_id"]})
    if work is None:
        return
    edited = edit(author, second, work, "rebind", [version("2", "1"),
                  function("second", receiver, body("second", package, extended), ids["plain"]),
                  binding(ids["advance_api"], "second", ids["advance"])])
    current = verify_commit(author, second, edited)
    if current is None or setup_only:
        return
    before = tree(current["package_path"])
    roster = ["projected", "constant", "invalid"]
    if "Sealed" in contracts:
        roster += ["factory_constant", "factory_invalid"]
    if mask == "none":
        roster += ["wrong"]
    for name in roster:
        row = case(evidence, layout, mask, name)
        workspace = observe(author, row, "open_workspace", {"snapshot_id": current["snapshot_id"]})
        if workspace is None:
            continue
        if name == "wrong":
            candidate = [function(name, f"(self: {borrow(sealed, 'exclusive')}) -> Unit",
                                  body(name, package, extended), ids["plain"]),
                         binding(ids["advance_api"], name, edited["identities"]["second"])]
        else:
            factory = name.startswith("factory_")
            signature = f"() -> {sealed}" if factory else f"(owner: {opened}) -> {sealed}"
            label = name.removeprefix("factory_")
            candidate = [function("handoff", signature, body(label, package, extended), ids["plain"]),
                         *publish_as("handoff", contract=ids["plain"])]
        result = edit(author, row, workspace, name, [version(name, "2"), *candidate])
        snapshot = verify_commit(author, row, result)
        row["prior_snapshot_intact"] = before == tree(current["package_path"])
        row["candidate_directory_exists"] = (Path(current["package_path"]).parent / name).exists()
        if snapshot is not None and name in ("projected", "constant", "invalid"):
            native(fresh, row, snapshot, package, extended, scratch)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--scratch", type=Path, default=ROOT.parent)
    args = parser.parse_args()
    evidence = {"baseline": PLAN["baseline"], "platform": platform.platform(),
                "head": subprocess.check_output(["git", "-C", ROOT, "rev-parse", "HEAD"], text=True).strip(),
                "server_sha256": digest(args.server), "trials": [],
                "tools": {key: subprocess.check_output(cmd, text=True).strip() for key, cmd in {
                    "rustc": ["rustc", "--version"], "boogie": [os.environ["BOOGIE"], "/version"],
                    "z3": [os.environ["Z3"], "--version"], "cargo": ["cargo", "--version"]}.items()},
                "inputs_sha256": {name: digest(HERE / name) for name in
                                  ("protocol.json", "bodies.json", "check.py", "audit.py")}}
    try:
        with TemporaryDirectory(prefix="rt04-matrix-", dir=args.scratch) as folder:
            scratch = Path(folder)
            with server(args.server.resolve(strict=True), scratch / "author", timeout=90) as author:
                with server(args.server.resolve(strict=True), scratch / "fresh", timeout=90) as fresh:
                    for layout in PLAN["representations"]:
                        for mask in PLAN["contract_masks"]:
                            run_lane(author, fresh, evidence, layout, mask, scratch)
    except BaseException as failure:
        evidence["interruption"] = repr(failure)
        raise
    finally:
        try:
            shutdown_suite_daemons()
        finally:
            with args.output.open("wb") as output:
                with gzip.GzipFile(fileobj=output, mode="wb", filename="", mtime=0) as archive:
                    archive.write(json.dumps(evidence, sort_keys=True, indent=2).encode() + b"\n")


if __name__ == "__main__":
    main()
