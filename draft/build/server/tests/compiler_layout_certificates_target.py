"""Compare current selected compiler frame proofs through ordinary HTTP MCP."""
import argparse
from base64 import b64decode
from collections import Counter
from hashlib import sha256
import json
import os
import re
from pathlib import Path

from package_certificates_target import queries_sent, traced_z3
from verification_maintained_cache import CATALOG, COMPILER, digest, scope, session, wave6_sources

STDIO = "bootstrap_scalar_stdio"
FORMAT = "llmlang-frame-offsets/v1"
WIRE = "f09036c3f46a280bbf317dca948e2f8f7bb5092946c100a02709d515fa9a6e31"
HISTORY = ("verification_runs", "verification_obligations")
NEGATIVE = ("bad", "swap")


def run(binary, work, store, mode, source):
    work.mkdir()
    wrapper, logs = traced_z3(work)
    journal = work / "journal"
    os.environ.update(Z3=str(wrapper), LLMLANG_TIMING_JOURNAL=str(journal),
                      LLMLANG_CI_CACHE_JOURNAL=str(work / "stats"))
    inventory = json.loads(CATALOG.read_bytes())["packages"]
    paths, _, _ = wave6_sources(inventory)
    paths[COMPILER] = source

    def call(name, op, **args):
        journal.write_text("")
        reply = client.call(op, args)
        (work / name).write_text(json.dumps(reply, sort_keys=True))
        (work / (name + ".events")).write_bytes(journal.read_bytes())
        print(name, reply.get("version_hash"), reply.get("cache_stats", {}).get("direct_z3_checks_started"), flush=True)
        return reply

    def inspect(name, package):
        r = call(name, "inspect_spg", package_name=package, include_record_graph=True)
        assert r["version_hash"] == inventory[package]["version"]
        assert r["imports"] == inventory[package]["imports"]
        assert digest(r["tables"]["functions"]) == inventory[package]["functions"]
        return r

    def opened(name):
        return scope(client.call("open_workspace", {"package_name": name}))

    with session(binary, work / "state", store) as (client, _):
        for package in ("builtin", "syscalls", "stdlib", STDIO, COMPILER):
            call(package, "import_package", path=str(paths[package]))
            if package == STDIO:
                inspect("stdio", package)
                call("stdioverify", "verify_workspace", **opened(package))
        before = inspect("before", COMPILER)
        if mode in NEGATIVE:
            return
        args = opened(COMPILER)
        if mode != "publish":
            for phase in ("cold", "warm"):
                call(phase, "verify_workspace", **args)
        call("commit", "commit_workspace", **args)
        after = inspect("after", COMPILER)
        for table in HISTORY:
            assert before["tables"][table].items() <= after["tables"][table].items()
    if mode != "publish":
        with session(binary, work / "state", store) as (client, _):
            call("restart", "verify_workspace", **opened(COMPILER))
            inspect("restored", COMPILER)
    print(sorted(queries_sent(logs, before["manifest"])))


def measure(work, mode, manifest):
    phases = {}
    for path in sorted(work.glob("*.events")):
        events = list(map(json.loads, path.read_text().splitlines()))
        starts = [e for e in events if e["category"] == "solver"]
        assert all(e["step"] == "Z3" for e in starts)
        checks = Counter(e["status"] for e in events if e["category"] == "certificate" and e["step"] == FORMAT)
        phases[path.stem] = dict(direct=sum(e.get("count", 1) for e in starts),
                                 passed=checks["passed"], refused=checks["failed"],
                                 solver_ns=sum(e["elapsed_ns"] for e in starts))
    logs = work / "solver-input"
    requests = sum(path.read_bytes().count(b"(check-sat)") for path in logs.iterdir())
    assert requests == sum(r["direct"] for r in phases.values())
    inputs = [wire for log in logs.iterdir() for wire in re.findall(
        rb"^\(set-option :timeout \d+\)\n(.*?)\n\(check-sat\)\n",
        log.read_bytes(), re.MULTILINE | re.DOTALL)]
    assert [len(wire) for wire in inputs] == [1271] * requests
    assert queries_sent(logs, manifest) == ({WIRE} if requests else set())
    assert requests == phases[COMPILER]["direct"] == int(mode != "current")
    assert phases[COMPILER]["passed"] == int(mode == "current")
    assert phases[COMPILER]["refused"] == int(mode == "bad")
    return {k: v for k, v in phases.items() if k in (STDIO, "stdioverify", COMPILER, "cold", "warm", "commit", "restart")}


def read(work, name):
    return json.loads((work / name).read_bytes())


def identity(data):
    return digest({k: v for k, v in data["tables"].items() if k not in HISTORY})


def compare(root):
    baseline = read(root / "previous-file", "before")
    published = read(root / "publish-sqlite", "after")
    pins = json.loads((Path(__file__).parent / "fixtures/compiler_publication.json").read_bytes())["rows"]
    result = dict(version=baseline["version_hash"], imports=baseline["imports"], wire=WIRE,
                  identities=identity(baseline), wire_bytes=1053, format=FORMAT, stores={})
    result["prior_runs"] = baseline["tables"]["verification_runs"]
    result["layout_obligation"], = [v for k, v in published["tables"]["verification_obligations"].items()
                                     if k not in baseline["tables"]["verification_obligations"]]
    assert len(pins) == len(baseline["tables"]["functions"]) == 35
    assert {p["implementation"] for p in pins.values()} == baseline["tables"]["functions"].keys()
    for store in ("sqlite", "file"):
        arms = result["stores"][store] = {}
        modes = ("publish", "previous", "current") + NEGATIVE
        for mode in modes:
            work = root / f"{mode}-{store}"
            stdio = read(work, "stdio")
            assert read(work, "stdioverify")["report"]["report"]["status"] == "ASSUMPTIONS_RECORDED"
            assert {r["status"] for r in stdio["tables"]["verification_runs"].values()} == {"PROVED_UNDER_ASSUMPTION"}
            before = read(work, "before")
            assert identity(before) == result["identities"]
            assert before["version_hash"] == result["version"] and before["imports"] == result["imports"]
            arm = arms[mode] = dict(phases=measure(work, mode, before["manifest"]))
            for k in HISTORY:
                assert baseline["tables"][k].items() <= before["tables"][k].items()
                if mode in ("previous", "publish"):
                    assert before["tables"][k] == baseline["tables"][k]
                elif mode == "current":
                    assert before["tables"][k] == published["tables"][k]
            if mode in NEGATIVE:
                assert before["tables"]["verification_obligations"] == published["tables"]["verification_obligations"]
                original = published["tables"]["verification_runs"]
                changed = before["tables"]["verification_runs"]
                assert original.keys() == changed.keys()
                key, = [k for k in changed if original[k] != changed[k]]
                assert key == result["stores"]["sqlite"]["publish"]["run"]
                assert dict(changed[key], certificate=None) == dict(original[key], certificate=None)
                continue
            after = read(work, "after")
            assert identity(after) == result["identities"]
            assert read(work, "commit")["version_hash"] == result["version"]
            for k in HISTORY:
                assert before["tables"][k].items() <= after["tables"][k].items()
                arm[k] = [len(before["tables"][k]), len(after["tables"][k])]
            if mode == "publish":
                rows = after["tables"]["verification_runs"]
                key, = [k for k, r in rows.items() if "certificate" in r]
                run = rows[key]
                assert run["status"] == "VERIFIED" and run["certificate"]["format"] == FORMAT
                payload = b64decode(run["certificate"]["payload"], validate=True)
                assert len(payload) == 578
                assert [int.from_bytes(payload[i:i+2], "little") for i in range(64, 578, 2)] == list(range(4, 1285, 5))
                obligation = run["obligationHash"]
                assert after["tables"]["verification_obligations"].keys() - before["tables"]["verification_obligations"].keys() == {obligation}
                assert after["tables"]["verification_obligations"][obligation]["callerImplHash"] == pins["layout"]["implementation"]
                arm.update(run=key, issuer=run["toolchainDigest"])
                for field, value in dict(obligation=obligation, proof_key=payload[:64].decode(),
                                         payload=sha256(payload).hexdigest(), size=len(payload)).items():
                    assert result.setdefault(field, value) == value
                continue
            restored = read(work, "restored")
            assert identity(restored) == result["identities"]
            for k in HISTORY:
                assert after["tables"][k].items() <= restored["tables"][k].items()
            if mode == "current":
                assert arm["verification_obligations"] == [63, 63]
                assert arm["verification_runs"] == [10, 19]
            for phase in ("cold", "warm", "restart"):
                r = read(work, phase)
                history = r["cache_stats"]["verification_runs"]
                assert history["package_rows"] == history["certificates_rechecked"] == (2 if mode == "current" else 1)
                assert not history["local_rows"]
                report = r["report"]["report"]
                assert r["report"]["ok"] and report["status"] == "PARTIALLY_VERIFIED"
                projection = digest(r["publication_projection"])
                assert result.setdefault("projection", projection) == projection
                body, caller, layout = report["sequence_checks"]
                assert [c["kind"] for c in (body, caller, layout)] == ["body_conformance", "call_refinement", "checked_frame_layout"]
                assert body["status"] == caller["status"] == "VERIFIED"
                assert body["implementation_hash"] == caller["implementation_hash"]
                assert caller["caller_impl_hash"] == pins["project_helper"]["implementation"]
                append = dict(query=body["history_query_digest"], rule=body["rule_hash"],
                              implementation=body["implementation_hash"], contract=body["contract_hash"],
                              receipt=body["verification_run_reuse"], bytes=len(b64decode(body["checked_certificate"]["payload"])))
                assert append["receipt"]["provider"] == "stdlib" and append["receipt"]["certificate_rechecked"]
                assert result.setdefault("append", append) == append
                checked = {k: layout[k] for k in ("implementation_hash", "body_hash", "contract_hash", "providers", "kind", "status")}
                assert result.setdefault("job", checked) == checked and layout["status"] == "VERIFIED"
                assert [p["callee_impl_hash"] for p in checked["providers"]] == [pins[k]["implementation"] for k in ("stride", "signed_read")]
                assert not layout["solver_check"]
                if mode == "previous":
                    assert "checked_certificate" not in layout
                else:
                    hit = layout["verification_run_reuse"]
                    assert hit["source"] == "package" and hit["certificate_rechecked"] and hit["solver_check_avoided"]
                    assert hit["run_id"] == result["stores"]["sqlite"]["publish"]["run"]
                    assert hit["obligation_hash"] == result["obligation"]
                    assert layout["history_query_digest"] == result["proof_key"]
                    assert layout["certificate_evidence"]["wire_digest"] == WIRE
                    assert layout["checked_certificate"] == published["tables"]["verification_runs"][hit["run_id"]]["certificate"]
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("previous", "publish", "current", "compare", *NEGATIVE))
    parser.add_argument("root", type=Path)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--store", choices=("file", "sqlite"))
    parser.add_argument("--source", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    if args.mode == "compare":
        compare(args.root.resolve())
    else:
        run(args.binary.resolve(), args.root.resolve() / f"{args.mode}-{args.store}",
            args.store, args.mode, args.source.resolve())
