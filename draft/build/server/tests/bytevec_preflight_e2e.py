"""Local scalar preflight lemmas plus real bounded append and reservation."""
import ast
from hashlib import sha256
import re
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import bootstrap_bytevec_decisions as d
from bootstrap_fallible_output_e2e import PACKAGE, SOURCE, SIGNATURE, operations
from bootstrap_reserved_renderer_e2e import CONVERT, CONVERT_SOURCE
from unified_scalar_predicates_e2e import counterexample
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_first_block_e2e import package_tables
from unified_mutable_scalars_e2e import rule
from unified_size_spelling_e2e import apply
from unified_stdlib_bounded_append_e2e import CONTRACT, shipped_append
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

SCALARS = {
    "word": ("(a: U8, b: U8, c: U8, d: U8) -> U32", """{
        let high = (d as U32) * 16777216u32;
        let mid = (c as U32) * 65536u32;
        let low = (b as U32) * 256u32;
        return high + mid + low + (a as U32);
    }""", "result == a + b * 256 + c * 65536 + d * 16777216"),
    "descriptor": ("(field: U8, available: USize) -> Bool", """{
        let index = field as USize;
        let base = index * 8usize;
        let high = base + 8usize;
        return high <= available;
    }""", "result == (field * 8 + 8 <= available)"),
    "measure": ("(used: USize, start: U32, length: U32, extent: USize) -> USize", """{
        let offset = start as USize;
        let size = length as USize;
        let end = offset + size;
        if end > extent { return 0usize; }
        let span = 4usize + size;
        if used > 18446744073709551615usize - span { return 0usize; }
        return used + span;
    }""", """((start + length > extent or used + 4 + length > 18446744073709551615) and result == 0)
             or (start + length <= extent and used + 4 + length <= 18446744073709551615 and result == used + 4 + length)"""),
    "fits": ("(used: USize, total: USize, capacity: USize) -> Bool", """{
        return used <= capacity && total <= capacity - used;
    }""", "result == (used + total <= capacity)"),
    "material": ("(content: USize, domain: USize) -> USize", """{
        if content > 18446744073709551571usize { return 0usize; }
        let fixed = content + 44usize;
        if domain > 18446744073709551615usize - fixed { return 0usize; }
        return domain + fixed;
    }""", """(content + domain + 44 > 18446744073709551615 and result == 0)
             or (content + domain + 44 <= 18446744073709551615 and result == content + domain + 44)"""),
}


def edits(name, spec):
    signature, body, predicate = spec
    return [rule(name+"_rule", " ".join(predicate.split())), *operations(name, signature, body, name+"_rule")]


def refusals(client):
    for name, before, after in [
        ("word", "65536u32", "65535u32"),
        ("descriptor", "8usize;", "7usize;"),
        ("measure", "end > extent", "end >= extent"),
        ("fits", "total <= capacity - used", "total <= capacity"),
        ("material", "51571usize", "51570usize"),
    ]:
        sig, source, claim = SCALARS[name]
        assert before in source
        changed = source.replace(before, after, 1)
        ws = apply(client, create(client, PACKAGE), "bad-"+name, edits(name, (sig, changed, claim)))
        counterexample(client, ws, "body-postcondition")


def author(client):
    signature, body, contract = shipped_append()
    changes = [dict(op="put_contract", id="plain", rules=[]),
               {**CONTRACT, "id": "append_rule"},
               *operations("reserve", SIGNATURE, SOURCE),
               *operations("append", signature, body, "append_rule"),
               *operations("convert", CONVERT, CONVERT_SOURCE)]
    for name, spec in SCALARS.items():
        changes.extend(edits(name, spec))
    ws = apply(client, create(client, PACKAGE), "preflight", changes)
    ids = ws["identities"]
    assert ids["append_rule"] == contract
    pins = {k: ids[k] for k in [*SCALARS, "reserve", "append", "convert"]}
    assert pins["append"] == "c9272f7797e3d75f84560efffdd7dec6bfcd8e4295d5076bd1cf6a5bb0cfb18a"
    validate(client, ws, pins)
    pub = publish(client, ws)
    assert pub["version_hash"] == "d2d5c0aa6be51f78d74e11080c0596a7bbbe7d76534ebe0cd7329a41b2cf2961"
    return pub, pins


def validate(client, ws, pins):
    report = verify(client, ws)["report"]["report"]
    assert report["status"] == "VERIFIED", report
    assert len(report["checks"]) == len(SCALARS)
    for check in report["checks"]:
        assert check["body"] == check["refinement"] == "verified"
        assert all(domain["status"] == "inhabited" for domain in check["domains"].values())
    checks = report["sequence_checks"]
    assert {item["kind"] for item in checks if item["implementation_hash"] == pins["append"]} == {
        "body_conformance", "public_refinement"}
    assert all(item["status"] == "VERIFIED" and not item.get("primitive_assumptions") for item in checks)


def driver(raw):
    tables = {k: json.loads((raw / f"{k}.json").read_bytes()) for k in d.VERSIONS}
    report = Path(__file__).resolve().parents[3]/"reports/implementation-074-bytevec-rows.md"
    assert d.packet(tables) == report.read_text()
    rows, edges = d.graph(tables, d.FRAMING)
    assert rows["helper_7836"]["implHash"] == "22ad450e4e939fd2192c0e160c6572d225f87c92453660754e14c28c20c59503"
    assert rows["helper_01cc"]["implHash"] == "cef8c6a11ee4ba0b76c31a4fb64d3fb74b0cb0432ae41875db275d59a10f898b"
    assert edges["helper_5afd"] == {"helper_01cc"}
    assert edges["helper_7836"] == {"helper_2746", "helper_6a0f"}
    assert edges["helper_6a0f"] == {"helper_1d23"} and edges["helper_1d23"] == {"helper_b137"}
    text = {k: r["canonicalBody"] for k, r in rows.items()}
    assert "length > 6291968" in text["helper_b137"]
    assert "if slice::len(expected) != 64 { return false; }" in text["helper_7836"]
    descriptor = text["helper_01cc"]
    assert "let base = (field as USize) * 8;" in descriptor
    assert re.findall(r"<< (\d+)", descriptor) == ["8", "16", "24", "8", "16", "24", "32"]
    frame = text["helper_5afd"]
    assert "let low = base + 4;" in frame and "let high = base + 8;" in frame
    assert frame.index("&fields[low..high]") < frame.index("end > slice::len(record)") < frame.index("&record[start..end]")
    body = text["helper_2746"]
    header, key, end = map(ast.literal_eval, re.findall(r'b"(?:[^"\\]|\\.)*"', body))
    assert body.index("(material, content)") < body.index("(material, key)")
    assert (len(header), len(key), len(end)) == (34, 8, 2)
    domain = b"llmlang-server-rule-v1"
    assert domain.decode() in text["helper_b8c5"]
    value = header + b"*"*(329862-44-len(domain)) + key + domain + end
    fixtures = Path(__file__).with_name("fixtures")
    observer = (fixtures / "fallible_copy_driver.rs").read_text().split("fn main()")[0]
    witness = (fixtures / "bytevec_preflight.rs").read_text()
    for label, data in [("HEADER", header), ("KEY", key), ("END", end),
                        ("MATCH", sha256(value).hexdigest().encode())]:
        witness = witness.replace("__"+label, f"(&{list(data)!r})")
    return observer+witness


def replay(server, root, store, archive, pub, pins, tables, driver_source):
    state = root / ("restore-"+store)
    with session(server, state, store) as client:
        imported = client.call("import_package", {"path": str(archive)})
        assert imported["version_hash"] == pub["version_hash"] and imported["verification_status"] == "unchecked"
    with session(server, state, store) as client:
        after = package_tables(client, PACKAGE)
        assert after == tables
        ws = client.call("open_workspace", {"package_name": PACKAGE})
        validate(client, ws, pins)
        build = {"target": "linux-x86_64", "package_name": PACKAGE}
        stale = client.call("build_package", {**build, "expected_version_hash": pins["measure"]}, succeeds=False)
        assert stale["code"] == "MissingDependency"
        for name, pin in pins.items():
            driver_source = driver_source.replace(f"__{name}_symbol", f"llmlang_source_{pin}")
        for level in (0, 3):
            result = client.call("build_package", {**build, "optimize": level == 3,
                                 "expected_version_hash": pub["version_hash"], "expected_imports": {}})
            assert result["exports"] == {f"{PACKAGE}.{k}": f"llmlang_source_{pin}" for k, pin in pins.items()}
            assert result["build_inputs"]["generated_source_sha256"] == (
                "884f251179d59a0e1980cea4eb5aad6922dbcc07460fbcb31c2de88fea9fd246")
            run_native_witness(root, result, level, "preflight", driver_source)
            print(store, level, result["build_inputs"]["generated_source_sha256"], flush=True)


def exercise(server, root, raw):
    witness = driver(raw[0])
    assert driver(raw[1]) == witness
    publications = []
    for store in ("file", "sqlite"):
        with session(server, root / ("author-"+store), store) as client:
            refusals(client)
            pub, pins = author(client)
            tables = package_tables(client, PACKAGE)
            print(store, pub["version_hash"], flush=True)
            publications.append((clean_git_package(root / ("git-"+store), pub), pub, pins, tables))
    assert publications[0][2] == publications[1][2]
    a, b = [entry[3] for entry in publications]
    assert a.keys() == b.keys()
    assert all(a[k] == b[k] for k in a if k != "verification_runs")
    for store, data in zip(("sqlite", "file"), publications):
        replay(server, root, store, *data, witness)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    with TemporaryDirectory() as work:
        exercise(Path(sys.argv[1]).resolve(), Path(work), [Path(sys.argv[2]), Path(sys.argv[3])])
