"""Check ordinary lazy filter obligations, translation cap and a finite native caller."""

import argparse
from collections import deque
from hashlib import file_digest
from itertools import product
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_bytes())
sys.path[:0] = [str(ROOT / path) for path in ("draft/build/server/tests", "draft/build/server")]
from libc_fixtures import FIXTURE_VERSION, export
from mcp_e2e import apply_request, published_verification_runs, scope, server, shutdown_suite_daemons, stop_suite_daemon
from package_certificates_target import traced_z3
from stdlib_io_packages import FILTER_BODY, filter_declarations, iter_declarations, next_declarations

CONTRACT = "filters_in_order(value, predicate)"
NAMES = [f"predicate_{index}" for index in range(8)]
GUARD = "if predicate(&item) { "
RETURN = "return Some(item);"


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def author(client, name):
    """Author the maintained generic provider and inspect its exact stored source scope."""
    fixture = PLAN["arms"][name]
    version = name.replace("_", "-")
    workspace = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
    work = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, version, [
        {"op": "set_version", "version": version, "expected_version": None},
        *next_declarations(), *iter_declarations(), *filter_declarations(fixture["canonicalBody"]),
    ]))
    ids = work["identities"]
    graph = client.call("inspect_spg", {"workspace_id": work["workspace_id"]})["tables"]
    stored = graph["functions"][ids["filter"]]
    signature = graph["function_signatures"][stored["functionSignatureHash"]]["functionSignatureContent"]
    rule, = [row for row in graph["contract_rules"].values() if row["contractHash"] == ids["filter_contract"]]
    assert rule["kind"] == "ensures" and rule["predicate"] == {"expression": CONTRACT}, rule
    assert "Iterator" in signature and "CallableMut" in signature and "Shared" in signature and "Bool" in signature
    assert stored["canonicalBody"] == fixture["canonicalBody"], stored
    return work, {"ids": ids, "function": stored, "signature": signature, "rule": rule}


def depth_of(source):
    """Decode the exact fixed source grammar and nested predicate observations."""
    marker = "if predicate(&item) { return Some(item); }"
    before, after = FILTER_BODY.split(marker)
    assert source.startswith(before) and source.endswith(after), source
    cell = source[len(before):-len(after)]
    branching, close = cell.split(RETURN)
    calls = branching.count(GUARD)
    assert calls > 0 and branching == GUARD * calls and close == " }" * calls, cell
    return calls


def queries(logs):
    """Recover actual solver inputs independent of process options and timeouts."""
    result = []
    for path in logs.iterdir():
        for fragment in path.read_bytes().split(b"(reset)\n")[1:]:
            query = re.search(rb"\(set-option :timeout \d+\)\n(.*?)\n\(check-sat\)\n", fragment, re.DOTALL)
            if query and b"(declare-const predicate_0 Bool)" in query[1]:
                result.append(query[1].decode())
    return result


def expected_wire(depth):
    """Render the path partition, including the distinct predicate event ordinals."""
    declarations = "\n".join(f"(declare-const {name} Bool)" for name in ["yielded", *NAMES])
    paths = [(NAMES[:depth], "predicate_0" if depth == 1 else "false")]
    for index in reversed(range(depth)):
        path = [*NAMES[:index], f"(not {NAMES[index]})"]
        paths.append((path, "(not predicate_0)" if index == 0 else "false"))
    failures = "\n".join(f"(and yielded true {' '.join(guards)} (not {conforms}))"
                         for guards, conforms in paths)
    return f"{declarations}\n(assert (or {failures}))"


def parse_counterexample(query):
    """Read the observed Boolean assertion without reusing the path projection."""
    def parse(tokens):
        token = tokens.popleft()
        if token != "(":
            assert token != ")"
            return token
        terms = []
        while tokens[0] != ")":
            terms.append(parse(tokens))
        tokens.popleft()
        return terms

    assertion, = [line for line in query.split("(assert ") if line.lstrip().startswith("(or ")]
    tokens = deque(re.findall(r"[()]|[^()\s]+", assertion))
    tree = parse(tokens)
    assert list(tokens) == [")"]
    return tree


def evaluate(term, assignments):
    if isinstance(term, str):
        return {"true": True, "false": False}[term] if term in {"true", "false"} else assignments[term]
    operator, *arguments = term
    if operator == "not":
        operand, = arguments
        return not evaluate(operand, assignments)
    if operator == "and":
        return all(evaluate(arg, assignments) for arg in arguments)
    assert operator == "or"
    return any(evaluate(arg, assignments) for arg in arguments)


def audit_wire(query, depth, expected, z3):
    """Compare emitted formula with exhaustive loop-item semantics and exact Z3 replay."""
    assert query == expected_wire(depth), query
    assertion = parse_counterexample(query)
    witnesses = []
    for bits in product((False, True), repeat=9):
        yielded, *callbacks = bits
        trail = callbacks[:depth]
        calls = next((index + 1 for index, value in enumerate(trail) if not value), depth)
        returns = all(trail)
        bad = yielded and (calls != 1 or returns != callbacks[0])
        assert evaluate(assertion, dict(zip(["yielded", *NAMES], bits, strict=True))) == bad
        if bad:
            witnesses.append(bits)
    replay = subprocess.run([z3, "-in", "-smt2"], input=query + "\n(check-sat)\n(exit)\n",
                            capture_output=True, text=True, check=True, timeout=10)
    assert not replay.stderr and replay.stdout.strip() == expected
    return {"verdict": expected, "assignments": 512, "violations": len(witnesses),
            "witness_in_declared_order": witnesses[0] if witnesses else None}


def test_provider(client, logs, label, z3):
    """Observe exact real provider/public roles and required publication or refusal."""
    work, published_subject = author(client, label)
    fixture = PLAN["arms"][label]
    depth = depth_of(published_subject["function"]["canonicalBody"])
    assert depth == fixture["depth"]
    preview = client.call("verify_workspace", scope(work))
    report = preview["report"]["report"]
    rows = [row for row in report.get("sequence_checks", []) if row.get("predicate") == CONTRACT]
    wires = queries(logs)
    assert len(set(wires)) == (fixture["solver"] is not None), (label, rows, wires)
    verified = fixture["publish"]
    assert preview["report"]["ok"] == verified, preview
    if fixture["solver"] is not None:
        assert {row["kind"] for row in rows} == {"body_conformance", "public_refinement"} and len(rows) == 2, rows
        assert all(row["rule_hash"] == published_subject["rule"]["ruleHash"] for row in rows)
        assert all(row["implementation_hash"] == published_subject["ids"]["filter"] for row in rows)
        assert all(row["status"] == fixture["role"] for row in rows), rows
        if not verified:
            assert all(row["reason"] == "a verification condition has a countermodel" for row in rows), rows
        semantic = audit_wire(wires[0], depth, fixture["solver"], z3)
    else:
        assert report["status"] == "UNSUPPORTED" and not rows, report
        semantic = None
    committed = client.call("commit_workspace", scope(work), succeeds=verified)
    persistent = []
    if verified:
        scopes = {}
        for run, ob in published_verification_runs(committed["package_path"]):
            if ob.get("callerImplHash") != published_subject["ids"]["filter"]:
                continue
            assert run["status"] == "VERIFIED"
            scopes[ob["obligationHash"]] = ob
        assert {ob["kind"] for ob in scopes.values()} == {"body_conformance", "public_refinement"}, scopes
        persistent = sorted(scopes.values(), key=lambda row: row["obligationHash"])
    else:
        assert committed["code"] == "VerificationFailed", committed
        stored_report = committed["verification"]["report"]["report"]
        assert stored_report["status"] == report["status"]
        compared = [row for row in stored_report.get("sequence_checks", []) if row.get("predicate") == CONTRACT]
        assert [(row["kind"], row["status"], row.get("reason")) for row in compared] == [
            (row["kind"], row["status"], row.get("reason")) for row in rows]
    return {"subject": published_subject, "path_observations": depth, "report": report["status"],
            "roles": rows, "recorded_queries": wires, "semantics": semantic, "failures": preview["failures"],
            "retained_obligations": persistent, "commit": "published" if verified else committed["code"]}, committed


def finite_model(source):
    """Interpret the exact supplier and its detached non-consuming miss control."""
    assert source == PLAN["finiteConsumer"]["canonicalBody"]
    count, = re.findall(r"if index <= (\d+) \{ Some\(index\) \} else \{ None \}", source)
    limit = int(count)
    supplied = list(range(1, limit + 1))
    decreasing_rank = [len(supplied[n:]) for n in range(limit + 1)]
    results = []
    for mask in PLAN["finiteConsumer"]["masks"]:
        kept = [value for value in supplied if mask & (1 << (value - 1))]
        code = sum(value * 4 ** place for place, value in enumerate(reversed(kept)))
        results.append({"mask": mask, "callback_items": supplied, "kept": kept, "rank": decreasing_rank,
                        "result": code * 10 + limit})
    non_consuming_miss = [len(supplied), len(supplied)]
    assert all(before > after for before, after in zip(decreasing_rank, decreasing_rank[1:]))
    assert non_consuming_miss[0] == non_consuming_miss[1]
    return {"masks": results, "detached_non_consuming_miss_rank": non_consuming_miss}


def native(client, directory, provider, provider_ids, rustc):
    """Build and execute only the exact finite caller of the accepted provider."""
    fixture = PLAN["finiteConsumer"]
    name = "filterbudget.probe"
    workspace = client.call("create_package", {"name": "filterbudget", "language_version": "2.5.8.1.1"})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "finite", [
        {"op": "set_version", "version": FIXTURE_VERSION, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "stdlib", "version": provider["version"], "expected_version": None},
        *export(name, fixture["signature"], fixture["canonicalBody"]),
    ]))
    implementation = edited["identities"][name]
    snapshot = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})
    source = snapshot["tables"]["functions"][implementation]
    assert source["canonicalBody"] == fixture["canonicalBody"]
    edge, = [row for row in snapshot["call_graph"]["edges"]
             if row["caller"] == implementation and row["callee"] == provider_ids["filter"]]
    assert edge["required_contract_hash"] == provider_ids["filter_contract"]
    preview = client.call("verify_workspace", scope(edited))
    assert preview["report"]["ok"], preview
    reported = [row for row in preview["report"]["report"].get("sequence_checks", [])
                if row.get("predicate") == CONTRACT]
    assert len(reported) == 2 and {row["kind"] for row in reported} == {"body_conformance", "call_refinement"}
    for row in reported:
        assert row["status"] == "VERIFIED" and not row["solver_check"]
        assert row["implementation_hash"] == provider_ids["filter"]
        assert row["contract_hash"] == provider_ids["filter_contract"]
    selected_call, = [row for row in reported if row["kind"] == "call_refinement"]
    assert selected_call["caller_impl_hash"] == implementation
    committed = client.call("commit_workspace", scope(edited))
    result = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
                                          "optimize": False})
    model = finite_model(source["canonicalBody"])
    exported = result["exports"][name]
    probe = directory / "probe.rs"
    probe.write_text(f'fn main() {{ for i in 0u8..8 {{ println!("{{}}", llmlang_native::{exported}(i)); }} }}\n')
    executable = directory / "probe"
    subprocess.run([rustc, "--edition=2021", probe, "--extern", f"llmlang_native={result['artifact']}",
                    "-o", executable], capture_output=True, check=True, timeout=45)
    invocation = subprocess.run([executable], capture_output=True, text=True, check=True, timeout=10)
    assert not invocation.stderr
    vals = [int(line) for line in invocation.stdout.splitlines()]
    assert vals == [row["result"] for row in model["masks"]], vals
    return {"build": "built_and_executed", "target": "linux-x86_64", "optimization": 0,
            "build_verification_status": result["verification_status"], "source": source,
            "provider_edge": edge, "reference_roles": reported,
            "export": exported, "artifact_sha256": digest(Path(result["artifact"])), "stdout": invocation.stdout}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("server", "z3", "rustc"):
        parser.add_argument(tool, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    assert all(digest(getattr(args, tool)) == expected for tool, expected in PLAN["toolsSha256"].items())
    subprocess.run(["git", "diff", "--exit-code", PLAN["serverSource"], PLAN["baseline"], "--",
                    "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"],
                   cwd=ROOT, capture_output=True, check=True)
    arms = {}
    try:
        with TemporaryDirectory(prefix="llmlang-filter-budget-") as scratch:
            for label in PLAN["arms"]:
                case = Path(scratch) / label
                case.mkdir()
                with patch.dict(os.environ, {"Z3": str(args.z3)}):
                    wrapper, logs = traced_z3(case)
                state = case / "catalog"
                with patch.dict(os.environ, {"Z3": str(wrapper), "RUSTC": str(args.rustc), "LC_ALL": "C"}):
                    with server(args.server, state) as client:
                        arms[label], retained = test_provider(client, logs, label, args.z3)
                        if label == "reference":
                            finite_execution = native(client, case, retained, arms[label]["subject"]["ids"],
                                                      args.rustc)
                stop_suite_daemon(state)
    finally:
        shutdown_suite_daemons()
    print(json.dumps({"id": PLAN["id"], "baseline": PLAN["baseline"], "python": platform.python_version(),
                      "tools_sha256": PLAN["toolsSha256"], "arms": arms,
                      "finite_model": finite_model(finite_execution["source"]["canonicalBody"]),
                      "finite_native": finite_execution}, indent=2, sort_keys=True).replace(scratch, "<scratch>"))


if __name__ == "__main__":
    main()
