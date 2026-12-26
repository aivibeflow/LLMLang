"""An exact qualified call executed once per pulled scalar element."""

from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_mutable_scalars_e2e import BYTE, rule
from unified_size_spelling_e2e import apply, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_digit_e2e import slot, public_interface
from unified_stdlib_vector_e2e import run_native_witness


def imported(client):
    provider = apply(client, create(client, "stdlib"), "provider", [
        rule("plain", "result == value"), *public_function("stdlib", "copy", BYTE, "{ return value; }")])
    pins = provider["identities"]
    verify(client, provider)
    pub = publish(client, provider)
    ws = apply(client, create(client, "consumer"), "require", [
        rule("plain", "result == value"), slot(pub["version_hash"]), public_interface("required", "stdlib.copy", BYTE)])
    source = "{ let mut out = 0u8; for digit in [1u8, 2u8] { out += stdlib::copy(digit); } return out; }"
    for key, mutated in (("missing", source.replace("::copy", "::absent")),
                         ("width", source.replace("1u8, 2u8", "1u16, 2u16"))):
        edits = [rule("plain", "result == 3"), *public_function("consumer", "test", BYTE, mutated)]
        err = apply(client, ws, key, edits, succeeds=False)
        assert err["code"] in ("InvalidArguments", "ValidationFailed")
    ws = apply(client, ws, "traversal", [rule("plain", "result == 3"), *public_function("consumer", "test", BYTE, source)])
    result = verify(client, ws)
    assert result["report"]["report"]["status"] == "VERIFIED" and result["dependency_upgrade"]["ok"]
    checks = result["dependency_upgrade"]["checks"]
    assert len(checks) == len({(c["target"]["arch"], c["target"]["os"]) for c in checks}) == 14
    assert {c["call_site"] for c in checks} == {"/canonical_body/body/statements/1/body/0/value/right"}
    for c in checks:
        assert c["candidate_version"] == pub["version_hash"] and c["candidate_imports"] == {}
        assert c["impl_hash"] == pins["copy"] and c["required_contract_hash"] == pins["plain"]
        assert c["candidate_interface_hash"] == pins["copy_api"]
    pub2 = publish(client, ws)
    raw = client.call("inspect_spg", dict(package_name="consumer", mode="raw", include_record_graph=True))
    caller = ws["identities"]["test"]
    row = raw["tables"]["functions"][caller]
    ref, = row["scalarReferences"]
    assert ref["reference"]["required_interface_hash"] == pins["copy_api"]
    assert ref["reference"]["required_contract_hash"] == pins["plain"]
    edges = {(e["relation"], e["target"]["key"]) for e in raw["record_graph"]["edges"]
             if e["source"]["table"] == "functions" and e["source"]["key"] == caller}
    assert {("Interface", pins["copy_api"]), ("RequiredContract", pins["plain"]), ("Import", "stdlib:native_package")} <= edges
    return pub, pub2


def exercise(binary, root):
    results = {}
    for store in ("file", "sqlite"):
        with session(binary, root / ("author-" + store), store) as client:
            results[store] = [(p["version_hash"], clean_git_package(root / (p["package_name"] + store), p))
                              for p in imported(client)]
    for store, other in (("file", "sqlite"), ("sqlite", "file")):
        with session(binary, root / store, store) as client:
            for (version, path), (expected, _) in zip(results[other], results[store], strict=True):
                restored = client.call("import_package", dict(path=str(path)))
                assert restored["version_hash"] == version == expected
                assert restored["verification_status"] == "unchecked"
            ws = client.call("open_workspace", dict(package_name="consumer"))
            assert verify(client, ws)["report"]["report"]["status"] == "VERIFIED"
            for level in (0, 3):
                built = client.call("build_package", dict(package_name="consumer", target="linux-x86_64",
                                                           optimize=bool(level)))
                fn = built["exports"]["consumer.test"]
                run_native_witness(root, built, level, "consumer",
                                   f"fn main() {{for x in 0..=255u8 {{assert_eq!(llmlang_native::{fn}(x).unwrap(), 3);}}}}")
            print(store, version, "verified and executed O0/O3")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(), Path(tmp))
