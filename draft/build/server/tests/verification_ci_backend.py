"""Exercise CI-only backend counters through Linux HTTP MCP on both durable stores."""
import argparse
import base64
from contextlib import closing
import json
import os
from pathlib import Path
import sqlite3
from unittest.mock import patch

from package_certificates_target import DRAFT, FORMAT, import_stdlib, published_verification_runs
from unified_recovery_e2e import durable_state
from verification_boogie_preparation import controls, replay
from verification_same_store import PROVIDERS, ROOTS, lines, scope, session


def certificates(binary, root, store):
    root.mkdir()
    payloads = [row["certificate"]["payload"].encode() for row, _ in
                published_verification_runs(DRAFT / "packages" / "stdlib")
                if row.get("certificate", {}).get("format") == FORMAT]
    assert len(payloads) == 2
    journal = root / "ci"
    for phase in ("cold", "negative"):
        state = root / phase
        with patch.dict(os.environ, LLMLANG_CI_CACHE_JOURNAL=str(journal), LLMLANG_CI_CACHE_TRACE=phase):
            with session(binary, state, store) as (c, _):
                ws = import_stdlib(c)
            if phase == "negative":
                # This historical stdlib fixture uses the JSON storage codec on both stores.
                raw = (state / "state.json").read_bytes() if store == "file" else durable_state(state, store)
                seed = json.loads(raw)
                runs = seed["workspaces"][ws["workspace_id"]]["program"]["tables"]["verification_runs"]
                changed = 0
                for row in runs.values():
                    cert = row.get("certificate", {})
                    if cert.get("payload", "").encode() in payloads:
                        decoded = base64.b64decode(cert["payload"])
                        cert["payload"] = base64.b64encode(decoded[:-1] + bytes([decoded[-1] ^ 1])).decode()
                        changed += 1
                assert changed == 2
                data = json.dumps(seed).encode()
                if store == "file":
                    (state / "state.json").write_bytes(data)
                else:
                    with closing(sqlite3.connect(state / "state.sqlite3")) as db, db:
                        assert db.execute("UPDATE server_state SET payload=? WHERE key='state'", (data,)).rowcount == 1
            with session(binary, state, store) as (c, _):
                reply = c.call("verify_workspace", scope(ws))
                assert reply["report"]["ok"]
                row = lines(journal)[-1]
                assert row["cache_stats"] == reply["cache_stats"]
                expected = 2 if phase == "cold" else 0
                assert row["backend"]["package_certificates"] == expected
                assert row["cache_stats"]["verification_runs"]["certificates_rechecked"] == expected
                assert row["backend"]["local_verdicts"] == row["backend"]["local_certificates"] == 0
                assert row["trace"]["dropped"] > 0
                if phase == "cold":
                    cold = row
                else:
                    assert row["backend"]["z3_unsat"] == cold["backend"]["z3_unsat"] + 2
                    assert row["history_misses"]["unadmitted_candidate"] >= 2


def fallback(binary, root, store):
    from byte_prefix_target import APPEND_BYTE_SIGNATURE, BODY, author
    from mcp_e2e import apply_request, create, first_operations

    root.mkdir()
    journal = root / "ci"
    with patch.dict(os.environ, LLMLANG_CI_CACHE_JOURNAL=str(journal), LLMLANG_CI_CACHE_TRACE="0"):
        with session(binary, root / "state", store) as (c, _):
            rules = [{"kind": "ensures", "predicate": "append_initialized_byte(dst, prefix, byte)"}]
            first = author(c, "append_demo", "1", APPEND_BYTE_SIGNATURE, BODY, rules)
            for args in [first, first, author(c, "append_demo", "1", APPEND_BYTE_SIGNATURE, BODY, rules)]:
                assert c.call("verify_workspace", args)["report"]["ok"]
            cold, local, secondary = lines(journal)
            assert cold["backend"]["z3_unsat"] == 1
            # This exact append equation now emits a sequence certificate.
            # Its replay is neither a bare local verdict nor a secondary hit.
            assert local["backend"]["local_certificates"] == 1
            assert local["cache_stats"]["verification_runs"]["certificates_rechecked"] == 1
            assert local["backend"]["local_verdicts"] == local["backend"]["z3_unsat"] == 0
            assert local["history_misses"]["secondary_hits"] == 0
            assert secondary["backend"]["local_certificates"] == 0
            assert secondary["history_misses"]["secondary_hits"] == 1
            assert not secondary["backend"]["local_verdicts"] and not secondary["backend"]["z3_unsat"]
            for name, promised in [("original", 42), ("changed", 41)]:
                ws = create(c, name)
                edit = c.call("apply_change_set", apply_request(
                    ws["workspace_id"], 0, "proof", first_operations(promised=promised)))
                result = c.call("commit_workspace", scope(edit), succeeds=name == "original")
                if name == "changed":
                    assert result["code"] == "VerificationFailed"
                    result = result["verification"]
                row = lines(journal)[-1]
                assert row["cache_stats"] == result["cache_stats"]
                assert row["backend"]["receipt_miss"] and row["backend"]["batch_process_complete"] == 1
            assert all("trace" not in row for row in lines(journal))


def build(binary, root, store):
    journal = root / "ci"
    with patch.dict(os.environ, LLMLANG_CI_CACHE_JOURNAL=str(journal),
                    LLMLANG_CI_CACHE_TRACE="1", LLMLANG_TIMING_JOURNAL=str(root / "time")):
        with session(binary, root / "state", store) as (c, _):
            before = len(lines(journal))
            (root / "time").write_text("")
            reply = c.call("build_package", {"package_name": "unified_mcp_cycle", "target": "linux-x86_64"})
            assert {b["package_name"] for b in reply["build_inputs"]["bindings"]} == {
                "unified_mcp_cycle", "unified_provider"}
            # Building this already admitted caller has no independent solver pass.
            assert len(lines(journal)) == before
            assert not any(e["category"] == "solver" for e in lines(root / "time"))
        with session(binary, root / "imports", store) as (c, _):
            for name in ("builtin", "syscalls", "stdlib"):
                imported = c.call("import_package", {"path": str(PROVIDERS / name)})
                assert imported["version_hash"] == ROOTS[name]
            records = lines(journal)[before:]
            assert records and all(row["operation"] == "build_verification" for row in records)


def exercise(binary, root, store):
    root.mkdir(parents=True)
    fallback(binary, root / "fallback", store)
    certificates(binary, root / "certificates", store)
    captures = replay(binary, root / "scalar", store)
    controls(binary, root / "controls", store)
    rows = lines(root / "scalar/ci")
    for row, (phase, capture) in zip(rows[-len(captures):], captures.items(), strict=True):
        b = row["backend"]
        assert b["boogie_version_started"] == capture["counts"]["Boogie version"]
        assert b["z3_version_started"] == capture["counts"]["Z3 version"]
        assert b["prepared_misses"] == capture["counts"].get("assemble Boogie obligations", 0)
        assert b["version_reused"] == int(phase.startswith("selected"))
        assert b["receipt_miss"] == (5 if phase == "cold" else 0)
        assert b["batch_process_complete"] == int(phase == "cold")
        assert b["receipt_full"] + b["receipt_partial"] == row["cache_stats"]["verdicts"]["hits"]
    assert any(r["backend"]["missing_backend"] for r in lines(root / "controls/ci"))
    build(binary, root / "scalar", store)
    for path in sorted(root.glob("*/ci")):
        print(store, path.parent.name, len(lines(path)), "operations")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    exercise(args.binary.resolve(), args.root.resolve() / args.store, args.store)
