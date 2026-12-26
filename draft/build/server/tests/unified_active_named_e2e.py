"""Re-author wave 6's six named publications via ordinary MCP from clean Git."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from bootstrap_spg_framing_e2e import check_framing
from current_framing_catalog_e2e import FIXTURE, FRAMING, PROVIDERS, TARGET, VERSIONS
from mcp_e2e import TestSession, connect_http, scope
from mcp_test_daemon import daemon
from unified_stdlib_byte_sequence_e2e import clean_git_package

STDIO = "bootstrap_scalar_stdio"
COMPILER = "bootstrap_rust_compiller"
ROOTS = {
    **VERSIONS,
    STDIO: "f70491eabf661bb289473b93672cb784a29722c307249a2dd2dd72e713772ef7",
    COMPILER: "6efa9576f5f6ed87c30d1c502cf2dcfdd7236d65b305af57d66b31629b890704",
}
COUNTS = {"builtin": 4, "syscalls": 9, "stdlib": 25, STDIO: 4, FRAMING: 55, COMPILER: 35}


def reauthor(client, name, tables, archived):
    workspace = client.call("open_workspace", {"package_name": name})
    operations = []
    for pin, (signature, _, contract, arch, os_name, text) in archived.items():
        prototype = tables["function_signatures"][signature]["functionSignatureContent"]
        if text.startswith("extern "):
            trial = "/* replay */ " + text
        else:
            assert text.startswith("{") and text.endswith("}")
            trial = "{ /* replay */\n" + text[1:]
        operations.append(dict(op="put_function", id="f" + pin, signature=prototype,
                               canonical_body=trial, provided_contract=contract,
                               arch=arch, os=os_name))

    def apply(key, ops, succeeds=True):
        return client.call("apply_change_set", {**scope(workspace), "idempotency_key": key,
                                                "operations": ops}, succeeds=succeeds)

    if name == "stdlib" and any("transferred as USize" in op["canonical_body"] for op in operations):
        writer, = (op for op in operations if "transferred as USize" in op["canonical_body"])
        body = tables["functions"][writer["id"][1:]]["semanticBody"]["body"]
        text = writer["canonical_body"]
        for field, pin in body["writer"]["reference"].items():
            for i, replacement in enumerate(("", "fe" * 32)):
                stale = text.replace(pin, replacement)
                assert stale != text
                err = apply(f"stale-{field}-{i}", [dict(writer, canonical_body=stale)], False)
                assert "write_all" in err["message"], err
    result = apply("replay-" + name, operations)
    assert result["identities"] == {"f" + pin: pin for pin in archived}


def replay(server, work, paths, store):
    state = work / store
    records = {}
    with daemon(server, "--state-store", store, "--state-dir", state, shutdown_timeout=180) as (url, token), \
            connect_http(url, token=token, timeout=1200) as connection:
        client = TestSession(connection, state)
        assert not client.call("inspect_spg", {})["packages"]
        for name, path in paths.items():
            archived = archived_function_rows(path)
            assert len(archived) == COUNTS[name]
            publication = client.call("import_package", {"path": str(path)})
            assert publication["version_hash"] == ROOTS[name]
            deps = {"builtin": (), "syscalls": ("builtin",), "stdlib": ("builtin", "syscalls")}
            imports = {n + ":native_package": ROOTS[n] for n in deps.get(name, ("stdlib",))}
            assert publication["imports"] == imports
            raw = client.call("inspect_spg", {"package_name": name, "mode": "raw"})
            tables = raw["tables"]
            check_source_identities(tables, raw["manifest"], archived)
            reauthor(client, name, tables, archived)
            functions = tables["functions"]
            kinds = Counter(row["semanticBody"]["body"].get("kind", "statements")
                            for row in functions.values())
            records[name] = sha256(json.dumps(functions, sort_keys=True,
                                               separators=(",", ":")).encode()).hexdigest()
            print(store, name, records[name], kinds, flush=True)
            if name == FRAMING:
                built = client.call("build_package", dict(TARGET, expected_version_hash=ROOTS[name],
                                                         expected_imports=imports, optimize=store == "sqlite"))
                assert built["verification_status"] == FIXTURE["build_verification"]
                assert built["build_inputs"]["generated_source_sha256"] == FIXTURE["generated_source_sha256"]
                check_framing(built["artifact"], [path / "functions.dump"])
                print(store, "native framing", built["verification_status"], flush=True)
    return records


def main(server):
    with TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=2) as pool:
        work = Path(tmp)
        paths = {}
        for name in COUNTS:
            root = PROVIDERS if name in ("builtin", "syscalls", "stdlib") else PROVIDERS.parents[1]
            paths[name] = clean_git_package(work / name, {"package_name": name, "package_path": root / name})
        file, sqlite = pool.map(lambda store: replay(server, work, paths, store), ("file", "sqlite"))
        assert file == sqlite


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
