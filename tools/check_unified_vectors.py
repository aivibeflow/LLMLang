"""Reproduce the U017 / AG-7 hashes without the Rust implementation.

Run this script and the unified_vectors tests of the unified_profile Rust
integration suite. Both compare against the same fixed file. --emit writes
a candidate to stdout for explicit review, never changing the fixture.
The input is complete_unified_package() plus unselected scope and I64 rows.
"""

import argparse
import difflib
import hashlib
import json
from pathlib import Path
import sys


FIXTURE = Path(__file__).resolve().parents[1] / "draft/build/library/tests/support/unified_vectors.json"
EDITION = "2.5.8.1.1"
REGISTRY = "455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6"
CONTRACT = "aa" * 32
ABI = "linux-x86_64-sysv"


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"),
                      allow_nan=False).encode("utf-8")


def digest(domain, value):
    return hashlib.sha256(domain.encode("ascii") + b"\0" + canonical(value)).hexdigest()


def varint(number):
    data = bytearray()
    while number >= 128:
        data.append((number & 127) | 128)
        number >>= 7
    data.append(number)
    return bytes(data)


def field(tag, value):
    """The length-delimited subset of spg.proto. Empty optional strings are present."""
    if isinstance(value, str):
        value = value.encode("utf-8")
    return varint(tag * 8 + 2) + varint(len(value)) + value


def integer(tag, value):
    return varint(tag << 3) + varint(value)


def stored_value(value):
    """Encode the storage.proto arms used by the AST fixtures below."""
    if isinstance(value, dict):
        children = (field(1, name) + stored_value(child) for name, child in sorted(value.items()))
        return integer(9, 1) + b"".join(field(10, child) for child in children)
    if isinstance(value, list):
        return integer(8, 1) + b"".join(field(10, stored_value(child)) for child in value)
    if isinstance(value, str):
        return field(7, value)
    if type(value) is int and value >= 0:
        return integer(5, value)
    raise ValueError(f"unsupported fixture value: {value!r}")


def wire_ast(ast):
    arm, tag = ("body", 2) if "body" in ast else ("foreign", 3)
    return integer(1, ast["encoding_version"]) + field(tag, stored_value(ast[arm]))


def record(key, row, wire):
    return {
        "key": key,
        "content_hash": digest("llmlang-spg-content/v1", {"content": row, "key": key}),
        "protobuf_sha256": hashlib.sha256(wire).hexdigest(),
    }


def scalar(number):
    return {"encoding_version": 1, "body": {"parameters": [], "result": "i64",
            "statements": [{"kind": "return", "value": {"kind": "i64", "value": number}}]}}


def signature_hash(text):
    parts = ("llmlang-function-signature/v2", EDITION, "sha256:" + REGISTRY, text)
    return hashlib.sha256("\0".join(parts).encode("ascii")).hexdigest()


def function(signature, ast, arch="", os="", contract=CONTRACT, named=None):
    body = digest("llmlang-semantic-ast/v1", ast)
    identity = {"function_signature_hash": signature, "body_hash": body,
                "provided_contract_hash": contract}
    if arch or os:
        identity.update(arch=arch, os=os)
    impl = digest("llmlang-implementation/v2", identity)
    row = dict(identity, impl_hash=impl, canonical_body=ast, arch=arch, os=os)
    wire = field(1, impl) + field(2, signature)
    if named is None:
        wire += field(3, wire_ast(ast))
    wire += field(4, body) + field(5, contract) + field(6, arch) + field(7, os)
    if named is not None:
        # Named functions store the canonical text instead of the AST on the wire.
        row["named_text"] = named
        wire += field(8, integer(1, named["version"]) + field(2, named["text"])
                      + field(7, named["scalar_signature"]) + field(10, named["record_constructor_type_hash"]))
    return dict(record(impl, row, wire), body_hash=body)


def constructor(structure, type_hash, contract, family, port):
    signature = "() -> " + canonical({"struct_impl_hash": structure}).decode()
    fields = [{"name": name, "ty": "u16", "value": {"kind": "integer", "ty": "u16", "value": str(value)}}
              for name, value in (("family", family), ("port", port))]
    literal = {"kind": "record_literal", "type_hash": type_hash, "fields": fields}
    ast = {"encoding_version": 1, "body": {"parameters": [], "result": "Record_" + type_hash,
           "statements": [{"kind": "return", "value": literal}]}}
    text = f"{{\n    return Record_{structure} {{ family: {family}u16, port: {port}u16 }};\n}}"
    named = dict(version=1, text=text, scalar_signature=signature, record_constructor_type_hash=type_hash)
    return function(signature_hash(signature), ast, "x86_64", "linux", contract, named)


def capture(mode, callee):
    # The outer binder is 0. A shadowing local, 1, disappears before the
    # closure captures the outer binder and calls an exact implementation.
    outer = {"kind": "binding", "id": 0}
    signature = {"parameters": ["i64"], "result": "i64"}
    call = {"kind": "direct_call", "arguments": [outer], "signature": signature,
            "reference": {"impl_hash": callee, "required_contract_hash": "22bb" * 16}}
    closure = {"kind": "closure", "captures": [{"id": 0, "mode": mode}],
               "parameters": [], "result": "i64", "statements": [{"kind": "return", "value": call}]}
    local = {"kind": "let", "id": 1, "ty": "i64", "initializer": outer}
    body = dict(signature, statements=[{"kind": "block", "statements": [local]},
                                       {"kind": "discard", "value": closure},
                                       {"kind": "return", "value": outer}])
    return digest("llmlang-semantic-ast/v1", {"encoding_version": 1, "body": body})


def publication(signature, impl):
    interface = digest("llmlang-server-interface-v2", {
        "name": "example.I", "public_contract_hash": CONTRACT, "function_signature_hash": signature})
    declaration = {"name": "example.Address", "parents": [], "copy_policy": "copyable",
                   "fields": [{"name": "family", "type": "U16"}, {"name": "port", "type": "U16"}]}
    structure = digest("llmlang-structure-declaration/v2", [declaration])
    profile = {"abi": ABI, "version": 1}
    geometry = {"alignment": 2, "array_stride": 4, "field_offsets": [0, 2],
                "size": 4, "internal_padding": [], "trailing_padding": 0}
    layout = digest("llmlang-structure-layout/v2", [structure, profile, geometry])
    type_hash = digest("llmlang-structure-type/v3", [layout])
    constant = digest("llmlang-constant/v1", [
        "example.LIMIT", {"kind": "literal", "type": "U64", "value": "7"}])
    plain = digest("llmlang-spg-content/v1", {
        "key": "llmlang-server-contract-v3",
        "content": {"kind": "function", "state_signature": None, "language_version": EDITION,
                    "language_component_registry_digest": "sha256:" + REGISTRY, "rules": []},
    })
    constructors, statics = [], []
    for name, family, port in (("address", 0, 0), ("backup", 10, 1)):
        init = constructor(structure, type_hash, plain, family, port)
        constructors.append(init)
        call = f'call("{init["key"]}", "{plain}")'
        statics.append({"name": name, "content_hash": digest("llmlang-spg-content/v1", {
            "key": canonical(["example.pkg", name]).decode(),
            "content": {"name": name, "struct_impl_hash": structure, "canonical_initializer": call},
        })})
    slots = ["shared_library_only", "static_library_only", "native_package",
             "static_library_first", "shared_library_first"]
    binding = {"interface_hash": interface, "impl_hash": impl, "arch": "", "os": "linux"}
    structure_binding = {"structure_name": declaration["name"], "target_abi_profile": profile,
                         "type_hash": type_hash}
    export = {"interface_hash": interface, "declaration": {"abi": ABI, "symbol": "llmlang_c_f"}}
    roots = [{"kind": "entry_point", "impl_hash": impl},
             {"kind": "constant", "constant_hash": constant}]
    manifest = {
        "profile": EDITION, "implementations": sorted([impl] + [c["key"] for c in constructors]), "interfaces": [interface],
        "bindings": [binding], "structure_bindings": [structure_binding], "exports": [export],
        "imports": [{"library": "exact." + kind, "type": kind} for kind in sorted(slots)],
        "constants": [constant], "structures": [structure], "static_variables": sorted(statics, key=lambda row: row["name"]),
        "contract_requests": [{"contract_hash": h, "user_request_texts": []} for h in sorted([CONTRACT, plain])],
        "roots": sorted(roots, key=canonical),
    }
    version = digest("llmlang-selected-publication/v1", manifest)
    # ExactStructureBindingRecord contains a nested TargetAbiProfile.
    # Its second field is uint64 (wire type 0).
    target = field(1, ABI) + integer(2, profile["version"])
    # This fixture has one binding, one structure binding, one export,
    # two contracts with no request text and two roots. Keep the reference
    # independent of generated schema code and Rust serialization.
    declaration_wire = field(1, ABI) + field(2, export["declaration"]["symbol"])
    root_fields = {"entry_point": (1, "impl_hash"), "constant": (4, "constant_hash")}
    roots_wire = b""
    for root in manifest["roots"]:
        tag, name = root_fields[root["kind"]]
        roots_wire += field(12, field(tag, root[name]))
    selection = (
        field(1, EDITION) + b"".join(field(2, h) for h in manifest["implementations"]) + field(3, interface)
        + field(4, field(1, interface) + field(2, "") + field(3, "linux") + field(4, impl))
        + field(5, field(1, declaration["name"]) + field(2, target) + field(3, type_hash))
        + b"".join(field(6, field(1, slot["library"]) + field(2, slot["type"]))
                   for slot in manifest["imports"])
        + field(7, field(1, interface) + field(2, declaration_wire))
        + field(8, constant) + field(9, structure)
        + b"".join(field(11, field(1, r["contract_hash"])) for r in manifest["contract_requests"]) + roots_wire
        + b"".join(field(13, field(1, h["name"]) + field(2, h["content_hash"])) for h in manifest["static_variables"])
    )
    return constructors, {
        "versions": record(version, {"version_hash": version, "selected_manifest": manifest},
                           field(1, version) + field(2, selection)),
        "bindings": record(f"{version}:{interface}::linux", dict(binding, version_hash=version),
                           field(2, version) + field(3, interface) + field(4, impl) +
                           field(6, "") + field(7, "linux")),
        "structure_bindings": record(
            f"{version}:example.Address:{ABI}:1", dict(structure_binding, version_hash=version),
            field(2, version) + field(3, "example.Address") + field(7, target) + field(8, type_hash)),
        "exports": record(f"{version}:{interface}", dict(export, version_hash=version),
                          field(1, version) + field(2, interface) +
                          field(3, declaration_wire)),
    }


def vectors():
    signature = signature_hash("() -> I64")
    foreign = {"encoding_version": 1, "foreign": {"symbol": "write", "callingConvention": "C",
               "library": "exact.shared_library_only", "type": "shared_library_only"}}
    functions = [function(signature, scalar(42), arch, os) for arch, os in (
        ("", ""), ("x86_64", ""), ("", "linux"), ("x86_64", "linux"), ("aarch64", "macos"))]
    functions.append(function(signature, foreign, "x86_64", "linux"))
    functions.append(function(signature, scalar((1 << 63) - 1)))
    constructors, stamped = publication(signature, functions[0]["key"])
    return {
        "captures": {"shared": capture("shared", "11aa" * 16),
                     "owned": capture("owned", "11aa" * 16),
                     "repinned": capture("shared", "33cc" * 16)},
        "functions": sorted(functions + constructors, key=lambda row: row["key"]),
        **stamped,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--emit", action="store_true", help="print reference vectors for review")
    args = parser.parse_args()
    computed = json.dumps(vectors(), indent=2, sort_keys=True) + "\n"
    if args.emit:
        print(computed, end="")
        return
    stored = FIXTURE.read_text(encoding="utf-8")
    if stored != computed:
        sys.stderr.writelines(difflib.unified_diff(
            stored.splitlines(True), computed.splitlines(True), "fixed vectors", "Python reference"))
        raise SystemExit(1)
    print("Unified function, version, stamped record and capture vectors agree with Python.")


if __name__ == "__main__":
    main()
