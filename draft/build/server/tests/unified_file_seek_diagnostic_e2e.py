"""Check the exact File.seek authoring refusal against restored Linux publications."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import local
from unified_duplicates_e2e import session
from unified_size_spelling_e2e import apply, public_function


ROOT = Path(__file__).resolve().parents[3]
ARCHIVED = ROOT / "packages" / "stdlib"
REVIEW = ROOT / "reports" / "implementation-073-075-linux-lseek-review.json"
ARCHIVED_FILE = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae"
ARCHIVED_SEEK = "c729fde85a2014c8083955aa860635cf91685dfdb42578f348a30796bae0e174"
SEEK_FROM = "588c24721a1c1577df8dd71a2d227cbb0db45b07af1ed09f2e10cbd8f5f7c64a"
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}
LINUX = {"arch": "x86_64", "os": "linux"}


def archived(table):
    return json.loads((ARCHIVED / f"{table}.json").read_bytes())


def attempt(client, workspace, signature, source, key, *, extra=(), target=LINUX):
    operations = public_function("stdlib", "seek", signature, source)
    operations[0].update(target)
    operations[1]["name"] = "stdlib.io.seek"
    operations[-1].update(target)
    return apply(client, workspace, key, [*extra, PLAIN, *operations], succeeds=False)


def exercise(client, regenerated):
    receipt = json.loads((regenerated / "replay.json").read_bytes())
    packet = json.loads(REVIEW.read_bytes())
    assert client.call("inspect_spg", {})["packages"] == []
    for name in ("builtin", "syscalls", "stdlib"):
        got = client.call("import_package", {"path": str(regenerated / "packages" / name)})
        wanted = receipt["publications"][name]
        assert (got["version_hash"], got["imports"]) == (wanted["version_hash"], wanted["imports"])

    local_graph = client.call("inspect_spg", {"package_name": "stdlib", "mode": "raw"})["tables"]
    file, = (key for key, row in local_graph["structures"].items()
             if row["canonicalDeclaration"]["name"] == "stdlib.File")
    seek, = (row for row in archived("functions") if row["implHash"] == ARCHIVED_SEEK)
    prototype, = (row["functionSignatureContent"] for row in archived("function_signatures")
                  if row["functionSignatureHash"] == seek["functionSignatureHash"])
    signature = prototype.replace(ARCHIVED_FILE, file)
    source = seek["canonicalBody"]
    declaration, = (row["canonicalDeclaration"]["enumeration"] for row in archived("constants")
                    if row["constantHash"] == SEEK_FROM)
    opened = client.call("open_workspace", {"package_name": "stdlib"})
    staged = apply(client, opened, "file-seek-types", [PLAIN, {
        "op": "put_enum", "id": "SeekFrom", "name": "stdlib.SeekFrom",
        "copy_policy": "copyable", "variants": declaration["variants"],
    }, {
        "op": "put_interface", "id": "lseek", "name": "syscalls.lseek",
        "signature": packet["wrapper"]["signature"], "public_contract": local("plain"),
    }])
    assert staged["identities"]["SeekFrom"] == SEEK_FROM
    assert staged["identities"]["lseek"] == packet["wrapper"]["interface_hash"]

    err = attempt(client, staged, signature, source, "file-seek-exact")
    assert err["code"] == "ValidationFailed", err
    report = err["verification"]["file_seek"]
    assert report["status"] == "REQUIRES_CHECKED_NATIVE_CALLER", report
    assert report["source"]["record_impl_hash"] == file and report["source"]["receiver"] == "exclusive"
    assert [(origin["from"], origin["word"]) for origin in report["source"]["origins"]] == [
        ("Start", 0), ("Current", 1), ("End", 2),
    ]
    assert report["source"]["origins"][0]["maximum"] == (1 << 63) - 1
    assert report["source"]["errno"][1] == {"values": [-29], "variant": "Unsupported"}
    assert report["source"]["otherwise"] == "Other"
    provider = report["provider"]
    assert provider["status"] == "CHECKED_CONDITIONAL_PROVIDER", provider
    assert provider["lseek"]["callee_impl_hash"] == packet["wrapper"]["ordinary"]["impl_hash"]
    assert provider["primitive"]["callee_impl_hash"] == packet["builtin"]["impl_hash"]
    assert provider["primitive_obligation"] == packet["wrapper"]["ordinary"]["primitive_obligation"]
    assert provider["file"]["declaration_hash"] == file
    assert provider["caller_compatibility"]["status"] == "PENDING_SOURCE_TO_NATIVE_CORRESPONDENCE"
    assert report["remaining"]["kind"] == "linked_caller_source_ownership_correspondence"
    rule, = packet["candidate_catalog"]["contract_rules"].values()
    fact = rule["predicate"]["syscall_boundary"]
    assert provider["premise"]["conditional_seek"]["rule"] == fact["entry"]
    assert provider["premise"]["conditional_seek"]["assumptions"] == fact["assumptions"]

    for name, old, new in (
        ("guard", "offset > 9223372036854775807u64", "offset >= 9223372036854775807u64"),
        ("origin", "(offset , 1u32)", "(offset , 2u32)"),
        ("errno", "- 29i64", "- 28i64"),
        ("provider", "syscalls :: lseek", "other :: lseek"),
    ):
        changed = source.replace(old, new)
        assert changed != source, name
        refused = attempt(client, staged, signature, changed, f"file-seek-{name}")
        assert refused["code"] == "ValidationFailed" and "file_seek" not in refused.get("verification", {}), refused
    wrong_target = attempt(client, staged, signature, source, "file-seek-wrong-target",
                           target={"arch": "aarch64", "os": "macos"})
    assert wrong_target["code"] == "ValidationFailed" and "Linux target" in wrong_target["message"], wrong_target
    stale = "f" * 64
    wrong_import = attempt(client, staged, signature, source, "file-seek-stale-import", extra=({
        "op": "put_import", "library": "syscalls", "type": "native_package", "version": stale,
    },))
    assert wrong_import["code"] == "ValidationFailed", wrong_import
    rejected = wrong_import["verification"]["file_seek"]
    assert rejected["retained_import"]["version"] == stale, rejected
    assert rejected["provider"]["status"] == "REJECTED" and rejected["provider"]["code"] == "MissingDependency", rejected
    assert "caller_compatibility" not in rejected["provider"], rejected

    workspace = client.call("inspect_workspace", {"workspace_id": staged["workspace_id"]})
    graph = client.call("inspect_spg", {"workspace_id": staged["workspace_id"], "mode": "raw"})["tables"]
    assert workspace["revision"] == staged["revision"]
    assert graph["functions"] == local_graph["functions"]
    assert graph["bindings"] == local_graph["bindings"]
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("regenerated", type=Path, help="output directory of regenerate_linux_io.py")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-file-seek-diagnostic-") as directory:
        checked = {}
        for store in ("file", "sqlite"):
            with session(args.server.resolve(strict=True), Path(directory) / store, store) as client:
                checked[store] = exercise(client, args.regenerated.resolve(strict=True))
        assert checked["file"] == checked["sqlite"]
        provider = checked["file"]["provider"]
        print("File and SQLite agree on the checked lseek provider and the pending File.seek caller obligation.")
        print(json.dumps({"provider_query_hash": provider["premise"]["query_hash"],
                          "provider_lowering_hash": provider["provider_lowering_hash"],
                          "pending_caller_query_hash": provider["caller_compatibility"]["query_hash"]}, sort_keys=True))
