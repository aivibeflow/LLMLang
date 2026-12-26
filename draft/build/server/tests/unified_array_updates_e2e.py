"""Check fixed local array place identity, safety, frame effects and ordinary replay."""
from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local
from unified_cycle_e2e import verify, publish
from unified_duplicates_e2e import create, session
from unified_mutable_scalars_e2e import rule
from unified_scalar_predicates_e2e import PLAIN, counterexample
from unified_size_spelling_e2e import apply, binding, body, digest, function, public_function, size_literal
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness


PACKAGE = "arraywrites"
SIG = "(slot: USize, probe: USize, value: U8) -> U8"
DYNAMIC = """{
    let mut bytes = [10u8; 4];
    if slot < slice::len(bytes) && value < 255u8 {
        bytes[slot] = value;
        bytes[slot] += 1;
    }
    if probe < slice::len(bytes) { return bytes[probe]; }
    return 0u8;
}"""
FRAME = ("(probe >= 4 and result == 0) or "
         "(probe < 4 and slot == probe and value < 255 and result == value + 1) or "
         "(probe < 4 and (slot != probe or value == 255) and result == 10)")


def fixtures():
    source = Path(__file__).with_name("bootstrap_callable_body_e2e.py").read_text()
    def extract(key):
        return re.search(r'"' + key + r'": .*?"(\{[^"]+\})"', source)[1]
    return {
        "fixed": ("(a: I32, b: I32) -> I32", extract("fixed-byte-array"), "result == 1"),
        "flag": ("() -> Bool", extract("fixed-bool-array"), "result == (1 == 1)"),
        "dynamic": (SIG, DYNAMIC, FRAME),
        "guarded": ("(slot: USize, value: U8) -> Bool", """{
            let mut flags = [false; 3];
            if slot < slice::len(flags) {
                flags[slot] = value == 0u8 || 255u8 / value > 0u8;
            }
            return slot < slice::len(flags) && flags[slot];
        }""", "result == (slot < 3)"),
        "mixed": ("(slot: USize, value: U16) -> U8", """{
            let mut bytes = [3u8, 4u8];
            let mut chosen = 0usize;
            if slot < 2usize && value <= 255u16 {
                chosen = slot;
                bytes[chosen] = value as U8;
            }
            return bytes[chosen];
        }""", "(slot < 2 and value <= 255 and result == value) or ((slot >= 2 or value > 255) and result == 3)"),
        "signed": ("(value: I8) -> I8", """{
            let mut cells = [value, 0i8];
            if cells[0] < 127i8 { cells[0] += 1i8; cells[0] -= 1i8; }
            if cells[0] >= -64i8 && cells[0] <= 63i8 {
                cells[0] *= 2i8;
                cells[0] /= 2i8;
            }
            cells[1] = cells[0];
            return cells[1];
        }""", "result == value"),
    }


def inspect(client):
    return client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]


def author(client):
    cases = fixtures()
    ws = apply(client, create(client, PACKAGE), "helper", [
        rule("positive", "result == value", "value > 0"),
        {**function("leaf", "(value: U8) -> U8", "{ return value; }"), "provided_contract": local("positive")},
    ])
    pins = ws["identities"]
    copy = f'call("{pins["leaf"]}", "{pins["positive"]}", bytes[slot])'
    cases["copy"] = ("(slot: USize, value: U8) -> U8", """{
        let mut bytes = [value, 1u8];
        if slot < slice::len(bytes) && bytes[slot] > 0u8 {
            bytes[1usize - slot] = COPY;
        }
        return bytes[1];
    }""".replace("COPY", copy),
        "(slot == 0 and value > 0 and result == value) or ((slot != 0 or value == 0) and result == 1)")
    edits = [PLAIN]
    for key, (signature, text, claim) in cases.items():
        ops = public_function(PACKAGE, key, signature, text)
        token = key + "_contract"
        ops[0]["provided_contract"] = ops[1]["public_contract"] = local(token)
        edits.extend([rule(token, claim), *ops])
    ws = apply(client, ws, "arrays", edits)
    ids = ws["identities"]
    for key, statements in {
        "immutable": "let a = [0u8; 2]; a[slot] = value;",
        "alias": "let mut a = [0u8; 2]; let mut b = a; b[0] = value;",
        "loan": "let mut a = [0u8; 2]; let b = &mut a; b[0] = value;",
        "partial": "let mut a: [U8; 2]; a[0] = value;",
        "recursive": "let mut a = [0u8, a[0]];",
        "unknown": "let a = [0u8; 2]; let b = other[0];",
        "async_array": "let mut a = [value]; a[0] = value;",
        "large": "let a = [0u8; 257];",
        "bad_length": "let a = [0u8; 2]; let n = slice::len(slot);",
        "zero": "let a = [0u8; 0];",
        "heterogeneous": "let a = [0u8, true];",
        "index_width": "let mut a = [0u8; 2]; a[0u64] = value;",
        "value_width": "let mut a = [0u8; 2]; a[0] = 1u16;",
        "compound": "let mut a = [0u8; 2]; a[slot + 1usize] += 1u8;",
        "repeat_call": "let a = [value + 1u8; 4];",
        "stale": "let mut bytes = [value]; bytes[slot] = " + copy.replace(pins["positive"], ids["plain"]) + ";",
        "range": "let mut a = [0u8; 2]; a[1] = 256;",
    }.items():
        sig = "async " + SIG if key == "async_array" else SIG
        bad = {**function(key, sig, "{ " + statements + " return value; }"), "provided_contract": ids["plain"]}
        error = apply(client, ws, key, [bad], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
        assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    alternate = DYNAMIC.replace("bytes[slot] += 1;", "// same\n bytes[slot] = bytes[slot] + 1u8;")
    alternate = alternate.replace("bytes", "storage").replace("[10u8; 4]", "[10u8,10u8,10u8,10u8]")
    edit = {**function("same", SIG, alternate), "provided_contract": ids["dynamic_contract"]}
    ws = apply(client, ws, "same", [edit])
    assert ws["identities"]["same"] == ids["dynamic"]
    report = verify(client, ws)["report"]["report"]
    assert report["status"] == "VERIFIED", report
    pub = publish(client, ws)
    tables = inspect(client)
    rows = tables["functions"]
    for pin, row in rows.items():
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert pin == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"]})
    cell = dict(kind="index", base=binding(2), index=size_literal(2))
    expected = body(["i32", "i32"], "i32", dict(kind="integer_conversion", source="u8",
                    target="i32", mode="proof", operand=cell))
    def byte(n):
        return dict(kind="integer", ty="u8", value=str(n))
    expected["body"]["statements"][:0] = [
        dict(kind="let", id=2, ty="[U8; 4]", initializer=dict(kind="array_literal", length=4, elements=[byte(0)] * 4)),
        dict(kind="assign", place={**cell, "kind": "element"}, value=byte(1))]
    assert rows[ids["fixed"]]["semanticBody"] == expected, rows[ids["fixed"]]
    assert "let mut bytes =" in rows[ids["dynamic"]]["canonicalBody"]
    reopened = client.call("open_workspace", {"package_name": PACKAGE})
    reparse = [{**function(key, sig, rows[ids[key]]["canonicalBody"]), "provided_contract": ids[key + "_contract"]}
               for key, (sig, _, _) in cases.items()]
    again = apply(client, reopened, "reparse", reparse)
    assert all(again["identities"][key] == ids[key] for key in cases)
    variants = [DYNAMIC.replace("[slot] = value", "[probe] = value"),
                DYNAMIC.replace("10u8; 4", "10u8; 5"), DYNAMIC.replace("+= 1;", "-= 1;")]
    changed = apply(client, again, "identity", [{**edit, "id": f"change{i}", "canonical_body": text}
                                               for i, text in enumerate(variants)])
    assert len(set(changed["identities"].values()) | {ids["dynamic"]}) == 4
    print("verified", pub["version_hash"], rows[ids["fixed"]]["bodyHash"])
    return pub, tables


def negatives(client):
    for package, source in {
        "readpast": "{ let a = [0u8; 2]; return a[2]; }",
        "writepast": "{ let mut a = [0u8; 2]; if slot == 2usize { a[slot] = value; } return value; }",
        "wronglength": """{
            let mut a = [0u8; 2]; let b = [0u8; 3];
            if slot < slice::len(b) { a[slot] = value; }
            return value;
        }""",
        "order": "{ let mut a = [0u8; 2]; a[2] = value / 0u8; return value; }",
    }.items():
        ws = apply(client, create(client, package), "range", [PLAIN, *public_function(package, "test", SIG, source)])
        witness = counterexample(client, ws, "array-bounds")
        assert (witness["index"], witness["length"]) == (2, 2), witness
    for package, source, kind in [
        ("overflow", "{ let mut a = [value]; a[0] += 1u8; return a[0]; }",
         "ArithmeticOverflow"),
        ("wrongframe", """{
            let mut a = [10u8; 4];
            if slot < 4usize && value < 255u8 { a[0] = value; a[0] += 1; }
            if probe < 4usize { return a[probe]; } return 0u8;
        }""", None),
    ]:
        claim = FRAME if kind is None else "result == value + 1"
        ws = apply(client, create(client, package), "error", [
            rule("plain", claim), *public_function(package, "test", SIG, source)])
        witness = counterexample(client, ws, "body-postcondition")
        assert witness["observed_outcome"]["error"] == kind
        if kind:
            assert witness["arguments"]["value"] == 255
        else:
            inputs = witness["arguments"]
            slot, probe, value = (inputs[k] for k in ("slot", "probe", "value"))
            assert slot != 0 and slot < 4 and probe in (0, slot) and value < 255
            expected = value + 1 if probe == slot else 10
            assert witness["observed_outcome"]["value"] != expected
    assert {p["name"] for p in client.call("inspect_spg", {})["packages"]} == {PACKAGE}
    print("six confirmed array failure witnesses")


def native(root, built, level):
    def symbol(key):
        return "llmlang_native::" + built["exports"][PACKAGE + "." + key]
    run_native_witness(root, built, level, "array", f"""
fn main() {{
    assert_eq!({symbol("fixed")}(1, 2).unwrap(), 1);
    assert!({symbol("flag")}().unwrap());
    let indices = [0u64, 1, 2, 3, 4, u64::MAX];
    for slot in indices {{
        for value in 0u8..=255 {{
            assert_eq!({symbol("copy")}(slot, value).unwrap(), if slot == 0 && value > 0 {{ value }} else {{ 1 }});
            assert_eq!({symbol("guarded")}(slot, value).unwrap(), slot < 3);
            for probe in indices {{
                let expected = if probe >= 4 {{ 0 }} else if slot == probe && value < 255 {{ value + 1 }} else {{ 10 }};
                assert_eq!({symbol("dynamic")}(slot, probe, value).unwrap(), expected);
            }}
        }}
        for value in 0u16..=65535 {{
            let expected = if slot < 2 && value <= 255 {{ value as u8 }} else {{ 3 }};
            assert_eq!({symbol("mixed")}(slot, value).unwrap(), expected);
        }}
    }}
    for byte in -128i8..=127 {{
        assert_eq!({symbol("signed")}(byte).unwrap(), byte);
    }}
}}
""")


def exercise(binary, root):
    versions = []
    for store in ("file", "sqlite"):
        with session(binary, root / ("author-" + store), store) as client:
            pub, tables = author(client)
            negatives(client)
            package = clean_git_package(root / ("published-" + store), pub)
            versions.append((pub["version_hash"], tables, package))
    assert versions[0][0] == versions[1][0]
    assert versions[0][1]["functions"] == versions[1][1]["functions"]
    for store, (version, tables, package) in zip(("sqlite", "file"), versions):
        state = root / store
        with session(binary, state, store) as client:
            restored = client.call("import_package", {"path": str(package)})
            assert restored["version_hash"] == version and restored["verification_status"] == "unchecked"
        with session(binary, state, store) as client:
            assert inspect(client) == tables
            ws = client.call("open_workspace", {"package_name": PACKAGE})
            assert verify(client, ws)["report"]["report"]["status"] == "VERIFIED"
            for level in (0, 3):
                built = client.call("build_package", {"package_name": PACKAGE,
                                    "target": "linux-x86_64", "optimize": bool(level)})
                native(root, built, level)
            print(store, "cross-restored, verified, executed at O0/O3")


if __name__ == "__main__":
    with TemporaryDirectory() as root:
        exercise(Path(sys.argv[1]).resolve(), Path(root))
