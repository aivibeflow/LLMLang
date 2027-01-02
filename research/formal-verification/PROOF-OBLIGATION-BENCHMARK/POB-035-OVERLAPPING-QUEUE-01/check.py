"""Collect ordinary POB-035 proof, publication and native scalar evidence."""

import argparse
import ctypes
from hashlib import file_digest, sha256
from itertools import permutations, product
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL_PATH = HERE / "protocol.json"
PROTOCOL = json.loads(PROTOCOL_PATH.read_bytes())
BODY_PATH = HERE / "bodies.json"
BODIES = {name: row["canonicalBody"] for name, row in json.loads(BODY_PATH.read_bytes()).items()}
SUITE = "draft/build/server/tests"
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
NAMES = ("atomic", "enq_inv", "enq_ret", "deq_inv", "deq_ret")
SIGNATURE = "(" + ", ".join(f"{name}: I64" for name in NAMES) + ") -> I64"
SCHEDULES = tuple("".join(points) for points in permutations("EeDd")
                  if points.index("E") < points.index("e") and points.index("D") < points.index("d"))
GOALS = {
    "o1": "(enq_inv < deq_ret and (result == 2 or result == 3)) or "
          "(deq_inv < enq_ret and (result == 0 or result == 1))",
    "o2": "(enq_inv < deq_ret and (result == 1 or result == 3)) or "
          "(deq_inv < enq_ret and (result == 0 or result == 2))",
}
PINS = {"server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
        "boogie": "d5c8bb87daac2646d29af778b689841838f657c6880b56dd0b79cc28265bdd82",
        "z3": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c"}


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def args_for(atomic, schedule):
    return atomic, *(schedule.index(event) for event in "EeDd")


def payload(variant, atomic, h):
    """Specify the intended candidate observation, separately from its history legality."""
    first = h.index("e") < h.index("d")
    if variant == "alternative" and atomic:
        first = h.index("E") < h.index("D")
    reply = int(atomic and first and variant != "mutation")
    return 2 * (not first if variant == "reversed_proposal" else first) + reply


def legal_orders(schedule):
    """Build real-time edges and replay each admissible order on an ordinary FIFO list."""
    intervals = {event: (schedule.index(event), schedule.index(event.lower())) for event in "ED"}
    precedence = {(a, b) for a, (_, done) in intervals.items() for b, (begin, _) in intervals.items() if done < begin}
    allowed = {}
    for sequence in permutations("ED"):
        if any(sequence.index(a) > sequence.index(b) for a, b in precedence):
            continue
        queue = []
        reply = None
        for event in sequence:
            if event == "E":
                queue.append(1)
            elif queue:
                reply = queue.pop(0)
        allowed["".join(sequence)] = reply
    return allowed


def observe(packed, atomic, schedule):
    assert 0 <= packed <= 3
    order = "ED" if packed >= 2 else "DE"
    reply = 1 if packed % 2 else None
    allowed = legal_orders(schedule)
    return {"input": args_for(atomic, schedule), "history": schedule, "admitted": bool(atomic),
            "tag": packed, "proposal": order, "reply": reply, "legal": allowed,
            "o1": order in allowed, "o2": reply in allowed.values(),
            "proposal_explains_reply": order in allowed and allowed[order] == reply}


def expectation(composed):
    """Compare the independent relation with the exact archived roster and source variant labels."""
    expected = {name: [observe(payload(name, atomic, h), atomic, h) for atomic, h in product((0, 1), SCHEDULES)]
                for name in BODIES}
    for variant in ("reference", "alternative", "mutation"):
        archived = {(atomic, h): (eligible, o1, o2) for (atomic, h), eligible, o1, o2 in composed["linear_history"](variant)}
        for row in expected[variant]:
            flag = row["admitted"]
            assert (flag, row["o1"], row["o2"]) == archived[flag, row["history"]]
    assert len(SCHEDULES) == 6
    return expected


def rules_for(roles):
    if not roles:
        return []
    domain = " or ".join("(" + " and ".join(f"{name} == {value}" for name, value in
                                           zip(NAMES[1:], args_for(1, h)[1:], strict=True)) + ")" for h in SCHEDULES)
    return [{"kind": "requires", "predicate": "atomic == 1"}, {"kind": "requires", "predicate": domain},
            *({"kind": "ensures", "predicate": GOALS[role]} for role in roles)]


def author(client, name, subjects, roles, *, export=False):
    """Author only normal package, binding, contract and export requests."""
    from mcp_e2e import apply_request, local

    workspace = client.call("create_package", {"name": "pob035_" + name, "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "put_contract", "id": "claim", "rules": rules_for(roles)}]
    for variant in subjects:
        interface = variant + "_api"
        operations.extend([
            {"op": "put_function", "id": variant, "signature": SIGNATURE,
             "canonical_body": BODIES[variant], "provided_contract": local("claim")},
            {"op": "put_interface", "id": interface, "name": variant, "public_contract": local("claim")},
            {"op": "bind", "interface": local(interface), "implementation": local(variant), "expected_implementation": None},
        ])
        if export:
            operations.append({"op": "put_export", "interface": local(interface),
                               "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob035_" + variant}})
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "queue-history", operations))


def inspect(client, work, subjects, roles):
    """Resolve exact body and provided/public contract from the selected SPG."""
    ids = work["identities"]
    tables = client.call("inspect_spg", {"workspace_id": work["workspace_id"]})["tables"]
    selected = {}
    for name in subjects:
        function = tables["functions"][ids[name]]
        interface = tables["interfaces"][ids[name + "_api"]]
        binding, = [row for row in tables["bindings"].values() if row["interfaceHash"] == ids[name + "_api"]]
        assert function["canonicalBody"] == BODIES[name]
        assert function["providedContractHash"] == interface["publicContractHash"] == ids["claim"]
        assert binding["implHash"] == ids[name]
        actual = sorted((rule["kind"], rule["predicate"]["expression"]) for rule in tables["contract_rules"].values()
                        if rule["contractHash"] == ids["claim"])
        assert actual == sorted((rule["kind"], rule["predicate"]) for rule in rules_for(roles))
        selected[name] = {"implementation": ids[name], "interface": ids[name + "_api"], "contract": ids["claim"],
                          "body": function["canonicalBody"], "clauses": actual}
    return selected


def proof(client, scratch, expected):
    """Follow the exact ordinary conformance, refinement and required commit routes."""
    from mcp_e2e import read_object, scope

    results = {}
    for name in BODIES:
        results[name] = {}
        for roles in (("o1",), ("o2",), ("o1", "o2")):
            label = "_".join(roles)
            work = author(client, name + "_" + label, (name,), roles)
            subject = inspect(client, work, (name,), roles)[name]
            request = scope(work)
            response = client.call("verify_workspace", request)
            report = response["report"]["report"]
            bad = [row for row in expected[name] if row["admitted"] and not all(row[role] for role in roles)]
            assert response["report"]["ok"] == (not bad), report
            assert report["status"] == ("REJECTED" if bad else "VERIFIED"), report
            check, = report["checks"]
            assert check["refinement"] == "verified" and check["body"] == ("error" if bad else "verified"), check
            runs = {}
            workspace_uri = f"llmlang://workspace/{request['workspace_id']}/object"
            for run_id in response["run_ids"]:
                saved = read_object(client, f"{workspace_uri}/verification_runs/{run_id}")["row"]
                obligation = read_object(client, f"{workspace_uri}/verification_obligations/{saved['obligation_hash']}")["row"]
                runs[obligation["kind"]] = {"obligation": obligation, "status": saved["status"]}
            assert {role: row["status"] for role, row in runs.items()} == {
                "public_refinement": "VERIFIED", "body_conformance": "REJECTED" if bad else "VERIFIED"
            }, runs
            wire = scratch / (report["boogie_source_sha256"] + ".bpl")
            assert digest(wire) == report["boogie_source_sha256"]
            result = client.call("commit_workspace", scope(work), succeeds=not bad)
            gate = result["code"] if bad else "published"
            assert gate == ("VerificationFailed" if bad else "published")
            raw_witnesses = [row for row in check.get("body_counterexamples", []) if row["status"] == "confirmed-source"]
            if bad:
                assert raw_witnesses, check
            for witness in raw_witnesses:
                supplied = tuple(witness["arguments"][key] for key in NAMES)
                chosen, = [row for row in bad if row["input"] == supplied]
                assert witness["observed_outcome"]["value"] == chosen["tag"]
            results[name][label] = {"subject": subject, "report": report, "selected_runs": runs, "gate": gate}
    return results


def native(client, expected):
    """Observe scalar returns through the separately published native ABI."""
    from mcp_e2e import scope

    work = author(client, "native", tuple(BODIES), (), export=True)
    subjects = inspect(client, work, BODIES, ())
    response = client.call("verify_workspace", scope(work))
    assert response["report"]["report"]["status"] == "NO_OBLIGATIONS"
    published = client.call("commit_workspace", scope(work))
    modes = {}
    for mode, optimized in (("O0", False), ("O3", True)):
        built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                              "artifact_kind": "c_shared", "optimize": optimized})
        assert built["verification_status"] == "unchecked"
        artifact = Path(built["artifact"])
        calls = {}
        try:
            library = ctypes.CDLL(str(artifact))
            for name in BODIES:
                routine = getattr(library, "llmlang_c_pob035_" + name)
                routine.argtypes, routine.restype = (ctypes.c_int64,) * 5, ctypes.c_int64
                rows = [observe(routine(*row["input"]), row["admitted"], row["history"]) for row in expected[name]]
                assert rows == expected[name]
                calls[name] = rows
            modes[mode] = {"verification_status": built["verification_status"], "elf_sha256": digest(artifact),
                           "elf_bytes": artifact.stat().st_size, "header_sha256": digest(Path(built["header"])),
                           "rows": calls}
        finally:
            artifact.unlink()
    return {"subjects": subjects, "verification_status": "NO_OBLIGATIONS", "modes": modes}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "boogie", "z3", "wire"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve())
    args = parser.parse_args()
    root = args.checkout
    paths = (CAPTURE, f"{BENCH}/cases/POB-035.json", f"{BENCH}/composed_oracles.py",
             f"{SUITE}/mcp_e2e.py", f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py")
    sources = {}
    for path in paths:
        pinned = subprocess.check_output(["git", "-C", root, "show", f'{PROTOCOL["baseline"]}:{path}'])
        assert pinned == (root / path).read_bytes()
        sources[path] = sha256(pinned).hexdigest()
    tools = {name: digest(getattr(args, name)) for name in PINS}
    assert tools == PINS, tools
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only", PROTOCOL["source_server"],
                                       PROTOCOL["baseline"], "--", "draft/src/server", "draft/src/library",
                                       "draft/build/server/Cargo.lock"])
    sys.path.insert(0, str(root / SUITE))
    from mcp_e2e import server, shutdown_suite_daemons

    expected = expectation(runpy.run_path(str(root / BENCH / "composed_oracles.py")))
    args.wire.mkdir()
    env = {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie),
           "LLMLANG_BPL_CAPTURE": str(args.wire), "Z3": str(args.z3), "LC_ALL": "C"}
    with TemporaryDirectory(prefix="llmlang-pob035-") as scratch:
        try:
            with patch.dict(os.environ, env), server(args.server, Path(scratch) / "catalog") as client:
                proofs = proof(client, args.wire, expected)
                builds = native(client, expected)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": PROTOCOL["baseline"], "tools": tools, "sources": sources,
                      "python": platform.python_version(), "system": [platform.release(), platform.machine()],
                      "protocol_sha256": digest(PROTOCOL_PATH), "bodies_sha256": digest(BODY_PATH),
                      "runner_sha256": digest(Path(__file__)), "expected": expected, "proofs": proofs,
                      "plain_native": builds, "wires": sorted(path.name for path in args.wire.iterdir())},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
