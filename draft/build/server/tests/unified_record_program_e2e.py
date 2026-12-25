"""Publish the four shared record renderers, then replay a clean checkout."""

import argparse
from hashlib import sha256
import json
import re
from pathlib import Path
from tempfile import TemporaryDirectory

from byte_record_sources import LEVELS, PINS, active
from unified_byte_builder_e2e import providers
from unified_framing_vector_e2e import (
    BUILD, FRAMING, PLAIN, apply, clean_git_package, create, digest, function,
    historical_sources, public_function, publish, raw, run_native_witness, session, verify,
)


NAMES = {"b287": "constant", "b8c5": "rule", "dcba": "structure", "fec6": "declaration"}


PAIRS = {
    "fec6": ("9211c16bf710ae0d959bc0a784bd1444fdb213ec5065c32f87c2f22aa66becde",
             "3860932fe13769c462b80946d5925fde917ad9d3aef624544178b2ead4b44afe"),
    "b287": ("78c46fc939046be222718353b59b4de0b20bc566ec34f55e49286f1eae421eb6",
             "7fe13a8c77e1b2a53ac52878425aee28a9bea098f6516f90ce50e4ef2a07eda3"),
    "dcba": ("2b1ec2d7cb968dab7c3a266b6a0d0c8407ac21fbddd75416de08cce57b4652a8",
             "c0fcfb8ce4bf58b122ea6c2fe5b26e55fb48d39f11bf771c0cfe8b6083a6b76f"),
    "b8c5": ("b4c4f6be7da5a6dc53576221937f6081f7bfd5c82af6b7c1ee217de5b63e5a66",
             "c8cbae7a79fcd17c4e033337683e5491af93b5a392bd7e8ec76f7c9f7a9d2456"),
}


def name(key):
    return NAMES.get(key, "helper_" + key)


def linux_providers(client, catalog):
    from bootstrap_current_unified_regenerate import OPEN_STDLIB, OPEN_SYSCALLS, io
    from bootstrap_current_dependency_e2e import restore
    from unified_byte_builder_e2e import vector_requirements
    from unified_framing_vector_e2e import vector_sources
    from unified_first_block_e2e import package_tables

    saved = json.loads((catalog / "replay.json").read_bytes())
    assert saved["schema"] == "llmlang-first-block-regeneration/v1" and saved["target"] == io.TARGET
    graph = {}
    for package, pin in (("builtin", "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc"),
                         ("syscalls", OPEN_SYSCALLS), ("stdlib", OPEN_STDLIB)):
        row = saved["publications"][package]
        path = catalog / "packages" / package / "@unified"
        assert row["version_hash"] == pin and row["archive_files"] == io.archive_files(path)
        assert row["imports"] == {name + ":native_package": item["version_hash"] for name, item in graph.items()}
        graph[package] = dict(row, package_name=package, package_path=path)
    restore(client, graph)
    tables = package_tables(client, "stdlib")
    pins = {}
    for name in ("to_vec", "extend_from_slice", "push_value"):
        api, = (row for row in tables["interfaces"].values() if row["name"] == "stdlib." + name)
        candidates = [r for r in tables["bindings"].values() if r["interfaceHash"] == api["interfaceHash"]
                      and (r["arch"], r["os"]) in (("", ""), ("x86_64", "linux"))]
        pins[name], = [r["implHash"] for r in candidates if r["arch"]] or [r["implHash"] for r in candidates]
    api, = (row for row in tables["interfaces"].values() if row["name"] == "stdlib.push_value")
    signature = tables["function_signatures"][api["functionSignatureHash"]]["functionSignatureContent"]
    rules = [dict(kind=r["kind"], predicate=r["predicate"]["expression"])
             for r in tables["contract_rules"].values() if r["contractHash"] == api["publicContractHash"]]
    return tuple(graph.values()), vector_requirements(graph["stdlib"], vector_sources(), signature, rules), pins


def author(client, catalog=None):
    if catalog is None:
        builtin, stdlib, requirements, selected = providers(client)
        base = (builtin, stdlib)
    else:
        base, requirements, selected = linux_providers(client, catalog)
    project = apply(client, create(client, FRAMING), "vector-requirements", requirements)
    project, pins = stage_records(client, project)
    verify(client, project)
    package = publish(client, project)
    records = raw(client, FRAMING)
    assert set(records) == set(pins.values())
    check_records(records, pins)
    return (*base, package), records, selected


def stage_records(client, project):
    pins = {}
    for i, level in enumerate(LEVELS):
        changes = [PLAIN]
        for key in level:
            _, signature, body = active(key, pins)
            if key in ("b137", "1d23", "a80b"):
                changes.extend(public_function(FRAMING, name(key), signature, body))
            else:
                changes.extend(function(name(key), signature, body))
        project = apply(client, project, f"record-level-{i}", changes)
        for key in level:
            pins[key] = project["identities"][name(key)]
        print("staged", level, flush=True)
    for key, before, after in (
        ("445c", "start > end || ", ""),
        ("b287", "slice::len(record) < 66", "slice::len(record) < 65"),
        ("fec6", "count += 1", "count += 0"),
        ("dcba", pins["fec6"], pins["d164"]),
        ("b8c5", pins["8506"], PINS["8506"]),
    ):
        _, signature, body = active(key, pins)
        mutant = body.replace(before, after, 1)
        assert mutant != body
        error = apply(client, project, "bad-" + key,
                      [PLAIN, *function("bad", signature, mutant)], succeeds=False)
        assert error["code"] in ("ValidationFailed", "InvalidArguments"), error
    return project, pins


def check_records(records, pins):
    for key, pin in pins.items():
        row = records[pin]
        original, signature, body = active(key, pins)
        assert row["canonicalTextVersion"] == 1
        assert row["providedContractHash"] == original["providedContractHash"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        identity = dict(body_hash=row["bodyHash"], function_signature_hash=row["functionSignatureHash"],
                        provided_contract_hash=row["providedContractHash"])
        if row["arch"]:
            identity.update(arch=row["arch"], os=row["os"])
        assert pin == digest("llmlang-implementation/v2", identity)
        if key in NAMES:
            assert (pin, row["bodyHash"]) == PAIRS[key]
            assert row["functionSignatureHash"] == original["functionSignatureHash"]
            assert row["semanticBody"]["body"]["kind"] == "checked_byte_program"
            bindings = r"\blet\s+(?:mut\s+)?(\w+)"
            names = re.findall(bindings, body)
            assert names and names == re.findall(bindings, row["canonicalBody"]), key
            assert {r["reference"]["impl_hash"] for r in row["scalarReferences"]} == {
                p for p in pins.values() if p in body}
            print(key, pin, row["bodyHash"], flush=True)


def exercise(server, stage0, work, catalog=None):
    historical = historical_sources(stage0, work, record_pins=PINS)
    target = {**BUILD, "package_name": FRAMING, "optimize": False}
    with session(server, work / "author") as client:
        packages, records, selected = author(client, catalog)
        receipt = client.call("build_package", {
            **target, "expected_version_hash": packages[-1]["version_hash"],
        })["build_inputs"]
    checkouts = [(p, clean_git_package(work / p["package_name"], p)) for p in packages]
    with session(server, work / "cold", "sqlite") as client:
        for p, path in checkouts:
            restored = client.call("import_package", {"path": str(path)})
            assert restored["version_hash"] == p["version_hash"]
        assert raw(client, FRAMING) == records
        built = client.call("build_package", {**target, "expected_build_inputs": receipt})
        assert built["build_inputs"] == receipt
        bindings = {binding["impl_hash"] for binding in receipt["bindings"]}
        assert {selected[k] for k in ("to_vec", "extend_from_slice", "push_value")} <= bindings
        witness(work, built, historical[0])
        print("recovered", packages[-1]["version_hash"], receipt["generated_source_sha256"], flush=True)


def encoded(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def field(tag, data):
    assert len(data) < 128
    return bytes((tag, len(data))) + data


def vectors():
    def identity(domain, value):
        return sha256(domain + b"\x002.5.8.1.1\0" + encoded(value)).hexdigest()

    shape = identity(b"llmlang-structure-shape/v1", ["struct", ["U8"]])
    key = identity(b"llmlang-structure-type/v2", [shape, ["U8"]])
    member = field(10, b"U8")
    decl = dict(copy_policy="copyable", fields=[dict(name="payload", type="U8")],
                name="stdlib.Sample", parents=[])
    data = (field(10, b"stdlib.Sample") + field(18, field(10, b"payload") + field(18, member))
            + field(34, b"copyable"))
    yield "declaration", (data, key.encode()), decl, key
    row = field(18, key.encode()) + field(26, shape.encode()) + field(34, b"struct") + field(42, member)
    yield "structure", (row, False), dict(aggregate_kind="struct", identity_hash=shape,
                                         ordered_member_types=["U8"], type_hash=key), key
    impl = identity(b"llmlang-structure-declaration/v1", [key, decl])
    row = field(18, impl.encode()) + field(26, key.encode()) + field(42, data)
    yield "structure", (row, True), dict(canonical_declaration=decl, struct_impl_hash=impl, type_hash=key), impl
    shape = identity(b"llmlang-structure-shape/v1", ["struct", ["I32"]])
    key = identity(b"llmlang-structure-type/v2", [shape, ["I32"]])
    decl = dict(cleanup="dispose", copy_policy="forbidden", fields=[dict(name="fd", type="I32")],
                name="stdlib.File", parents=[], resource=dict(field="fd", profile="linux_file_descriptor"))
    data = (field(10, b"stdlib.File") + field(18, field(10, b"fd") + field(18, field(10, b"I32")))
            + field(34, b"forbidden") + field(50, b"dispose")
            + field(58, field(10, b"fd") + field(18, b"linux_file_descriptor")))
    yield "declaration", (data, key.encode()), decl, key
    for kind in ("ensures", "error_declaration", "error_guard"):
        rule = dict(kind=kind)
        payload = field(34, kind.encode())
        if kind != "ensures":
            rule["error_label"] = "ArithmeticOverflow"
            payload += field(42, b"ArithmeticOverflow")
        if kind != "error_declaration":
            rule["predicate"] = 'x == "a"'
            payload += field(50, field(18, rule["predicate"].encode()))
        content = encoded(dict(content=rule, key="llmlang-server-rule-v1"))
        key = sha256(b"llmlang-spg-content/v1\0" + content).hexdigest()
        contract = "a" * 64
        row = field(18, contract.encode()) + field(26, key.encode()) + payload
        yield "rule", (row,), dict(rule, contract_hash=contract, rule_hash=key), key
    for symbol, value, payload in (
        ("syscalls.TEST", dict(kind="literal", type="U16", value="42"), bytes([10, 4, 8, 7, 32, 42])),
        ("syscalls.MIN", dict(kind="literal", type="I32", value="-2147483648"),
         bytes([10, 8, 8, 4, 24, 255, 255, 255, 255, 15])),
        ("stdlib.Count", dict(copy_policy="copyable", kind="enum", variants=[
            dict(name="Delta", payload=["I64"]), dict(name="Total", payload=["U64"])]),
         field(18, field(18, field(10, b"Delta") + field(18, b"\x05"))
               + field(18, field(10, b"Total") + field(18, b"\x09")))),
        ("stdlib.Example", dict(copy_policy="copyable", kind="enum", variants=[dict(name="First", payload=[])]),
         field(18, field(18, field(10, b"First")))),
    ):
        key = sha256(b"llmlang-constant/v1\0" + encoded([symbol, value])).hexdigest()
        row = field(18, key.encode()) + symbol.encode() + payload
        fields = b"".join(x.to_bytes(4, "little") for x in (0, 0, 66, len(symbol), 66 + len(symbol), len(payload)))
        yield "constant", (row, fields, symbol.startswith("stdlib.")), dict(
            canonical_declaration=value, constant_hash=key, name=symbol), key


def witness(work, built, historical):
    checks = ["extern crate llmlang_historical as old;", "fn main() {"]
    for name, args, expected, key in vectors():
        symbol = built["exports"][f"{FRAMING}.{name}"]
        for valid in (True, False):
            inputs = [a if valid or isinstance(a, bool) else a.replace(key.encode(), b"0" * 64) for a in args]
            assert valid or tuple(inputs) != args
            operands = ",".join(str(a).lower() if isinstance(a, bool) else f"&{list(a)}" for a in inputs)
            result = list(encoded(expected)) if valid else []
            checks.extend([
                f"assert_eq!(old::{name}({operands}).as_slice(), &{result});",
                f"assert_eq!(llmlang_native::{symbol}({operands}).unwrap().as_slice(), &{result});",
            ])
    constant = built["exports"][f"{FRAMING}.constant"]
    checks.extend([f"assert!(llmlang_native::{constant}(&[], &[], false).unwrap().is_empty());", "}"])
    run_native_witness(work, built, 0, "record_program", "\n".join(checks), historical=historical)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("stage0", type=Path)
    parser.add_argument("--linux-catalog", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as root:
        exercise(args.server.resolve(strict=True), args.stage0.resolve(strict=True), Path(root),
                 args.linux_catalog.resolve(strict=True) if args.linux_catalog else None)
