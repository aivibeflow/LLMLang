"""Check individual recognizers through their published native entry points."""

import argparse
import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from framing_contract_pins import PINS
from unified_framing_dispatch_e2e import (
    BUILD, DIRECT, FRAMING, PLAIN, PORTABLE, apply, create, function, graph_session,
    inputs, linux_providers, name, package_tables, proof, public_function, publish,
    retain_open, verify,
)
from unified_record_program_e2e import field
from unified_stdlib_vector_e2e import run_native_witness

KEYS = ("a80b", "51a0", "b137", "ac88", "3043", "4999", "d164", "a4a6",
        "445c", "4e81", "fec6", "dcba", "c0c6")


def encode(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()


def content(domain, material):
    return hashlib.sha256(domain + b"\x002.5.8.1.1\x00" + material).hexdigest().encode()


def witness(work, built):
    # Construct the declaration, its wire image and both identities
    # independently of the LLMLang parser and its printable helper.
    types = ["I32"]
    members = encode(types)
    shape = content(b"llmlang-structure-shape/v1", encode(["struct", types]))
    identity = content(b"llmlang-structure-type/v2", encode([shape.decode(), types]))
    token = field(10, b"I32")
    data = field(10, b"stdlib.X") + field(18, field(10, b"x") + field(18, token)) + field(34, b"copyable")
    declaration = dict(name="stdlib.X", fields=[dict(name="x", type="I32")], copy_policy="copyable", parents=[])
    key = content(b"llmlang-structure-declaration/v1", encode([identity.decode(), declaration]))
    wire = field(18, key) + field(26, identity) + field(42, data)
    row = dict(canonical_declaration=declaration, struct_impl_hash=key.decode(), type_hash=identity.decode())
    record = field(18, identity) + field(26, shape) + field(34, b"struct") + field(42, token)
    expected = dict(aggregate_kind="struct", identity_hash=shape.decode(), ordered_member_types=types,
                    type_hash=identity.decode())
    enum = field(18, field(18, field(10, b"Foo") + field(18, bytes([5]))))
    variant = dict(copy_policy="copyable", kind="enum", variants=[dict(name="Foo", payload=["I64"])])
    program = ['fn main() {']

    def check(key, args, want):
        values = [str(a).lower() if isinstance(a, bool) else '&' + str(list(a)) for a in args]
        program.append(f'assert_eq!(active_{key}({",".join(values)}).unwrap().as_slice(), &{list(want)}[..], "{key}");')

    check("ac88", [b"domain", b"abc"], content(b"domain", b"abc"))
    check("3043", [members, identity], shape)
    check("3043", [members, shape], b"")
    for tag, args, answer in [
        ("4e81", [enum], variant), ("fec6", [data, identity], declaration),
        ("dcba", [wire, True], row), ("dcba", [record, False], expected),
    ]:
        check(tag, args, encode(answer))
        check(tag, [args[0][:-1], *args[1:]], b"")
    program.append(r'''
    // The shape stream has 48 bytes of overhead, the type stream
    // 105. A failed type digest must never validate an empty key.
    let large = vec![65u8; 6_291_968 - 48];
    assert!(active_3043(&large, b"").unwrap().is_empty());
    for n in 0..=129 {
        let mut label = vec![b'a'; n];
        label.push(34);
        assert_eq!(active_51a0(&label).unwrap() as usize, if n <= 128 {n} else {0});
    }
    for bad in [b".\"".as_slice(), b"..\"", b"bad+\"", b"no-quote"] {
        assert_eq!(active_51a0(bad).unwrap(), 0);
    }
    for a in 0..=255u8 {
        for b in 0..=255u8 {
            for input in [&[a,b][..], &[a,b,128][..], &[a,b,128,191][..]] {
                assert_eq!(active_a80b(input).unwrap(), std::str::from_utf8(input).is_ok());
            }
        }
    }
    let mut record = vec![18,64];
    record.extend([b'a';64]);
    record.extend([26,3,224,160,128]);
    let mut locations = [0u8;48];
    assert!(active_c0c6(&record,6,&mut locations).unwrap());
    assert_eq!(&locations[..16], &[2,0,0,0,64,0,0,0,68,0,0,0,3,0,0,0]);
    record[69] = 159;
    assert!(!active_c0c6(&record,6,&mut locations).unwrap());
}''')
    source = "\n".join(program)
    for key in KEYS:
        source = source.replace("active_" + key, "llmlang_native::" + built["exports"][FRAMING + "." + name(key)])
    run_native_witness(work, built, 0, "recognition", source)


def exercise(client, work, catalog):
    _, requirements, _ = linux_providers(client, catalog)
    draft = apply(client, create(client, FRAMING), "provider", requirements)
    draft, options = retain_open(client, draft, package_tables(client, "stdlib"))
    draft = apply(client, draft, "contracts", [op for op in proof.contracts() if op["id"][5:] in KEYS])
    rules = {k: draft["identities"]["rule_" + k] for k in KEYS}
    changes = [PLAIN]
    for index, key in enumerate(KEYS):
        signature, text = inputs(key, PINS, options)
        source = proof.repin(DIRECT, proof.guarded(key, text), PINS, rules)
        label = name(key)
        ops = public_function(FRAMING, label, signature, source) if key in PORTABLE else function(label, signature, source)
        ops[0]["id"] = ops[2]["implementation"]["local"] = f"row_{index:03d}"
        ops[0]["provided_contract"] = ops[1]["public_contract"] = rules[key]
        changes.extend(ops)
    draft = apply(client, draft, "recognition", changes)
    assert all(draft["identities"][f"row_{i:03d}"] == PINS[k] for i, k in enumerate(KEYS))
    checked = verify(client, draft)
    checks = checked["report"]["report"]["sequence_checks"]
    assert all(x["status"] == "VERIFIED" for x in checks)
    assert {x["implementation_hash"] for x in checks if x["kind"] == "body_conformance"} >= {PINS[k] for k in KEYS}
    published = publish(client, draft)
    built = client.call("build_package", {**BUILD, "optimize": False, "package_name": FRAMING,
                                          "expected_version_hash": published["version_hash"]})
    witness(work, built)
    print("recognition", published["version_hash"], built["verification_status"], flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("catalog", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        with graph_session(args.server.resolve(strict=True), Path(tmp) / "state", "file") as client:
            exercise(client, Path(tmp), args.catalog.resolve(strict=True))
