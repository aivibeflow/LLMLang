"""Exercise exact verification-run reuse through a fresh MCP daemon."""

import argparse
import base64
import hashlib
import json
import os
import re
import shlex
import shutil
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from byte_prefix_target import APPEND_BYTE_SIGNATURE, BODY, author
from mcp_e2e import (
    DRAFT, apply_request, local, published_verification_runs, read_object,
    scope, server, shutdown_suite_daemons, stop_suite_daemon,
)

FORMAT = "llmlang-bool-enumeration/v1"
STATS = {"package_rows": 0, "local_rows": 0, "certificates_rechecked": 0, "solver_checks_avoided": 0}


def history_counts(reply):
    return {key: reply["cache_stats"]["verification_runs"][key] for key in STATS}



def traced_z3(root):
    binary = shutil.which(os.environ.get("Z3", "z3"))
    assert binary, "Z3 is required"
    logs = root / "solver-input"
    logs.mkdir()
    wrapper = root / "z3"
    wrapper.write_text(
        "#!/bin/sh\n"
        'if [ "$*" = "-in -smt2" ]; then\n'
        f'    tee {shlex.quote(str(logs))}/$$ | {shlex.quote(binary)} "$@"\n'
        "else\n"
        f'    exec {shlex.quote(binary)} "$@"\n'
        "fi\n"
    )
    wrapper.chmod(0o700)
    return wrapper, logs


def queries_sent(logs, manifest):
    digests = set()
    for log in logs.iterdir():
        for script in log.read_bytes().split(b"(reset)\n")[1:]:
            match = re.search(rb"^\(set-option :timeout \d+\)\n(.*?)\n\(check-sat\)\n",
                              script, re.MULTILINE | re.DOTALL)
            if match is None:
                continue
            wire = match[1]
            # Match the bytes hashed by the native checker, including the
            # query's original trailing newline if there is one.
            key = [FORMAT, manifest["language_version"],
                   manifest["language_component_registry_digest"], wire.decode()]
            digests.add(hashlib.sha256(json.dumps(key, separators=(",", ":")).encode()).hexdigest())
    return digests


def import_stdlib(client):
    packages = DRAFT / "packages"
    for name in ("builtin", "syscalls", "darwin_io", "stdlib"):
        latest = client.call("import_package", {"path": str(packages / name)})
        assert latest["verification_status"] == "unchecked"
    return client.call("open_workspace", {"snapshot_id": latest["snapshot_id"]})


def body_check(result, implementation=None):
    matches = [row for row in result["report"]["report"]["sequence_checks"]
               if row["kind"] == "body_conformance"
               and (implementation is None or row["implementation_hash"] == implementation)]
    check, = matches
    return check


def trace_intent(intent):
    # Only these isolated daemon lifetimes have a single known purpose.
    enabled = "LLMLANG_CI_CACHE_JOURNAL" in os.environ and os.getenv("LLMLANG_CI_CACHE_TRACE") != "0"
    return patch.dict(os.environ, {"LLMLANG_CI_CACHE_TRACE": intent} if enabled else {})


def check_shipped_certificates(executable, root):
    root.mkdir()
    wrapper, logs = traced_z3(root)
    archived = {
        run["runId"]: (run, obligation)
        for run, obligation in published_verification_runs(DRAFT / "packages" / "stdlib")
        if run.get("certificate", {}).get("format") == FORMAT
    }
    assert len(archived) == 2, archived
    query_keys = {base64.b64decode(run["certificate"]["payload"])[:64].decode()
                  for run, _ in archived.values()}
    state = root / "imported"
    with patch.dict(os.environ, Z3=str(wrapper)):
        with trace_intent("cold"), server(executable, state, state_store="json") as client:
            workspace = import_stdlib(client)
            assert not (state / "proof-cache").exists() and not (state / "run-provenance").exists()
            seed = json.loads((state / "state.json").read_text())
            result = client.call("verify_workspace", scope(workspace))
            assert result["report"]["ok"], result["failures"]
            checks = result["report"]["report"]["sequence_checks"]
            hits = [row for row in checks if "verification_run_reuse" in row]
            assert {row["verification_run_reuse"]["run_id"] for row in hits} == archived.keys(), hits
            for check in hits:
                evidence = check["verification_run_reuse"]
                run, obligation = archived[evidence["run_id"]]
                assert evidence == {"run_id": run["runId"], "obligation_hash": run["obligationHash"],
                                    "source": "package", "certificate_rechecked": True,
                                    "solver_check_avoided": True}, evidence
                assert check["implementation_hash"] == obligation["callerImplHash"]
                assert check["checked_certificate"] == run["certificate"]
                assert check["solver_check"] is False
            assert any(row["solver_check"] for row in checks), checks
            assert history_counts(result) == {
                **STATS, "package_rows": 2, "certificates_rechecked": 2, "solver_checks_avoided": 2,
            }
            stats = result["cache_stats"]
            assert stats["verification_runs"]["package_solver_checks_avoided"] == 2, stats
            assert stats["verification_runs"]["lookups"]["hits"] == 2, stats
            assert stats["verification_runs"]["lookups"]["misses"] > 0, stats
            assert stats["direct_z3_checks_started"] >= 18, stats
            manifest = seed["workspaces"][workspace["workspace_id"]]["program"]["manifest"]
            observed = queries_sent(logs, manifest)
            assert observed and query_keys.isdisjoint(observed), observed
            print(f"stdlib cold: {len(hits)} package hits, "
                  f"{sum(row['solver_check'] for row in checks)} sequence solver checks")

        stop_suite_daemon(state)
        for log in logs.iterdir():
            log.unlink()
        # Alter only the certificate bytes in a disposable workspace image.
        # Keeping the run IDs and obligation rows exercises the checker.
        rows = seed["workspaces"][workspace["workspace_id"]]["program"]["tables"]["verification_runs"]
        corrupt, foreign = (rows[key]["certificate"] for key in archived)
        original = corrupt["payload"]
        raw = base64.b64decode(original)
        corrupt["payload"] = base64.b64encode(raw[:-1] + b"\xff").decode()
        foreign["payload"] = original
        damaged = root / "damaged"
        damaged.mkdir(mode=0o700)
        (damaged / "state.json").write_text(json.dumps(seed))
        with trace_intent("negative"), server(executable, damaged, state_store="json") as client:
            result = client.call("verify_workspace", scope(workspace))
            assert result["report"]["ok"] and history_counts(result) == STATS
            damaged_queries = queries_sent(logs, manifest)
            assert query_keys <= damaged_queries, "both exact queries must reach Z3"
            print(f"stdlib distinct check-sat wires: cold={len(observed)}, damaged={len(damaged_queries)}, "
                  f"shared={len(observed & damaged_queries)}")


def author_compound_scan(client, name):
    # Both exact unit-step scans now have portable proofs. This valid
    # compound subscript is outside the atomic byte-read schema.
    return author(client, name, "1",
                  "(bytes: ByteSlice, needle: U8) -> Option<Usize>",
                  """{
        let mut index: Usize = 0;
        let length = slice::len(bytes);
        while index < length {
            if bytes[index + 0] == needle { return Some(index); }
            index = index + 1;
        }
        None
    }""", [{"kind": "ensures", "predicate": "first_byte(bytes, needle)"}])


def author_unprovenanced(client, name):
    # The quantified scan now issues a portable certificate. Use the
    # shipped array load for the independent local-verdict controls.
    from unified_libm_lanes import lane_ops
    from unified_size_spelling_e2e import apply, create
    contracts, ops = lane_ops()
    rule, = (op for op in contracts if op["id"] == "load")
    index, = (i for i, op in enumerate(ops) if op.get("name") == "libm.simd_load_u8x16")
    function, interface, binding = ops[index - 1:index + 2]
    return scope(apply(client, create(client, name), "load", [
        {"op": "set_version", "version": "1", "expected_version": None},
        rule, function, dict(interface, name=name + ".simd_load_u8x16"), binding]))


def check_search_certificate(executable, root):
    from unified_stdlib_byte_sequence_e2e import fixture, ORIGINAL, SEARCH_RULE, operations, create, apply
    _, signature, source = fixture("first_byte", ORIGINAL)
    edits = operations("first_byte", signature, source, SEARCH_RULE)
    name = "search_probe"
    edits[2]["name"] = name + ".first_byte"
    state = root / "search"
    with server(executable, state) as client:
        args = scope(apply(client, create(client, name), "search", [
            {"op": "set_version", "version": "1", "expected_version": None}, *edits]))
        first = client.call("verify_workspace", args)
        check = body_check(first)
        assert first["report"]["ok"] and check["solver_check"] is True, check
        assert check["checked_certificate"]["format"] == "llmlang-sequence-fragments/v1"
        shutil.rmtree(state / "proof-cache")
        warm = client.call("verify_workspace", args)
        replay = body_check(warm)
        evidence = replay["verification_run_reuse"]
        assert warm["report"]["ok"] and replay["solver_check"] is False
        assert evidence["run_id"] in first["run_ids"] and evidence["source"] == "local"
        assert evidence["certificate_rechecked"] and evidence["solver_check_avoided"]


def check_local_run(executable, root):
    rule = {"kind": "ensures", "predicate": "append_initialized_byte(dst, prefix, byte)"}
    state = root / "local"
    with server(executable, state, state_store="json") as client:
        args = author(client, "run_cache", "1", APPEND_BYTE_SIGNATURE, BODY, [rule])
        first = client.call("verify_workspace", args)
        check = body_check(first)
        assert first["report"]["ok"] and check["solver_check"] is True, check
        assert check["checked_certificate"]["format"] == "llmlang-sequence-fragments/v1" and history_counts(first) == STATS
        implementation = check["implementation_hash"]

        # This edit changes the current proof query while keeping the rule.
        workspace = args["workspace_id"]
        program = json.loads((state / "state.json").read_text())["workspaces"][workspace]["program"]
        bindings = program["tables"]["bindings"]
        interface = next(iter(bindings.values()))["interface_hash"]
        contract = program["tables"]["functions"][implementation]["provided_contract_hash"]
        edited = client.call("apply_change_set", apply_request(workspace, args["expected_revision"], "changed-query", [
            {"op": "put_function", "id": "mutant", "signature": APPEND_BYTE_SIGNATURE,
             "canonical_body": BODY.replace("dst[prefix]", "dst[0]"), "provided_contract": contract},
            {"op": "bind", "interface": interface, "implementation": local("mutant"),
             "expected_implementation": implementation},
        ]))
        failed = client.call("commit_workspace", scope(edited), succeeds=False)
        assert failed["code"] == "VerificationFailed", failed
        changed = body_check(failed["verification"], edited["identities"]["mutant"])
        assert changed["solver_check"] is True and "verification_run_reuse" not in changed, changed
        assert changed["history_query_digest"] != check["history_query_digest"], changed

        # The quantified search below must stay behind the AG-3 gate.
        refused = client.call("create_package", {
            "name": "search_probe", "language_version": "2.5.8.1.1", "unified": True,
        }, succeeds=False)
        assert refused["code"] == "UnsupportedProfile", refused


def check_verdict_only_run(executable, root, *, unified):
    stage = author_unprovenanced if unified else author_compound_scan
    # An independent workspace proves an exact local verdict can survive the
    # loss of all ordinary receipts and satisfy commit through its run row.
    state = root / "commit"
    with server(executable, state) as client:
        args = stage(client, "run_cache")
        first = client.call("verify_workspace", args)
        assert first["report"]["ok"] and body_check(first)["solver_check"] is True
        shutil.rmtree(state / "proof-cache")
        warm = client.call("verify_workspace", args)
        check = body_check(warm)
        evidence = check["verification_run_reuse"]
        assert evidence["source"] == "local" and not evidence["certificate_rechecked"], evidence
        assert evidence["solver_check_avoided"] and check["solver_check"] is False
        assert evidence["run_id"] in first["run_ids"], evidence
        uri = f"llmlang://workspace/{args['workspace_id']}/object/verification_runs/{evidence['run_id']}"
        assert "certificate" not in read_object(client, uri)["row"]
        committed = client.call("commit_workspace", args)
        assert history_counts(committed) == {**STATS, "local_rows": 1, "solver_checks_avoided": 1}

    with server(executable, root / "verdict-import") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        selection = {"package_name": "run_cache"} if unified else {"snapshot_id": imported["snapshot_id"]}
        workspace = client.call("open_workspace", selection)
        result = client.call("verify_workspace", scope(workspace))
        assert result["report"]["ok"] and body_check(result)["solver_check"] is True
        assert history_counts(result) == STATS


def check_local_provenance(executable, root, *, unified):
    stage = author_unprovenanced if unified else author_compound_scan
    root.mkdir()
    wrapper, _ = traced_z3(root)
    def fresh(state):
        with server(executable, state, state_store="json") as client:
            args = stage(client, "run_provenance")
            first = client.call("verify_workspace", args)
            assert first["report"]["ok"] and body_check(first)["solver_check"] is True
            rows = []
            for key in first["run_ids"]:
                uri = f"llmlang://workspace/{args['workspace_id']}/object/verification_runs/{key}"
                rows.append(read_object(client, uri)["row"])
        stop_suite_daemon(state)
        return args, first, rows

    state = root / "original"
    with patch.dict(os.environ, Z3=str(wrapper)):
        args, first, rows = fresh(state)
        variations = ["unchanged", "changed-row", "changed-toolchain"]
        if unified:
            variations.insert(1, "invalid-id")
        for variation in variations:
            # Copy the owner-private markers, leaving the ordinary cache empty.
            target = root / variation
            target.mkdir(mode=0o700)
            shutil.copytree(state / "run-provenance", target / "run-provenance")
            filename = "state.pb" if unified else "state.json"
            seed = (state / filename).read_bytes()
            request = args
            if variation == "invalid-id":
                # A timestamp change without a new run ID must fail recovery.
                def earlier(match):
                    value = match[1]
                    return match[0][:-1] + (b"1" if value.endswith(b"0") else b"0")

                seed, count = re.subn(rb"checked_at:.(\d+)", earlier, seed, flags=re.DOTALL)
                assert count == len(first["run_ids"])
            elif variation == "changed-row" and not unified:
                data = json.loads(seed)
                stored = data["workspaces"][args["workspace_id"]]["program"]["tables"]["verification_runs"]
                assert stored.keys() == set(first["run_ids"])
                for row in stored.values():
                    row["checked_at"] = str(int(row["checked_at"]) - 1)
                seed = json.dumps(data).encode()
            elif variation == "changed-row":
                # Let MCP produce valid IDs and canonical table ordering.
                # Only the original state's provenance was copied above.
                other = root / "independent"
                request, second, changed = fresh(other)
                assert set(first["run_ids"]).isdisjoint(second["run_ids"])
                assert rows and len(rows) == len(changed)
                for old, new in zip(sorted(rows, key=lambda r: r["obligation_hash"]),
                                    sorted(changed, key=lambda r: r["obligation_hash"])):
                    assert old["checked_at"] != new["checked_at"]
                    assert {**old, "checked_at": new["checked_at"], "run_id": new["run_id"]} == new
                seed = (other / "state.pb").read_bytes()
            elif variation == "changed-toolchain":
                with wrapper.open("a") as stream:
                    stream.write("# different configured executable digest\n")
            (target / filename).write_bytes(seed)
            if variation == "invalid-id":
                try:
                    with server(executable, target, state_store="json"):
                        raise AssertionError("accepted mismatched verification run identity")
                except OSError as error:
                    assert "ValidationFailed: verification run identity mismatch" in str(error), error
                continue
            with server(executable, target, state_store="json") as client:
                result = client.call("verify_workspace", request)
                proof = body_check(result)
                assert result["report"]["ok"], proof
                if variation == "unchanged":
                    assert proof["solver_check"] is False, proof
                    assert proof["verification_run_reuse"]["run_id"] in first["run_ids"]
                    assert history_counts(result) == {**STATS, "local_rows": 1, "solver_checks_avoided": 1}
                    assert not (target / "proof-cache").exists()
                else:
                    assert proof["solver_check"] is True and history_counts(result) == STATS, proof
                    assert result["cache_stats"]["direct_z3_checks_started"] > 0


def test(executable, conformance, root):
    check_shipped_certificates(executable, root / "stdlib")
    check_local_run(executable, root)
    check_search_certificate(conformance, root)
    for binary, profile, unified in [(executable, "labeled", False), (conformance, "unified", True)]:
        folder = root / profile
        folder.mkdir()
        check_verdict_only_run(binary, folder, unified=unified)
        check_local_provenance(binary, folder / "provenance", unified=unified)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--conformance", type=Path, required=True)
    args = parser.parse_args()
    with TemporaryDirectory() as directory:
        try:
            test(args.server.resolve(), args.conformance.resolve(), Path(directory))
        finally:
            shutdown_suite_daemons()
