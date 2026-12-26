"""Reopen the exact labeled catalog by snapshot ID on File and SQLite."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import DRAFT, TestSession, connect_http
from mcp_test_daemon import daemon
from bootstrap_current_unified_boundary_e2e import archived_function_rows
from unified_duplicates_e2e import create, request
from unified_local_identity_e2e import inspect
from unified_size_spelling_e2e import function

WAVE = json.loads((DRAFT / "reports/implementation-073-075-integration-wave11.json").read_bytes())


def read(path, table):
    return json.loads((path / (table + ".json")).read_bytes())


def digit_control(client):
    # The only admitted alternative. Reauthor both forms from scratch, without
    # introducing another published binding or reusing a staged object.
    old = "47ab10b8cff94ecf988b54577a39325444b33868d407a5f70ab7ca49c2966e6e"
    branch = "64b31dbe4463940f24626f0867c06699743a7945b1ae5275f55cc05bfe496d01"
    expression = "ec96f080554cf79a802e6ceff7759ef4ed1b35938747be28be1c40441df0d07a"
    labeled, = [r for r in read(DRAFT / "packages/stdlib", "functions") if r["implHash"] == old]
    selected = archived_function_rows(DRAFT / "packages/profiles/linux-core/stdlib")[branch]
    sources = {"expression": labeled["canonicalBody"], "branch": selected[-1]}
    for name in ("digit_first", "digit_second"):
        ws = create(client, name)
        ops = [function(k, "(value: U8) -> Bool", text) for k, text in sources.items()]
        staged = client.call("apply_change_set", request(ws, name, *ops))
        rows = inspect(client, workspace_id=ws["workspace_id"])
        assert staged["identities"]["expression"] == expression
        assert staged["identities"]["branch"] == branch
        assert rows[branch]["bodyHash"] == selected[1]
        assert rows[expression]["bodyHash"] == "b1c255874bc482be6b256fd5fa5b574a820b3d525ff30a852665cc116f778df9"
        sources = {k: rows[staged["identities"][k]]["canonicalBody"] for k in sources}
        if name == "digit_first":
            first = rows
        else:
            assert rows == first


def replay(binary, state, store):
    paths = {read(DRAFT / p, "package")["name"]: DRAFT / p for p in WAVE["labeled"]}
    assert len(paths) == len(WAVE["labeled"]) == 17
    expected = {name: read(path, "package") for name, path in paths.items()}
    results = {}
    for restart in (False, True):
        with daemon(binary, "--state-store", store, "--state-dir", state, shutdown_timeout=180) as (url, token), \
                connect_http(url, token=token, timeout=600) as connection:
            client = TestSession(connection, state)
            if restart:
                digit_control(client)
            pending = paths.copy()
            selected = {}
            while pending:
                name = next(n for n, path in pending.items() if all(selected.get(k) == v
                            for k, v in read(path, "manifest")["dependencies"].items()))
                path = pending.pop(name)
                snapshot = expected[name]["snapshot_id"]
                version = expected[name]["selection"]["version"]
                if not restart:
                    pub = client.call("import_package", {"path": str(path)})
                    assert (pub["snapshot_id"], pub["version"], pub["verification_status"]) == (
                        snapshot, version, "unchecked"), name
                selected[name] = version
                raw = client.call("inspect_spg", {"snapshot_id": snapshot, "mode": "raw"})
                assert raw["name"] == name and raw["version"] == version
                assert raw["manifest"]["dependencies"] == read(path, "manifest")["dependencies"]
                tables = raw["tables"]
                for table, key in (("functions", "implHash"), ("interfaces", "interfaceHash"),
                                   ("function_signatures", "functionSignatureHash"),
                                   ("verification_obligations", "obligationHash")):
                    rows = read(path, table)
                    assert len(rows) == len(tables[table])
                    assert tables[table] == {r[key]: r for r in rows}, (name, table)
                assert sorted(tables["bindings"].values(), key=str) == sorted(read(path, "bindings"), key=str)
                digest = sha256(json.dumps(raw, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
                if restart:
                    assert results[name] == digest, name
                results[name] = digest
                print(store, restart, name, len(tables["functions"]), flush=True)
    return results


if __name__ == "__main__":
    binary = Path(sys.argv[1]).resolve(strict=True)
    with TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=2) as pool:
        jobs = [pool.submit(replay, binary, Path(tmp) / store, store) for store in ("file", "sqlite")]
        results = [job.result() for job in jobs]
        assert results[0] == results[1]
        digest = sha256(json.dumps(results[0], sort_keys=True).encode()).hexdigest()
        assert digest == "8ea54585ebe8c79a5c274150a827e81c64580b61c47e6e41ad42c016d68ca208"
        print(digest)
