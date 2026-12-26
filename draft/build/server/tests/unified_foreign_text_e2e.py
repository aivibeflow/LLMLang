"""Replay every selected historical foreign declaration through both authoring forms."""

import argparse
from hashlib import sha256
import json
import shutil
from pathlib import Path
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from bootstrap_spg_framing_e2e import MAGIC, frames, independent_decoder, protobuf_field
from mcp_e2e import local
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply
from unified_stdlib_byte_sequence_e2e import clean_git_package

DRAFT = Path(__file__).resolve().parents[3]
OWNER = "darwin_io"
SOURCE = DRAFT / "packages" / OWNER
UNIFIED = DRAFT / "packages/profiles/darwin" / OWNER
POLICY = "shared_library_only"
IMPORT = {"op": "put_import", "library": "System", "type": POLICY}


def table(name):
    return json.loads((SOURCE / (name + ".json")).read_bytes())


def inventory():
    # Include every active target, independently selected provider and private helper.
    selected = set()
    declarations = set()
    for tree in ("packages", "examples"):
        for dump in (DRAFT / tree).rglob("functions.dump"):
            path = dump.parent
            if (path / "functions.json").exists():
                for row in json.loads((path / "functions.json").read_bytes()):
                    body = row.get("canonicalBody")
                    if row.get("cImport") or isinstance(body, dict) and "foreign" in body:
                        selected.add((path.relative_to(DRAFT).as_posix(), row["implHash"]))
            else:
                ast = set()
                rows = archived_function_rows(path, ast_only=ast)
                assert not ast, (path, ast)
                declarations.update((path, pin) for pin, row in rows.items() if row[-1].startswith("extern "))
    expected = archived_function_rows(UNIFIED)
    assert len(expected) == 10
    assert declarations == {(UNIFIED, pin) for pin in expected}
    assert selected == {("packages/" + OWNER, b["implHash"]) for b in table("bindings")}
    assert len(selected) == 10


def operations(named):
    legacy, = table("imports")
    assert legacy["provider"] == {"abi": "macos-aarch64-c", "library": "System", "linkage": "system_library"}
    version, = table("versions")
    signatures = {s["functionSignatureHash"]: s["functionSignatureContent"] for s in table("function_signatures")}
    functions = {f["implHash"]: f for f in table("functions")}
    interfaces = {i["interfaceHash"]: i for i in table("interfaces")}
    ops = [IMPORT]
    for contract in table("contracts"):
        key = contract["contractHash"]
        rules = []
        for row in table("contract_rules"):
            if row["contractHash"] != key:
                continue
            predicate = row["predicate"]
            if row["kind"] == "foreign_abi":
                fields = {"pointerOnly": "pointer_only", "variadicAfter": "variadic_after"}
                predicate = {fields[k]: v for k, v in predicate["foreignAbi"].items()}
            else:
                assert row["kind"] == "foreign_effect"
                predicate = predicate["expression"]
            rules.append({"kind": row["kind"], "predicate": predicate})
        ops.append(dict(op="put_contract", id="contract_" + key, rules=rules))
    for binding in table("bindings"):
        assert binding["versionHash"] == version["versionHash"]
        f = functions[binding["implHash"]]
        api = interfaces[binding["interfaceHash"]]
        old = f["canonicalBody"]["foreign"]
        assert old["importHash"] == legacy["importHash"]
        assert api["publicContractHash"] == f["providedContractHash"]
        target = {k: binding[k] for k in ("arch", "os")}
        assert target == {k: f[k] for k in target} == {"arch": "aarch64", "os": "macos"}
        sig = signatures[f["functionSignatureHash"]]
        contract = local("contract_" + f["providedContractHash"])
        key = api["name"].split(".")[-1]
        symbol = old["symbol"]
        body = (f' /* {key} */ extern  "C" from "System"\nusing {POLICY} symbol "{symbol}" ; '
                if named else {"foreign": {"library": "System", "type": POLICY,
                                            "callingConvention": "C", "symbol": symbol}})
        ops.extend([dict(op="put_function", id=key, signature=sig, canonical_body=body,
                         provided_contract=contract, **target),
                    dict(op="put_interface", id="api_" + key, name=api["name"], signature=sig, public_contract=contract),
                    dict(op="bind", implementation=local(key), interface=local("api_" + key),
                         expected_implementation=None, **target)])
    return ops


def author(client, named):
    w = create(client, OWNER)
    # Both fcntl declarations have the same symbol and BodyHash. Neither
    # permits borrowing the other declaration's prototype or contract.
    wrong = operations(named)
    binding, = (op for op in wrong if op["op"] == "bind" and op["interface"] == local("api_duplicate"))
    binding["implementation"] = local("get_flags")
    mismatch = apply(client, w, "different-fcntl", wrong, succeeds=False)
    assert "signature" in mismatch["message"].lower() or "prototype" in mismatch["message"].lower(), mismatch
    staged = apply(client, w, "named" if named else "structured", operations(named))
    verify(client, staged)
    return publish(client, staged)


def reject(client):
    w = create(client, "negative")
    plain = dict(op="put_contract", id="plain", rules=[])
    decl = 'extern "C" from "System" using shared_library_only symbol "lseek";'
    structured = dict(library="System", type=POLICY, symbol="lseek")
    f = dict(op="put_function", id="seek", signature="unsafe (fd: I32, offset: I64, origin: I32) -> I64",
             provided_contract=local("plain"), arch="aarch64", os="macos")
    rejected = {}
    for case, body in {
        "absent": decl.replace('"C"', ''),
        "unknown": decl.replace('"C"', '"unknown"'),
        "suffix": decl.replace('"C"', '"C"extra'),
        "forged": decl + ' impl_hash "forged";',
        "trailing": decl + decl,
        "wrong_policy": decl.replace(POLICY, "static_library_only"),
        "wrong_library": decl.replace("System", "System2"),
        "native": decl.replace(POLICY, "native_package"),
        "missing": {"foreign": structured},
        "unsupported": {"foreign": dict(structured, callingConvention="x")},
        "forged_pin": {"foreign": dict(structured, callingConvention="C", importHash="1" * 64)},
        "provider": {"foreign": dict(structured, callingConvention="C", abi="macos-aarch64-c")},
    }.items():
        err = apply(client, w, case, [plain, IMPORT, dict(f, canonical_body=body)], succeeds=False)
        rejected[case] = err["code"]
    assert client.call("inspect_workspace", {"workspace_id": w["workspace_id"]})["revision"] == w["revision"]
    return rejected


def check(client, path, version):
    response = client.call("inspect_spg", {"package_name": OWNER, "mode": "raw"})
    assert response["version_hash"] == version
    t = response["tables"]
    check_source_identities(t, table("manifest"), archived_function_rows(path))
    assert list(t["contract_rules"].values()) == table("contract_rules")
    assert t["function_signatures"] == {s["functionSignatureHash"]: s for s in table("function_signatures")}
    assert t["imports"] == {"System:" + POLICY: {"library": "System", "type": POLICY}}
    assert len(t["bindings"]) == len(t["functions"]) == len(t["interfaces"]) == 10
    expected = {i["interfaceHash"]: i for i in table("interfaces")}
    by_name = {t["interfaces"][b["interfaceHash"]]["name"]: b for b in t["bindings"].values()}
    functions = {f["implHash"]: f for f in table("functions")}
    rows = {}
    for old in table("bindings"):
        api = expected[old["interfaceHash"]]
        b = by_name[api["name"]]
        assert b["versionHash"] == version and (b["arch"], b["os"]) == (old["arch"], old["os"])
        f = t["functions"][b["implHash"]]
        before = functions[old["implHash"]]
        symbol = before["canonicalBody"]["foreign"]["symbol"]
        assert f["canonicalBody"] == f'extern "C" from "System" using {POLICY} symbol "{symbol}";'
        assert f["semanticBody"] == {"encoding_version": 1, "foreign": {
            "library": "System", "type": POLICY, "symbol": symbol, "callingConvention": "C"}}
        new_api = t["interfaces"][b["interfaceHash"]]
        assert new_api["publicContractHash"] == api["publicContractHash"]
        assert new_api["functionSignatureHash"] == f["functionSignatureHash"]
        for key in ("arch", "os", "providedContractHash", "functionSignatureHash"):
            assert f[key] == before[key]
        rows[api["name"]] = [old["implHash"], f["implHash"], f["bodyHash"], f["functionSignatureHash"]]
    assert len({r[2] for r in rows.values()}) == 9
    assert rows["darwin_io.duplicate"][2] == rows["darwin_io.get_flags"][2]
    # Reconstruct all Protobuf fields independently. Tag 8 is the sole body.
    decode = independent_decoder()
    dump = (path / "functions.dump").read_bytes()
    raw = {decode(MAGIC + block) for block in frames(dump)}
    assert len(raw) == 10
    for f in t["functions"].values():
        fields = ((1, "implHash"), (2, "functionSignatureHash"), (4, "bodyHash"),
                  (5, "providedContractHash"), (6, "arch"), (7, "os"))
        head = b"".join(protobuf_field(tag, f[key].encode()) for tag, key in fields)
        named = b"\x08\x01" + protobuf_field(2, f["canonicalBody"].encode())
        assert head + protobuf_field(8, named) in raw
    return {"version": version, "rows": rows, "functions": sha256(dump).hexdigest()}


def restored_sources(client, evidence):
    rows = client.call("inspect_spg", {"package_name": OWNER, "mode": "inline",
                                       "table": "functions"})["tables"]["functions"]
    sources = {}
    for name, (_, pin, body_hash, signature_hash) in evidence["rows"].items():
        row = rows[pin]
        source = row["foreign_source"]
        assert row["function_signature_hash"] == signature_hash and row["body_hash"] == body_hash
        assert source["signature"] == row["function_signature"]["text"]
        assert source["provided_contract"] == row["provided_contract_hash"]
        assert row["canonical_body"]["foreign"]["callingConvention"] == "C"
        assert source["canonical_body"] == row["named_text"]["text"]
        sources[name.split(".")[-1]] = source
    assert len(sources) == len(rows) == 10
    return sources


def replay_sources(client, sources, evidence, *, with_trivia):
    # Stage the dependencies first so the printed contract hashes resolve.
    ops = operations(False)
    setup = [op for op in ops if op["op"] in ("put_import", "put_contract")]
    workspace = apply(client, create(client, OWNER), "dependencies", setup)
    functions = [dict(op="put_function", id=key, **source) for key, source in sources.items()]
    links = [op for op in ops if op["op"] in ("put_interface", "bind")]
    for op in links:
        if op["op"] == "put_interface":
            op["public_contract"] = workspace["identities"][op["public_contract"]["local"]]
    # A damaged restored declaration cannot fall back to the original ABI.
    first = functions[0]
    altered = dict(first, canonical_body=first["canonical_body"].replace('"C"', '"unknown"'))
    refused = apply(client, workspace, "wrong-convention", [altered], succeeds=False)
    assert refused["code"] == "ValidationFailed", refused
    # Replay the exact spelling and the same tokens with lexer
    # whitespace around comments in fresh catalogs. Both must print
    # the same tag 8 bytes, even for two declarations of one symbol.
    if with_trivia:
        for op in functions:
            op["canonical_body"] = "\u200e /* restored */ \u200f" + op["canonical_body"]
    staged = apply(client, workspace, "replay", functions + links)
    for name, (_, pin, _, _) in evidence["rows"].items():
        assert staged["identities"][name.split(".")[-1]] == pin
    verify(client, staged)
    pub = publish(client, staged)
    path = Path(pub["package_path"])
    assert check(client, path, pub["version_hash"]) == evidence
    for name in ("functions", "function_signatures", "contracts", "imports", "bindings"):
        assert (path / (name + ".dump")).read_bytes() == (UNIFIED / (name + ".dump")).read_bytes()


def run(server, root, store):
    with session(server, root / "author", store) as client:
        rejected = reject(client)
        pub = author(client, store == "sqlite")
        orig = Path(pub["package_path"])
        evidence = check(client, orig, pub["version_hash"])
        checkout = clean_git_package(root / "git", pub)
    with session(server, root / "restore", store) as client:
        for name in ("function_signatures", "bindings", "imports"):
            damaged = root / "missing" / name / OWNER
            shutil.copytree(checkout, damaged)
            (damaged / (name + ".dump")).unlink()
            rejected["missing_" + name] = client.call(
                "import_package", {"path": str(damaged)}, succeeds=False)["code"]
        imported = client.call("import_package", {"path": str(checkout)})
        assert imported["version_hash"] == pub["version_hash"] and imported["imports"] == pub["imports"]
    with session(server, root / "restore", store) as client:
        w = client.call("open_workspace", {"package_name": OWNER})
        verify(client, w)
        live = root / "restore" / "packages" / OWNER / "@unified"
        assert check(client, live, pub["version_hash"]) == evidence
        for name in ("functions", "function_signatures", "bindings", "imports"):
            for suffix in (".dump", ".index.pb"):
                file = name + suffix
                assert (live / file).read_bytes() == (checkout / file).read_bytes() == (UNIFIED / file).read_bytes()
        sources = restored_sources(client, evidence)
    for catalog, trivia in (("replay", False), ("replay-trivia", True)):
        with session(server, root / catalog, store) as client:
            replay_sources(client, sources, evidence, with_trivia=trivia)
    return evidence | {"refused": rejected}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    inventory()
    with TemporaryDirectory() as tmp:
        runs = [run(args.server.resolve(strict=True), Path(tmp) / store, store) for store in ("file", "sqlite")]
    assert runs[0] == runs[1]
    if args.evidence:
        args.evidence.write_text(json.dumps(runs[0], indent=2, sort_keys=True) + "\n")
    print(runs[0]["version"], runs[0]["functions"], runs[0]["refused"])
