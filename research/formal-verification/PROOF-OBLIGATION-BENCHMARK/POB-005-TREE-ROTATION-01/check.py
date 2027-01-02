"""Check the ordinary fixed-shape POB-005 state construction route."""

import argparse
from collections import Counter
from hashlib import file_digest, sha256
from itertools import combinations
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
PROTOCOL_PATH = HERE / "protocol.json"
PROTOCOL = json.loads(PROTOCOL_PATH.read_bytes())
BODY_PATH = HERE / "bodies.json"
BODIES = {name: row["canonicalBody"] for name, row in json.loads(BODY_PATH.read_bytes()).items()}
TESTS = "draft/build/server/tests"
CASE = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/cases/POB-005.json"
NAMES = ("Leaf", "Demoted", "Rotated")
PACKAGE = "pob005"
RULES = (
    ("promoted_root", "key", "from_right"),
    ("old_root", "left.key", "from_root"),
    ("old_left_key", "left.left.key", "from_left"),
    ("old_left_present", "left.left.present", 1),
)
FIELDS = {
    "Leaf": (("key", "I64"), ("present", "I64")),
    "Demoted": (("key", "I64"), ("left", "Leaf")),
    "Rotated": (("key", "I64"), ("left", "Demoted"), ("from_left", "I64"), ("from_root", "I64"),
                ("from_right", "I64")),
}
SERVER_DIGEST = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
Z3_DIGEST = "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c"


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def state_field(path):
    return {"op": "field", "role": "self", "path": path.split("."), "state": "current"}


def contract():
    """Construct an independent equality invariant for each retained rotation property."""
    viewed = sorted({path for _, left, right in RULES for path in (left, right) if isinstance(path, str)})
    return {"op": "put_state_contract", "id": "rotation_rules", "kind": "structure",
            "state_signature": {"compatibility": "static", "roles": [{"name": "self", "shape": {
                "fields": [{"path": path.split("."), "type": "I64"} for path in viewed],
            }}]},
            "rules": [{"kind": "invariant", "check_boundary": "operation_exit",
                       "predicate": {"op": "binary", "operator": "eq", "left": state_field(left),
                                     "right": state_field(right) if isinstance(right, str)
                                     else {"op": "int", "value": right}}} for _, left, right in RULES]}


def structure(name):
    from mcp_e2e import local

    qualified = f"{PACKAGE}.{name}"
    fields = [{"name": field, "type": kind if kind == "I64" else {"struct_impl_hash": local(kind.lower())}}
              for field, kind in FIELDS[name]]
    operation = {"op": "put_structure", "id": name.lower(), "name": qualified, "copy_policy": "copyable",
                 "fields": fields, "parents": []}
    if name == "Rotated":
        operation["contract_hash"] = local("rotation_rules")
    return [operation, {"op": "bind_structure", "name": qualified, "structure": local(name.lower()),
                        "expected_structure": None}]


def author(client, version_name, body, *, symbolic):
    from associated_operations_target import EDITION, PLAIN, function, publish_as, version
    from mcp_e2e import apply_request

    workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    args = "a: I64, b: I64, c: I64" if symbolic else ""
    signature = f"({args}) -> Structure<{PACKAGE}.Rotated>"
    ops = [version(version_name), PLAIN, contract(),
           *(op for name in NAMES for op in structure(name)),
           function("rotate", signature, body), *publish_as("rotate")]
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "rotation", ops))


def inspect(client, work):
    """Recover typed field shapes and relative invariant paths from the actual workspace."""
    identities = work["identities"]
    rows = client.call("inspect_spg", {"workspace_id": work["workspace_id"]})["tables"]
    selected = rows["functions"][identities["rotate"]]
    expected_contract = identities["rotation_rules"]
    for name, expected in FIELDS.items():
        structure = rows["structures"][identities[name.lower()]]
        observed = structure["canonicalDeclaration"]["fields"]
        assert observed == [{"name": field, "kind": {"scalar": "I64"} if kind == "I64" else
                             {"structImplHash": identities[kind.lower()]}} for field, kind in expected], observed
        if name == "Rotated":
            assert structure["contractHash"] == expected_contract
    rules = {}
    for row in rows["contract_rules"].values():
        if row["contractHash"] != expected_contract:
            continue
        assert row["kind"] == "invariant" and row["checkBoundary"] == "operation_exit"
        expression = row["predicate"]["state"]["binary"]
        field = expression["left"]["field"]
        right = expression["right"]
        assert field["role"] == "self" and field["state"] == "current"
        path = ".".join(field["path"])
        rhs = ".".join(right["field"]["path"]) if "field" in right else int(right["integer"])
        if "field" in right:
            assert right["field"]["role"] == "self" and right["field"]["state"] == "current"
        name, = [key for key, lft, rgt in RULES if (lft, rgt) == (path, rhs)]
        assert expression["operator"] == "eq" and name not in rules
        rules[name] = row
    assert set(rules) == {entry[0] for entry in RULES}
    return identities, selected["canonicalBody"], rules


def decode(source, ids):
    """Decode only the precisely selected constructor grammar and its nested record identities."""
    value = r"(a|b|c|-?\s*\d+i64)"
    leaf = rf"Record_{ids['leaf']}\s*\{{\s*key\s*:\s*{value}\s*,\s*present\s*:\s*{value}\s*,?\s*\}}"
    demoted = rf"Record_{ids['demoted']}\s*\{{\s*key\s*:\s*{value}\s*,\s*left\s*:\s*{leaf}\s*,?\s*\}}"
    shape = rf"\{{\s*Record_{ids['rotated']}\s*\{{\s*key\s*:\s*{value}\s*,\s*left\s*:\s*{demoted}"
    shape += rf"\s*,\s*from_left\s*:\s*{value}\s*,\s*from_root\s*:\s*{value}\s*,\s*from_right\s*:\s*{value}\s*,?\s*\}}\s*\}}"
    matched = re.fullmatch(shape, source)
    assert matched, source
    names = ("key", "left.key", "left.left.key", "left.left.present", "from_left", "from_root", "from_right")
    return {name: int(material[:-3].replace(" ", "")) if material.endswith("i64") else material
            for name, material in zip(names, matched.groups(), strict=True)}


def instantiate(body, triple):
    """Specialize only the three existing argument positions for the finite projection."""
    arguments = dict(zip("abc", triple, strict=True))
    return re.sub(r"(?<=: )([abc])(?=\s*[,}])", lambda item: f"{arguments[item[1]]}i64", body)


def oracle(decoded, triple, variant):
    """Rebuild the two trees and compare exact inorder sequence and promoted root."""
    a, b, c = triple
    arguments = dict(zip("abc", triple, strict=True))
    fields = {key: arguments.get(entry, entry) for key, entry in decoded.items()}
    assert (fields["from_left"], fields["from_root"], fields["from_right"]) == triple
    assert fields["left.left.present"] in (0, 1)
    original = (b, (a, None, None), (c, None, None))
    last = (fields["left.left.key"], None, None) if fields["left.left.present"] else None
    rotated = (fields["key"], (fields["left.key"], last, None), None)

    def inorder(node):
        if node is None:
            return ()
        key, left, right = node
        return inorder(left) + (key,) + inorder(right)

    before, after = inorder(original), inorder(rotated)
    assert before == triple and rotated[0] == (b if variant == "wrong_root" else c)
    assert after == {"reference": (a, b, c), "drop_left": (b, c), "wrong_root": (a, b, b)}[variant]
    holds = {name: fields[left] == (fields[right] if isinstance(right, str) else right)
             for name, left, right in RULES}
    assert all(holds.values()) == (before == after and rotated[0] == c)
    return {"input": triple, "before": before, "after": after, "root": rotated[0], "fields": fields,
            "expected": holds}


def query_offsets(logs):
    return {path: path.stat().st_size for path in logs.iterdir()}


def captured(logs, offsets):
    """Preserve submitted assertion bytes, dropping only the changing transport timeout."""
    queries = Counter()
    for path in logs.iterdir():
        payload = path.read_bytes()[offsets.get(path, 0):]
        for chunk in payload.split(b"(reset)\n")[1:]:
            match = re.search(rb"^\(set-option :timeout \d+\)\n(.*?)\n\(check-sat\)\n", chunk, re.MULTILINE | re.DOTALL)
            assert match, chunk
            queries[match[1].decode()] += 1
    return dict(sorted(queries.items()))


def expected_assertion(left, right, fields):
    number = lambda value: str(value) if value >= 0 else f"(- {-value})"
    rhs = fields[right] if isinstance(right, str) else right
    return f"(assert (not (= {number(fields[left])} {number(rhs)})))\n"


def check_case(client, logs, variant, triple, label):
    from mcp_e2e import scope

    before = query_offsets(logs)
    is_symbolic = triple is None
    body = BODIES[variant] if is_symbolic else instantiate(BODIES[variant], triple)
    work = author(client, label, body, symbolic=is_symbolic)
    ids, stored, rules = inspect(client, work)
    decoded = decode(stored, ids)
    domain = list(combinations(range(-2, 3), 3)) if is_symbolic else [triple]
    independent = [oracle(decoded, args, variant) for args in domain]
    response = client.call("verify_workspace", scope(work))
    summary = response["report"]["report"]
    successful = response["report"]["ok"]
    preview_wires = captured(logs, before)
    before_commit = query_offsets(logs)
    result = client.call("commit_workspace", scope(work), succeeds=successful)
    assert successful or result["code"] == "VerificationFailed", result
    commit_wires = captured(logs, before_commit)
    checks = summary.get("state_construction_checks", [])
    relevant = {name: row for row in checks for name, rule in rules.items() if row["rule_hash"] == rule["ruleHash"]}
    if is_symbolic:
        assert not relevant and not successful and summary["status"] == "UNSUPPORTED", summary
    else:
        assert successful == (variant == "reference") and len(relevant) == 4, response
        stored_case, = independent
        for name, left, right in RULES:
            row = relevant[name]
            valid = stored_case["expected"][name]
            assert row["status"] == ("VERIFIED" if valid else "REJECTED"), row
            assert row["implementation_hash"] == ids["rotate"] and row["struct_impl_hash"] == ids["rotated"], row
            assert row["contract_hash"] == ids["rotation_rules"] and row["component_path"] == [], row
            assert row["state"] == stored_case["fields"], row
            assert expected_assertion(left, right, stored_case["fields"]) in preview_wires, (row, preview_wires)
    assert all("checked_certificate" not in row for row in relevant.values()), relevant
    return {"phase": "symbolic" if is_symbolic else "concrete", "subject": ids, "submitted_body": body,
            "stored_body": stored, "rules": rules, "checks": relevant, "independent": independent,
            "query_inputs_and_counts": {"preview": preview_wires, "commit": commit_wires},
            "report_status": summary["status"],
            "diagnostics": response["failures"] if is_symbolic else [],
            "gate": "published" if successful else result["code"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("symbolic", "concrete"))
    for name in ("checkout", "server", "z3"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    source_names = (CASE, "draft/src/server/z3_solver.rs", "draft/src/server/state_solver.rs",
                    "draft/src/server/state_verification.rs", f"{TESTS}/mcp_e2e.py",
                    f"{TESTS}/package_certificates_target.py", f"{TESTS}/associated_operations_target.py")
    sources = {}
    for name in source_names:
        pinned = subprocess.check_output(["git", "-C", args.checkout, "show", f'{PROTOCOL["baseline"]}:{name}'])
        assert pinned == (args.checkout / name).read_bytes()
        sources[name] = sha256(pinned).hexdigest()
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only",
                                       PROTOCOL["server_source"], PROTOCOL["baseline"], "--",
                                       "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    tools = {"server": digest(args.server), "z3": digest(args.z3)}
    assert tools == {"server": SERVER_DIGEST, "z3": Z3_DIGEST}
    sys.path.insert(0, str(args.checkout / TESTS))
    from package_certificates_target import traced_z3
    from mcp_e2e import server, shutdown_suite_daemons

    with TemporaryDirectory(prefix="pob005-ordinary-") as scratch:
        path = Path(scratch)
        absent = str(path / "absent")
        with patch.dict(os.environ, {"Z3": str(args.z3), "LLMLANG_CERTIFICATE_CVC5": absent,
                                     "LLMLANG_CERTIFICATE_CARCARA": absent, "LC_ALL": "C"}):
            wrapper, logs = traced_z3(path)
            environment = {"Z3": str(wrapper)}
            try:
                with patch.dict(os.environ, environment), server(args.server, path / "daemon") as client:
                    inputs = (None,) if args.phase == "symbolic" else tuple(combinations(range(-2, 3), 3))
                    records = {variant: [check_case(client, logs, variant, triple, f"{variant.replace('_', '-')}-{index}")
                                         for index, triple in enumerate(inputs)] for variant in BODIES}
            finally:
                shutdown_suite_daemons()
    print(json.dumps({"baseline": PROTOCOL["baseline"], "tools": tools, "sources": sources,
                      "protocol_sha256": digest(PROTOCOL_PATH), "bodies_sha256": digest(BODY_PATH),
                      "concrete_protocol_sha256": digest(HERE / "concrete-protocol.json"),
                      "runner_sha256": digest(Path(__file__)), "python": platform.python_version(),
                      "kernel": [platform.system(), platform.release(), platform.machine()],
                      "records": records}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
