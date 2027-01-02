"""Trace the maintained iterator-zip claim to its exact Boolean proof certificate."""

import argparse
from base64 import b64decode
from hashlib import file_digest, sha256
from itertools import product
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BODY_FILE = HERE / "bodies.json"
BODIES = {name: row["canonicalBody"] for name, row in json.loads(BODY_FILE.read_bytes()).items()}
TESTS = "draft/build/server/tests"
PROFILE = "2.5.8.1.1"
FORMAT = "llmlang-bool-enumeration/v1"
PREDICATE = "pairs_in_order(left, right)"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
ORDER = ("reference", "right_first", "missing_pair")


def sha_path(path):
    with path.open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def key(manifest, wire):
    parts = [FORMAT, manifest["language_version"], manifest["language_component_registry_digest"], wire]
    return sha256(json.dumps(parts, separators=(",", ":")).encode()).hexdigest()


def tokenize(wire):
    return re.findall(r'\(|\)|[^\s()]+', wire)


def independent_parser(wire):
    tokens = iter(tokenize(wire))

    def record():
        fields = []
        for tok in tokens:
            if tok == ")":
                return fields
            fields.append(record() if tok == "(" else tok)
        raise ValueError("unclosed expression")

    declarations = []
    assertions = []
    for first in tokens:
        assert first == "("
        form = record()
        if form[:1] == ["declare-const"]:
            _, name, sort = form
            assert sort == "Bool" and name not in declarations and not assertions
            declarations.append(name)
        else:
            assert form[:1] == ["assert"] and len(form) == 2
            assertions.append(form[1])
    assert declarations == ["left_yields", "right_yields"]
    return declarations, assertions


def formula(term, bindings):
    if isinstance(term, str):
        if term in ("true", "false"):
            return term == "true"
        return bindings[term]
    op, *args = term
    values = [formula(arg, bindings) for arg in args]
    if op == "not":
        value, = values
        return not value
    if op == "or":
        return any(values)
    if op == "and":
        return all(values)
    if op == "=":
        left, right = values
        return left == right
    raise ValueError(f"unsupported independently checked operation: {op}")


def finite_trace(body, wire):
    declarations, assertions = independent_parser(wire)
    matches = re.findall(r"for ([ab]) in &mut (left|right)", body)
    assert len(matches) == 2 and {name for name, _ in matches} == {"a", "b"}
    assert {receiver for _, receiver in matches} == {"left", "right"}
    pair = re.search(r"return Some\(\(([ab]), ([ab])\)\);", body)
    if not pair:
        assert "return None; }" in body
    cases = []
    # The wire declares left first. Its least significant valuation bit is left.
    for right, left in product((False, True), repeat=2):
        events = {"left": left, "right": right}
        readers = []
        observed_pair = None
        bound = {}
        for item, side in matches:
            readers.append(side)
            if not events[side]:
                break
            bound[item] = side
        else:
            if pair:
                observed_pair = [bound[name] for name in pair.groups()]
        expected_reads = ["left", "right"] if left else ["left"]
        expected_pair = ["left", "right"] if left and right else None
        source_violation = (readers, observed_pair) != (expected_reads, expected_pair)
        valuation = dict(zip(declarations, [left, right], strict=True))
        terms = [formula(assertion, valuation) for assertion in assertions]
        assert source_violation == all(terms), (valuation, terms, readers, observed_pair)
        cases.append({"assignment": valuation, "actual_pulls": readers, "actual_pair": observed_pair,
                      "expected_pulls": expected_reads, "expected_pair": expected_pair,
                      "assertions": terms, "violation": source_violation})
    return cases


def detached_check(manifest, wire, payload):
    names, assertions = independent_parser(wire)
    if not assertions or len(payload) != 64 + (1 << len(names)):
        return False
    if payload[:64] != key(manifest, wire).encode():
        return False
    for valuation, witness in enumerate(payload[64:]):
        bindings = {name: bool(valuation & (1 << i)) for i, name in enumerate(names)}
        if witness >= len(assertions) or formula(assertions[witness], bindings):
            return False
    return True


def streams(logs, offsets):
    for path in logs.iterdir():
        read = path.read_bytes()[offsets.get(path, 0):]
        for body in read.split(b"(reset)\n")[1:]:
            match = re.search(rb"^\(set-option :timeout \d+\)\n(.*?)\n\(check-sat\)\n",
                              body, re.MULTILINE | re.DOTALL)
            if match is not None:
                yield match[1].decode()


def author(client, label):
    from mcp_e2e import apply_request, scope
    from stdlib_io_packages import iter_declarations, next_declarations, zip_declarations

    workspace = client.call("create_package", {"name": "stdlib", "language_version": PROFILE})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                         label.replace("_", "-"), [
        {"op": "set_version", "version": label.replace("_", "-"), "expected_version": None},
        *next_declarations(), *iter_declarations(), *zip_declarations(BODIES[label]),
    ]))
    return scope(edited), edited["identities"]["zip"]


def capture_role(result, implementation):
    checks = [row for row in result["report"]["report"]["sequence_checks"]
              if row["predicate"] == PREDICATE and row["implementation_hash"] == implementation]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}
    body = next(row for row in checks if row["kind"] == "body_conformance")
    return body, [{key: value for key, value in row.items() if key not in ("solver", "verification_run_reuse")}
                  for row in sorted(checks, key=lambda item: item["kind"])]


def run_probe(client, state, logs, label):
    from mcp_e2e import read_object

    request, implementation = author(client, label)
    workspace = request["workspace_id"]
    stored = client.call("inspect_spg", {"workspace_id": workspace})["tables"]["functions"][implementation]
    body_source = stored["canonicalBody"]
    assert body_source == BODIES[label]
    state_json = json.loads((state / "state.json").read_bytes())
    manifest = state_json["workspaces"][workspace]["program"]["manifest"]
    offsets = {path: path.stat().st_size for path in logs.iterdir()}
    checked = client.call("verify_workspace", request)
    body, roles = capture_role(checked, implementation)
    assert body["solver_check"]
    assertion_wire, = {wire for wire in streams(logs, offsets) if key(manifest, wire) == body["history_query_digest"]}
    finite = finite_trace(body_source, assertion_wire)
    count = {"reference": 0, "right_first": 4, "missing_pair": 1}[label]
    assert sum(row["violation"] for row in finite) == count
    positive = label == "reference"
    assert body["status"] == ("VERIFIED" if positive else "UNKNOWN")
    assert ("checked_certificate" in body) == positive
    assert checked["report"]["ok"] == positive
    rows = []
    for run_id in checked["run_ids"]:
        uri = f"llmlang://workspace/{workspace}/object"
        run = read_object(client, f"{uri}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{uri}/verification_obligations/{run['obligation_hash']}")["row"]
        if obligation.get("caller_impl_hash") == implementation:
            rows.append({"status": run["status"], "obligation": obligation, "certificate": run.get("certificate")})
    assert any(row["obligation"]["kind"] == "body_conformance" for row in rows)
    if positive:
        certificate = body["checked_certificate"]
        assert any(row["certificate"] == certificate for row in rows)
    result = client.call("commit_workspace", request, succeeds=positive)
    if not positive:
        assert result["code"] == "VerificationFailed"
        assert body["reason"] == "a verification condition has a countermodel"
    return {"source": body_source, "implementation": implementation, "roles": roles, "wire": assertion_wire,
            "grounded": finite, "runs": sorted(rows, key=lambda row: row["obligation"]["kind"]),
            "history_key": body["history_query_digest"],
            "publication": "published" if positive else result["code"]}, manifest, result


def cold_recheck(client, package, expected):
    from mcp_e2e import published_verification_runs, scope

    imported = client.call("import_package", {"path": package})
    opened = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
    checked = client.call("verify_workspace", scope(opened))
    body, _ = capture_role(checked, expected["implementation"])
    certificate, = [row["checked_certificate"] for row in expected["roles"] if row["kind"] == "body_conformance"]
    assert checked["report"]["ok"] and body["status"] == "VERIFIED" and not body["solver_check"]
    observed = body["verification_run_reuse"]
    assert observed["source"] == "package" and observed["certificate_rechecked"] and observed["solver_check_avoided"]
    matches = [(row, ob) for row, ob in published_verification_runs(package)
               if row["runId"] == observed["run_id"] and ob["obligationHash"] == observed["obligation_hash"]]
    match, = matches
    assert match[0]["certificate"] == certificate and body["checked_certificate"] == certificate
    return {"source": observed["source"], "certificate_rechecked": observed["certificate_rechecked"],
            "solver_check_avoided": observed["solver_check_avoided"], "status": body["status"],
            "payload": certificate["payload"], "current_implementation": expected["implementation"]}


def check_controls(manifests, probes):
    correct = probes["reference"]
    wire, manifest = correct["wire"], manifests["reference"]
    c, = [row["checked_certificate"] for row in correct["roles"] if row["kind"] == "body_conformance"]
    assert c["format"] == FORMAT
    payload = b64decode(c["payload"], validate=True)
    assert detached_check(manifest, wire, payload) and payload[64:] == bytes([0] * 4)
    without_assertion = wire.split("(assert", 1)[0]
    controls = {
        "short_payload": (manifest, wire, payload[:-1]),
        "out_of_range": (manifest, wire, payload[:-1] + b"\xff"),
        "wrong_key": (manifest, wire, b"0" * 64 + payload[64:]),
        "withheld_assertion": (manifest, without_assertion, key(manifest, without_assertion).encode() + payload[64:]),
    }
    for name in ("right_first", "missing_pair"):
        target = probes[name]["wire"]
        context = manifests[name]
        controls[name + "_renewed_key"] = (context, target, key(context, target).encode() + payload[64:])
    outcomes = {name: detached_check(*args) for name, args in controls.items()}
    assert not any(outcomes.values())
    return {"proof_format": FORMAT, "key": payload[:64].decode(), "ordered_witness_indices": list(payload[64:]),
            "offline_admission_controls": outcomes}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    root = args.checkout.resolve()
    assert sha_path(args.server) == SERVER_SHA
    paths = (f"{TESTS}/package_certificates_target.py", f"{TESTS}/owned_iterator_zip.py",
             f"{TESTS}/mcp_e2e.py", "draft/build/server/stdlib_io_packages.py",
             "draft/src/server/boolean_certificates.rs", "draft/src/server/sequence_proof.rs")
    pins = {}
    for path in paths:
        frozen = subprocess.check_output(["git", "-C", root, "show", f'{PLAN["baseline"]}:{path}'])
        assert frozen == (root / path).read_bytes()
        pins[path] = sha256(frozen).hexdigest()
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, PLAN["baseline"],
                                        "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    sys.path.insert(0, str(root / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons
    from package_certificates_target import traced_z3
    from stdlib_io_packages import ZIP_BODY

    assert ZIP_BODY == BODIES["reference"]
    tool_z3 = sha_path(Path(os.environ["Z3"]))
    probes, manifests = {}, {}
    with TemporaryDirectory(prefix="llmlang-zip-cert-") as temporary:
        scratch = Path(temporary)
        wrapper, logs = traced_z3(scratch)
        state = scratch / "authored"
        try:
            with patch.dict(os.environ, Z3=str(wrapper)):
                with server(args.server.resolve(), state, state_store="json") as client:
                    for label in ORDER:
                        probe, manifest, publication = run_probe(client, state, logs, label)
                        probes[label] = probe
                        manifests[label] = {key: manifest[key] for key in
                                            ("language_version", "language_component_registry_digest")}
                        if label == "reference":
                            package = publication["package_path"]
                with server(args.server.resolve(), scratch / "cold", state_store="json") as client:
                    cold = cold_recheck(client, package, probes["reference"])
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": PLAN["baseline"], "pinned_sources": pins,
                      "server_sha256": SERVER_SHA, "z3_sha256": tool_z3, "manifests": manifests,
                      "protocol_sha256": sha_path(HERE / "protocol.json"), "runner_sha256": sha_path(Path(__file__)),
                      "bodies_sha256": sha_path(BODY_FILE), "ordinary": probes, "cold": cold,
                      "independent": check_controls(manifests, probes)}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
