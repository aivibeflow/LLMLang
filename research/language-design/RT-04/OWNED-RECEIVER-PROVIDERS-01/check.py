"""Replay move-only owned record and provider state changes through the ordinary Toolchain."""

import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import os
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "f25984aa44fd6294f31c4b1700fb23e963d99f24"
PLAN = "5ccfe7cabc1b9a329c21a1d5bcae9a4263775159bd4ab8e5813e6ea369c6bfef"
FOLLOWUP = "58d5ff739c36816919526d99a32138f11ff6c40cc8fa6a251cf85ea1070a4813"
TESTS = "draft/build/server/tests/"
BINARY_RECEIPT = "research/semantic-representation/RT-05/PUBLIC-PROVIDER-LIFETIMES-01/evidence.json"
SOURCES = (TESTS + "mcp_e2e.py", TESTS + "mcp_test_daemon.py",
           "draft/build/server/mcp_client.py", "draft/build/server/run_timing.py",
           TESTS + "associated_operations_target.py", TESTS + "state_mutation_target.py", BINARY_RECEIPT)


def require(ok, reason):
    """Stop on a changed fixture premise or incorrect observed disposition."""
    if not ok:
        raise ValueError(reason)


def sha(path):
    """Identify the exact tools, source or linked artifacts without holding them in memory."""
    with path.open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def pinned(path):
    """Verify each maintained helper and earlier Toolchain receipt against Git."""
    blob = subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)
    require(sha(ROOT / path) == sha256(blob).hexdigest(), f"changed source: {path}")
    return blob


def operation(client, name, payload):
    """Call the standard MCP tool and retain its actual structured error when refused."""
    result = client.client.call_tool(name, payload)
    if result.get("isError", False):
        data = result.get("structuredContent")
        if data is None:
            data = json.loads(result["content"][0]["text"])
        return False, data
    return True, result["structuredContent"]


def state_rules(mcp, mutations, projection, kind):
    """Build the exact numeric invariant and optional monotone exit relation."""
    field = lambda phase: mutations.field("phase", phase) | {"path": projection}
    constant = lambda value: {"op": "int", "value": value}
    comp = mutations.binary
    intact = (comp("and", comp("le", constant(0), field("current")),
                   comp("le", field("current"), constant(1))) if kind == "open" else
              comp("eq", field("current"), constant(1)))
    rules = [{"kind": "invariant", "check_boundary": "operation_exit", "predicate": intact}]
    if kind == "open":
        rules.append({"kind": "transition", "check_boundary": "operation_exit",
                      "predicate": comp("le", field("before"), field("after"))})
    return {"op": "put_state_contract", "id": f"rules_{kind}", "kind": "structure",
            "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
                {"path": projection, "type": "I64"}
            ]}}]}, "rules": rules}


def record(mcp, package, key, fields, contract=None):
    """Declare a distinct move-only owner or its copyable interior cell."""
    name = f"{package}.{key.title()}"
    declaration = {"op": "put_structure", "id": key, "name": name, "parents": [], "fields": fields,
                   "copy_policy": "copyable" if key == "cell" else "forbidden"}
    if contract is not None:
        declaration["contract_hash"] = mcp.local(contract)
    return [declaration, {"op": "bind_structure", "name": name, "structure": mcp.local(key),
                          "expected_structure": None}]


def render_record(package, record_name, nested, phase, payload):
    """Construct only the selected concrete record representation."""
    fields = f"phase: {phase}, amount: {payload}"
    if nested:
        fields = f"cell: record::{package}::Cell {{ {fields} }}"
    return f"record::{package}::{record_name} {{ {fields} }}"


def layout(mcp, associated, mutations, nested, scope_kind):
    """Build the public shell, two state types and the first exact receiver provider."""
    case_name = "nested" if nested else "flat"
    prefix = {"composition": "owned_state", "receiver_only": "owned_receiver",
              "typed_only": "typed_handoff"}[scope_kind]
    package = f"{prefix}_{case_name}"
    path = ["cell", "phase"] if nested else ["phase"]
    phase = ".".join(path)
    amount = "cell.amount" if nested else "amount"
    opened, settled = (f"Structure<{package}.{name}>" for name in ("Open", "Settled"))
    receiver_signature = f"(self: {associated.borrow(opened, 'exclusive')}) -> Unit"
    scalars = [{"name": name, "type": "I64"} for name in ("phase", "amount")]
    layout_fields = [{"name": "cell", "type": {"struct_impl_hash": mcp.local("cell")}}] if nested else scalars
    operations = [associated.version("1"), associated.PLAIN]
    if scope_kind != "typed_only":
        operations.append(state_rules(mcp, mutations, path, "open"))
    if scope_kind == "composition":
        operations.append(state_rules(mcp, mutations, path, "settled"))
    if nested:
        operations += record(mcp, package, "cell", scalars)
    operations += record(mcp, package, "open", layout_fields,
                         "rules_open" if scope_kind != "typed_only" else None)
    if scope_kind != "receiver_only":
        operations += record(mcp, package, "settled", layout_fields,
                             "rules_settled" if scope_kind == "composition" else None)
    fn, publish = associated.function, associated.publish_as
    make = render_record(package, "Open", nested, "0i64", "7i64")
    done = render_record(package, "Settled", nested, "1i64", f"owner.{amount}")
    operations += [
        fn("make", f"() -> {opened}", f"{{ {make} }}"), *publish("make"),
        fn("advance", receiver_signature, f"{{ self.{phase} = 1i64; }}"), *publish("advance"),
    ]
    if scope_kind != "receiver_only":
        operations += [fn("settle", f"(owner: {opened}) -> {settled}", f"{{ {done} }}"), *publish("settle")]
    return package, path, receiver_signature, operations


def select_phases(report, implementation):
    """Project exact structural mutation rows for this operation."""
    return [dict(row) for row in report["state_mutation_checks"]
            if row["implementation_hash"] == implementation]


def verify_receipts(report, implementation, path, provider):
    """Use an independent small footprint oracle for both accepted implementations."""
    observed = select_phases(report, implementation)
    writes, reads = ([path], []) if provider == "base" else ([path, path], [path])
    transitions = [row for row in observed if row["rule_kind"] == "transition" and
                   row["check_boundary"] == "operation_exit"]
    require(len(transitions) == 1, "expected one receiver transition row")
    transition, = transitions
    require(transition["writes"] == writes and transition["reads"] == reads
            and transition["status"] == "VERIFIED", "receiver footprint differed from the source oracle")
    return observed


def publish_variant(client, mcp, associated, package, path, signature, initial, identities, alternate):
    """Rebind the same immutable public operation against the exact previously selected implementation."""
    provider = "alternate" if alternate else "rewind"
    workspace = client.call("open_workspace", {"snapshot_id": initial["snapshot_id"]})
    phase = ".".join(path)
    body = (f"{{ self.{phase} = 1i64; self.{phase} = self.{phase}; }}" if alternate else
            f"{{ self.{phase} = 0i64; }}")
    operations = [associated.version("2" if alternate else "rewind", "1"),
                  associated.function(provider, signature, body, identities["plain"]),
                  {"op": "bind", "interface": identities["advance_api"], "implementation": mcp.local(provider),
                   "expected_implementation": identities["advance"]}]
    ok_apply, applied = operation(client, "apply_change_set", mcp.apply_request(
        workspace["workspace_id"], workspace["revision"], provider, operations))
    if not ok_apply:
        return {"stage": "apply_change_set", "outcome": applied}, None
    target = applied["identities"][provider]
    require(target != identities["advance"], "replacement failed to change implementation identity")
    proof = client.call("verify_workspace", mcp.scope(applied))
    report = proof["report"]["report"]
    decision, committed = operation(client, "commit_workspace", mcp.scope(applied))
    if alternate:
        if not decision:
            return {"stage": "commit_workspace", "verification": report["status"],
                    "outcome": committed}, None
        require(report["status"] == "VERIFIED", f"{package}: accepted alternate without checked transition")
        return {"stage": "published", "implementation": target, "interface": identities["advance_api"],
                "previous_implementation": identities["advance"],
                "mutations": verify_receipts(report, target, path, provider)}, committed
    require(not decision and committed["code"] == "VerificationFailed" and report["status"] == "REJECTED",
            "rewind did not refuse normal publication")
    checks = select_phases(report, target)
    failed, = [row for row in checks if row["rule_kind"] == "transition" and row["status"] == "REJECTED"]
    phase = ".".join(path)
    require(failed["before"][phase] == 1 and failed["after"][phase] == 0, "rewind witness differs from source")
    return {"stage": "rejected", "implementation": target, "interface": identities["advance_api"],
            "mutation": failed, "code": committed["code"]}, None


def artifact_probe(rustc, directory, path, built, package, handoff):
    """Run independent native observations and compile the two exact type misuse controls."""
    keys = ("make", "advance", "settle") if handoff else ("make", "advance")
    exports = {name: built["exports"][f"{package}.{name}"] for name in keys}
    make = f"llmlang_native::{exports['make']}"
    advance = f"llmlang_native::{exports['advance']}"
    settle = f"llmlang_native::{exports['settle']}(open)" if handoff else "open"
    prefix = ".".join(path[:-1])
    fields = f"{prefix}." if prefix else ""
    source = directory / "verify.rs"
    executable = directory / "verify"
    obj = Path(built["artifact"]).resolve(strict=True)
    args = [str(rustc), "--edition=2021", str(source), "--extern", f"llmlang_native={obj}"]
    source.write_text(f"""
fn main() {{
    let mut open = {make}();
    println!("{{}} {{}}", open.{fields}phase, open.{fields}amount);
    {advance}(&mut open);
    println!("{{}} {{}}", open.{fields}phase, open.{fields}amount);
    {advance}(&mut open);
    println!("{{}} {{}}", open.{fields}phase, open.{fields}amount);
    let settled = {settle};
    println!("{{}} {{}}", settled.{fields}phase, settled.{fields}amount);
}}
""")
    source_pin = sha(source)
    subprocess.run([*args, "-o", executable], check=True, capture_output=True, text=True, timeout=30)
    raw = subprocess.check_output([executable], text=True, timeout=10)
    executable.unlink()
    actual = [[int(word) for word in line.split()] for line in raw.splitlines()]
    require(actual == [[0, 7], [1, 7], [1, 7], [1, 7]], "native receiver and owned handoff disagree with oracle")
    refused = {}
    type_cases = [
        ("use-after-move", f"let mut open = {make}(); let _done = {settle}; {advance}(&mut open);", "E0382")
    ]
    if handoff:
        type_cases.append(("settled-receiver",
                           f"let open = {make}(); let mut done = {settle}; {advance}(&mut done);", "E0308"))
    for tag, text, code in type_cases:
        source.write_text("fn main() { " + text + " }\n")
        diagnostic = subprocess.run([*args, "--emit=metadata", "--error-format=json",
                                     "-o", directory / "unused.rmeta"], text=True, capture_output=True,
                                    check=False, timeout=30)
        errors = [row for line in diagnostic.stderr.splitlines() if (row := json.loads(line)).get("level") == "error"
                  and row.get("code") is not None]
        require(diagnostic.returncode != 0 and [row["code"]["code"] for row in errors] == [code],
                f"wrong type or disposition for {tag}: {diagnostic.stderr}")
        refused[tag] = {"code": code, "diagnostic": errors[0]["message"], "source_sha256": sha(source)}
    return {"abi_exports": exports, "archive_sha256": sha(obj), "positive_source_sha256": source_pin,
            "observed_phase_payload": actual, "type_controls": refused}


def run_native(client, rustc, root, package, path, published, handoff):
    """Build one artifact at a time with ordinary requests and release only those test outputs."""
    rows = {}
    for level in (0, 3):
        wanted = {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3}
        ok, built = operation(client, "build_package", wanted)
        if not ok:
            rows[level] = {"stage": "build_package", "outcome": built}
            continue
        artifact = Path(built["artifact"]).resolve(strict=True)
        require(artifact.is_relative_to(client.state_dir / "artifacts"), "unexpected generated artifact path")
        try:
            rows[level] = artifact_probe(rustc, root, path, built, package, handoff)
        finally:
            artifact.unlink()
    return rows


def trials(binary, rustc, root, mcp, associated, mutations):
    """Inspect both declared record shapes through the same normal author and native stages."""
    outcomes = {}
    try:
        with mcp.server(binary, root / "state") as client:
            lane_specs = (("composition", False), ("composition", True), ("receiver_only", False),
                          ("typed_only", False), ("typed_only", True))
            for scope_kind, nested in lane_specs:
                representation = "nested" if nested else "flat"
                package, path, signature, operations = layout(mcp, associated, mutations, nested, scope_kind)
                probe = root / package
                probe.mkdir()
                workspace = client.call("create_package", {"name": package, "language_version": associated.EDITION})
                apply_payload = mcp.apply_request(workspace["workspace_id"], 0, "record", operations)
                ok_apply, applied = operation(client, "apply_change_set", apply_payload)
                result = {"layout": operations, "phase_projection": path, "category": scope_kind}
                outcomes[f"{scope_kind}/{representation}"] = result
                if not ok_apply:
                    result["base"] = {"stage": "apply_change_set", "outcome": applied}
                    continue
                verified = client.call("verify_workspace", mcp.scope(applied))
                report = verified["report"]["report"]
                decision, initial = operation(client, "commit_workspace", mcp.scope(applied))
                if not decision:
                    result["base"] = {"stage": "commit_workspace", "verification": report["status"],
                                      "outcome": initial}
                    continue
                ids = applied["identities"]
                expected_status = "NO_OBLIGATIONS" if scope_kind == "typed_only" else "VERIFIED"
                require(report["status"] == expected_status, f"initial {scope_kind} status: {report['status']}")
                result["base"] = {
                    "stage": "published", "verification": report["status"], "identities": ids,
                    "constructor_checks": report.get("state_construction_checks", []),
                    "mutations": (verify_receipts(report, ids["advance"], path, "base")
                                  if scope_kind != "typed_only" else report.get("state_mutation_checks", [])),
                    "native": run_native(client, rustc, probe, package, path, initial, scope_kind != "receiver_only"),
                }
                if scope_kind == "typed_only":
                    continue
                for alternative in (True, False):
                    label = "alternate" if alternative else "rewind"
                    info, published = publish_variant(client, mcp, associated, package, path, signature,
                                                      initial, ids, alternative)
                    if published:
                        info["native"] = run_native(client, rustc, probe, package, path, published,
                                                    scope_kind != "receiver_only")
                    result[label] = info
    finally:
        mcp.shutdown_suite_daemons()
    return outcomes



def scope_replay(reports):
    """Separate volatile request IDs and exact temporary native artifact identities."""
    exact = {}
    for subject, result in reports.items():
        for label in ("base", "alternate", "rewind"):
            attempt = result.get(label, {})
            facts = {}
            verification = attempt.get("outcome", {}).get("verification", {})
            if "workspace_id" in verification:
                facts["workspace_id"] = verification.pop("workspace_id")
            if "run_ids" in verification:
                ids = verification.pop("run_ids")
                verification["run_id_count"] = len(ids)
                facts["run_ids"] = ids
            native = {level: row.pop("archive_sha256") for level, row in attempt.get("native", {}).items()
                      if "archive_sha256" in row}
            if native:
                facts["archive_sha256_by_optimization"] = native
            if facts:
                exact[f"{subject}/{label}"] = facts
    return exact


def main():
    """Verify preregistered inputs and record normal or refused outcomes without promotion."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("server", type=lambda value: Path(value).resolve(strict=True))
    cli.add_argument("rustc", type=lambda value: Path(value).resolve(strict=True))
    cli.add_argument("--exact-receipt", type=Path)
    args = cli.parse_args()
    preregistered = sha(HERE / "preregister.json")
    require(preregistered == PLAN, "changed preregistered plan")
    followup = sha(HERE / "followup.json")
    require(followup == FOLLOWUP, "changed isolation control plan")
    sources = {path: sha256(pinned(path)).hexdigest() for path in SOURCES}
    prior = json.loads((ROOT / BINARY_RECEIPT).read_bytes())
    require(prior["server_sha256"] == sha(args.server), "different exact Toolchain binary")
    sys.path.insert(0, str(ROOT / TESTS))
    import associated_operations_target as associated
    import mcp_e2e as mcp
    import state_mutation_target as mutations

    with TemporaryDirectory(prefix="llmlang-owned-type-provider-") as scratch:
        reports = trials(args.server, args.rustc, Path(scratch), mcp, associated, mutations)
    exact = scope_replay(reports)
    if args.exact_receipt:
        args.exact_receipt.write_text(json.dumps({"python_hash_seed": os.environ.get("PYTHONHASHSEED"),
                                                 "temporary_exact_identities": exact},
                                                indent=2, sort_keys=True) + "\n")
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "preregister_sha256": preregistered,
                      "isolation_control_plan_sha256": followup,
                      "source_sha256": sources, "runner_sha256": sha(Path(__file__)),
                      "server_sha256": prior["server_sha256"], "rustc_sha256": sha(args.rustc),
                      "rustc": subprocess.check_output([args.rustc, "--version"], text=True).strip(),
                      "representations": reports}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
