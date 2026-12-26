"""Explicit type arguments on maintained call edges do not instantiate discovery rows."""

from pathlib import Path
from tempfile import TemporaryDirectory
import json
import sys

from unified_duplicates_e2e import session
from unified_parameter_discovery import exact, query

TESTS = Path(__file__).resolve().parent
FRAMING = "bootstrap_spg_framing"


def calls(node):
    if isinstance(node, dict):
        if node.get("kind") == "package_call" and node.get("signature", {}).get("type_arguments"):
            yield node
        for child in node.values():
            yield from calls(child)
    elif isinstance(node, list):
        for child in node:
            yield from calls(child)


def check(c):
    pins = json.loads((TESTS / "fixtures/maintained_feature_profiles.json").read_bytes())["pins"]
    for name in ("builtin", "syscalls", "stdlib", FRAMING):
        path = "packages/" + ("" if name == FRAMING else "profiles/linux-framing/") + name
        pub = c.call("import_package", dict(path=str(TESTS.parents[2] / path)))
        assert pub["version_hash"] == pins[path]
    scope = dict(package_name=FRAMING)
    rows = c.call("inspect_spg", dict(scope, mode="raw"))["tables"]
    lib = c.call("inspect_spg", dict(package_name="stdlib", mode="raw"))["tables"]
    instances = set()
    used = set()
    for impl, row in rows["functions"].items():
        for call in calls(row["semanticBody"]):
            ref = call["reference"]
            if ref["qualified_interface"] not in ("stdlib.to_vec", "stdlib.extend_from_slice"):
                continue
            interface = lib["interfaces"][ref["required_interface_hash"]]
            assert interface["name"] == ref["qualified_interface"] and ref["package_slot"] == "stdlib"
            assert interface["publicContractHash"] == ref["required_contract_hash"]
            sig = ref["function_signature_hash"]
            assert sig == interface["functionSignatureHash"]
            assert lib["function_signatures"][sig]["functionSignatureContent"].startswith("<T>(")
            assert call["signature"]["type_arguments"] == ["u8"]
            used.add(interface["name"])
            instances.add(impl)
    assert used == {"stdlib.to_vec", "stdlib.extend_from_slice"}
    concrete = query(c, scope, [exact("ByteSlice")] * 2)["matches"]
    assert len(concrete) == 48 and all(not r["function_signature_content"].startswith("<") for r in concrete)
    found = instances.intersection(r["impl_hash"] for r in concrete)
    assert "1020ef7f1ca3bffdbe65328f9301d798dbd56c05eaf9039b5706e4feb1a1e03d" in found
    for args in (["CloneSequence<T>"], ["CloneSequence<U8>"], ["MutVector<U8>", "CloneSequence<U8>"]):
        assert not query(c, scope, list(map(exact, args)))["matches"]
    print(len(instances), "explicit callers,", len(found), "with two ByteSlice parameters")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        with session(Path(sys.argv[1]).resolve(), Path(tmp), sys.argv[2]) as client:
            check(client)
