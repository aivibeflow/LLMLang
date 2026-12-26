"""Publish and restore the compiler's token scanner with a Boolean byte match."""

import argparse
import json
import os
import re
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_decimal_reference import decimal_hash
from bootstrap_operand_guard_reference import operand_guard_hash
from bootstrap_read_reference import quoted_hash
from bootstrap_token_reference import scanner_hash
from bootstrap_u149_repin_e2e import run_bound_queries
from mcp_e2e import DRAFT, local, scope
from stage0_kernel_e2e import link_kernel
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


PACKAGE = "bootstrap_token_scan"
ENTRY = f"{PACKAGE}.scan"
SIGNATURE = "(input: ByteSlice, start: USize, token: ByteSlice) -> USize"
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}
BUILD = {"target": "linux-x86_64", "package_name": PACKAGE}
DECIMAL_ENTRY = f"{PACKAGE}.decimal"
DECIMAL_SIGNATURE = '(input: ByteSlice, start: USize, result: "&mut [U8]") -> USize'
DECIMAL = "cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1"
DECIMAL_HASH = "9a51ba91dd5e103949fbdb0342bea2abbe0e679976cd37f8830ba92ca5d67460"
GUARD_ENTRY = f"{PACKAGE}.guard"
GUARD_SIGNATURE = '(input: ByteSlice, result: "&mut [U8]") -> Bool'
OLD_GUARD_BODY = "73838ffaa0ee83adb4d4775e273ee5d5b9c840cf88e2de35ed755b62c1035a94"
ACTIVE_GUARD_BODY = "d8e92b09a78e556ab2f9ce0b00d505905b5b5e9331cbd78889e8a492f2fb46d7"
GUARD = "dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9"
QUOTED = "80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465"
QUOTED_SIGNATURE = "(input: ByteSlice, start: USize, expected: ByteSlice) -> USize"
ORIGINAL = "5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f"
EXPECTED_BODY = "f3df7643d615f21861c58286608439026da9f776249663bfcfe09af98ca86a63"


def historical_row(impl):
    archive = historical_package("bootstrap_rust_compiller") / "functions.json"
    row, = (row for row in json.loads(archive.read_bytes()) if row["implHash"] == impl)
    return row


def source():
    return historical_row(ORIGINAL)["canonicalBody"]


def native_checks(symbol, guard_symbol, decimal_symbol):
    return r"""fn word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}
fn reference(input: &[u8], start: u64, token: &[u8]) -> u64 {
    let bad = input.len() as u64 + 1;
    let Some(remaining) = usize::try_from(start).ok().and_then(|at| input.get(at..)) else {
        return bad;
    };
    let whitespace = remaining.iter().take_while(|&&b| [b' ', 9, 10, 13].contains(&b)).count();
    let rest = &remaining[whitespace..];
    if !rest.starts_with(token) {
        return bad;
    }
    if token.last().copied().is_some_and(word)
        && rest.get(token.len()).is_some_and(|&next| word(next) || next >= 128)
    {
        return bad;
    }
    start + whitespace as u64 + token.len() as u64
}
fn decimal_reference(input: &[u8], start: u64) -> Option<(u64, [u8; 4])> {
    let source = input.get(usize::try_from(start).ok()?..)?;
    let skip = source.iter().take_while(|&&b| b" \t\r\n".contains(&b)).count();
    let rest = &source[skip..];
    let length = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    let digits = rest.get(..length)?;
    if digits.is_empty() || (length > 1 && digits[0] == b'0') {
        return None;
    }
    let value = std::str::from_utf8(digits).ok()?.parse::<i32>().ok()?;
    let suffix = rest[length..].strip_prefix(b"_i32")?;
    if suffix.first().is_some_and(|&byte| word(byte) || byte >= 128) {
        return None;
    }
    Some((start + (skip + length + 4) as u64, value.to_be_bytes()))
}

fn check_decimal(input: &[u8], start: u64, output_length: usize) {
    let mut actual = [0xA5; 7];
    let mut expected = actual;
    let mut end = input.len() as u64 + 1;
    if output_length == 4 {
        if let Some((position, value)) = decimal_reference(input, start) {
            expected[1..5].copy_from_slice(&value);
            end = position;
        }
    }
    assert_eq!(llmlang_native::DECIMAL(input, start, &mut actual[1..1 + output_length]), Ok(end),
               "{input:?} {start} {output_length}");
    assert_eq!(actual, expected, "{input:?} {start} {output_length}");
}

fn main() {
    for example in [b"0_i32".as_slice(), b"00_i32", b"01_i32", b"9_i32", b"008_i32",
                    b"2147483647_i32", b"2147483648_i32", b"999999999999999999999999_i32",
                    b" 42_i32", b"12 _i32", b"+1_i32", b"-1_i32", b"1_i32_",
                    b"1_i32\xff", b"1_i32!", b".1_i32", b"", b"42_"] {
        for start in [0, 1, example.len() as u64, example.len() as u64 + 1, u64::MAX] {
            for output_length in [0, 3, 4, 5, 6] {
                check_decimal(example, start, output_length);
            }
        }
    }
    for byte in 0..=u8::MAX {
        check_decimal(&[b'9', b'_', b'i', b'3', b'2', byte], 0, 4);
        check_decimal(&[b'\t', byte, b'_', b'i', b'3', b'2'], 0, 4);
    }
    for byte in 0..=u8::MAX {
        for input in [[b' ', 9, b'a', byte], [byte, b'a', 13, 10], [b'a', byte, b'_', b'a']] {
            for token in [b"".as_slice(), b"a", b"a_", &[255], &[byte], &[b'a', byte]] {
                for start in [0, 1, 2, 3, 4, 5, u64::MAX] {
                    let actual = llmlang_native::NATIVE(&input, start, token).unwrap();
                    assert_eq!(actual, reference(&input, start, token), "{input:?} {start} {token:?}");
                }
            }
        }
    }
    assert_eq!(llmlang_native::NATIVE(b"", 0, b"").unwrap(), 0);
    assert_eq!(llmlang_native::NATIVE(b"", 0, b"a").unwrap(), 1);
    for mask in 0..16_u8 {
        let bits = [mask & 1, (mask >> 1) & 1, (mask >> 2) & 1, (mask >> 3) & 1];
        let width = ["length", "capacity"];
        let payload = ["0_i32", "1_i32"];
        let text = format!("{{ if {} < {} {{ return {}; }} return {}; }}",
                           width[bits[0] as usize], width[bits[1] as usize],
                           payload[bits[2] as usize], payload[bits[3] as usize]);
        let mut canaries = [42; 6];
        assert!(llmlang_native::OPERANDS(text.as_bytes(), &mut canaries[1..5]).unwrap());
        assert_eq!(&canaries[1..5], &bits);
        assert_eq!([canaries[0], canaries[5]], [42; 2]);
        for bad_len in [3, 5] {
            let mut unchanged = [43; 7];
            assert!(!llmlang_native::OPERANDS(text.as_bytes(), &mut unchanged[1..1 + bad_len]).unwrap());
            assert_eq!(unchanged, [43; 7]);
        }
        let late_failure = text + " trailing";
        let mut late = [44; 6];
        assert!(!llmlang_native::OPERANDS(late_failure.as_bytes(), &mut late[1..5]).unwrap());
        assert_eq!(&late[1..5], &bits);
        assert_eq!([late[0], late[5]], [44; 2]);
    }
}
""".replace("NATIVE", symbol).replace("OPERANDS", guard_symbol).replace("DECIMAL", decimal_symbol)


def check_native(work, built, level):
    runner = work / f"token-{level}.rs"
    exports = built["exports"]
    runner.write_text(native_checks(exports[ENTRY], exports[GUARD_ENTRY], exports[DECIMAL_ENTRY]), encoding="utf-8")
    binary = work / f"token-{level}"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
                    "--extern", f"llmlang_native={built['artifact']}", runner, "-o", binary],
                   check=True, timeout=45)
    subprocess.run([binary], check=True, timeout=10)


def prove_bounds():
    prelude = """
(set-logic QF_LIA)
(declare-const length Int)
(declare-const at Int)
(declare-const count Int)
(assert (<= 0 length 9223372036854775807))
(assert (>= at 0))
(assert (<= 0 count 9223372036854775807))
(define-fun end () Int (+ at count))
(define-fun fits () Bool (and (<= at length) (<= count (- length at))))
"""
    queries = (
        ("cursor-read-and-step", "(< at length)", "(and (<= 0 at) (< at length) (<= (+ at 1) length))", "unsat"),
        ("ordered-window", "fits", "(<= 0 at end length)", "unsat"),
        ("sentinel", "true", "(<= (+ length 1) 18446744073709551615)", "unsat"),
        ("last-token-byte", "(and fits (> count 0) (< end length))", "(and (<= 0 (- count 1)) (< (- count 1) count))", "unsat"),
        ("next-input-byte", "(and fits (> count 0) (< end length))", "(and (<= 0 end) (< end length))", "unsat"),
        ("absent-count-guard", "(and fits (< end length))", "(>= (- count 1) 0)", "sat"),
        ("absent-window-guard", "(<= at length)", "(<= end length)", "sat"),
    )
    return run_bound_queries([(name, f"{prelude}(assert {premise})\n(assert (not {goal}))", status)
                              for name, premise, goal, status in queries])


def prove_decimal_bounds():
    prelude = """
(set-logic QF_LIA)
(declare-const length Int)
(declare-const first Int)
(declare-const at Int)
(declare-const value Int)
(declare-const digit Int)
(declare-const destination Int)
(assert (<= 0 length 9223372036854775807))
(assert (<= 0 digit 9))
"""
    cases = [
        ("decimal-step", "(<= 0 first at (- length 1))",
         "(<= first (+ at 1) length)", "unsat"),
        ("decimal-accumulate", "(<= 0 value 2147483647)",
         "(<= 0 (+ (* value 10) digit) 18446744073709551615)", "unsat"),
        ("decimal-first-byte", "(and (<= 0 first at length) (> (- at first) 1))",
         "(< first length)", "unsat"),
        ("decimal-reject-start-sentinel", "(and (= first (+ length 1)) (= at first))",
         "(= first at)", "unsat"),
        ("decimal-suffix-extent", "(<= 0 at length)",
         "(<= (+ at 4) 18446744073709551615)", "unsat"),
        ("decimal-full-destination", "(= destination 4)", "(< 3 destination)", "unsat"),
        ("decimal-short-destination", "(= destination 3)", "(< 3 destination)", "sat"),
        ("decimal-unbounded-accumulator", "(<= 0 value 18446744073709551615)",
         "(<= (+ (* value 10) digit) 18446744073709551615)", "sat"),
    ]
    return run_bound_queries([(name, f"{prelude}(assert {premise})\n(assert (not {goal}))", expected)
                              for name, premise, goal, expected in cases])


def prove_operand_writes(ast, *, stored=False):
    statements = ast["body"]["statements"]
    guard = statements[1]
    assert guard["condition"]["operator"] == "not_equal"
    assert guard["condition"]["left"] == {"kind": "slice_len", "operand": {"kind": "binding", "id": 1}}
    length = int(guard["condition"]["right"]["value"])
    assert guard["then_branch"] == [{"kind": "return", "value": {"kind": "bool", "value": False}}]
    slot = 5 if stored else 4
    init = 6 if stored else 4
    assert statements[init]["id"] == slot and statements[init]["initializer"]["value"] == "0"
    limits = []
    for loop in statements[init + 1:init + 3]:
        measure = loop["measure"]
        assert measure["counter"] == slot
        assert loop["kind"] == "while" and measure["direction"] == "increment_to_bound"
        assert loop["condition"] == {
            "kind": "compare", "operator": "less",
            "left": {"kind": "binding", "id": slot}, "right": measure["bound"],
        }
        limits.append(int(measure["bound"]["value"]))
        advance = loop["body"][-1]
        assert advance["place"] == {"kind": "local", "id": slot}
        assert advance["value"] == {
            "kind": "checked_arithmetic", "operator": "add",
            "left": {"kind": "binding", "id": slot},
            "right": {"kind": "integer", "ty": "usize", "value": "1"},
        }
        if stored and len(limits) == 2:
            # Both literal spellings must write on both possible return values.
            branch = loop["body"][1]
            assert branch["kind"] == "if"
            writers = [branch[key][1] for key in ("then_branch", "else_branch")]
        else:
            writers = [loop["body"][len(limits)]]
        for written in writers:
            assert written["kind"] == "if"
            for key, bit in (("then_branch", "0"), ("else_branch", "1")):
                assert written[key][0] == {
                    "kind": "assign",
                    "place": {"kind": "element", "base": {"kind": "binding", "id": 1},
                              "index": {"kind": "binding", "id": slot}},
                    "value": {"kind": "integer", "ty": "u8", "value": bit},
                }
    middle, end = limits
    first = f"(and (<= 0 slot) (< slot {middle}))"
    second = f"(and (<= {middle} slot) (< slot {end}))"
    write = f"(or {first} {second})"
    checks = (
        ("bounds", f"(and {write} (not (and (<= 0 slot) (< slot {length}))))", "unsat"),
        ("complete", f"(and (<= 0 slot) (< slot {length}) (not {write}))", "unsat"),
        ("disjoint-loops", f"(and {first} {second})", "unsat"),
        ("short-output", f"(and {write} (>= slot {length - 1}))", "sat"),
        ("shifted-index", f"(and {write} (>= (+ slot 1) {length}))", "sat"),
    )
    prelude = "(set-logic QF_LIA)\n(declare-const slot Int)\n"
    return run_bound_queries([(name, f"{prelude}(assert {case})", expected)
                              for name, case, expected in checks])


def exercise(server, work, stage0=None):
    bounds = {**prove_bounds(), **prove_decimal_bounds()}
    assert scanner_hash() == EXPECTED_BODY
    original = source()
    with session(server, work / "author") as client:
        workspace = create(client, PACKAGE)
        for label, before, after in (
            ("wrong-length", "count > length - at", "count >= length - at"),
            ("wrong-offset", "input[at..at + count]", "input[at + 1..at + count]"),
            ("overlapping-arm", "_ => false,", "b'd'..=b'z' => false, _ => false,"),
            ("wrong-byte-class", "128..=255", "129..=255"),
            ("wrong-sentinel", "return length + 1", "return length"),
        ):
            mutation = original.replace(before, after, 1)
            assert mutation != original
            refused = apply(client, workspace, label, [
                PLAIN, *public_function(PACKAGE, "scan", SIGNATURE, mutation),
            ], succeeds=False)
            assert refused["code"] in ("InvalidArguments", "ValidationFailed"), refused

        claim = {"op": "put_contract", "id": "claim", "rules": [{"kind": "ensures", "predicate": False}]}
        wrong = "false_token_scan"
        asserted = public_function(wrong, "scan", SIGNATURE, original)
        asserted[1]["public_contract"] = local("claim")
        staged = apply(client, create(client, wrong), "false-refinement", [PLAIN, claim, *asserted])
        assert not client.call("verify_workspace", scope(staged))["report"]["ok"]
        error = client.call("commit_workspace", scope(staged), succeeds=False)
        assert error["code"] == "VerificationFailed", error

        staged = apply(client, workspace, "scanner", [
            PLAIN, *public_function(PACKAGE, "scan", SIGNATURE, original),
        ])
        verify(client, staged)
        committed = publish(client, staged)
        impl = staged["identities"]["scan"]
        inspection = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})
        row = inspection["tables"]["functions"][impl]
        assert row["bodyHash"] == EXPECTED_BODY and row["canonicalTextVersion"] == 1, row
        assert "let mut at" in row["canonicalBody"] and "let word_end" in row["canonicalBody"]
        guard = historical_row(GUARD)
        reference = rf'call\("{ORIGINAL}", "[0-9a-f]{{64}}",'
        contract = row["providedContractHash"]
        replacement = f'call("{impl}", "{contract}",'
        rebound, calls = re.subn(reference, replacement, guard["canonicalBody"].replace("Usize", "USize"))
        assert calls == 11 and ORIGINAL not in rebound
        assert operand_guard_hash(ORIGINAL, guard["providedContractHash"]) == OLD_GUARD_BODY
        assert operand_guard_hash(impl, contract) == ACTIVE_GUARD_BODY
        opened = client.call("open_workspace", {"package_name": PACKAGE})
        for label, changed in (
            ("old-pin", rebound.replace(impl, ORIGINAL)),
            ("wrong-pin", rebound.replace(impl, "a" * 64)),
            ("wrong-contract", rebound.replace(contract, "b" * 64)),
            ("one-wrong-call", rebound.replace(impl, "a" * 64, 1)),
            ("short-destination", rebound.replace("slice::len(result) != 4", "slice::len(result) != 3")),
            ("shifted-slot", rebound.replace("result[slot] = 0", "result[slot + 1] = 0", 1)),
            ("overlapping-loan", rebound.replace("input, at", "&result[..], at", 1)),
            ("wrong-order", rebound.replace('b"return"', 'b";"', 1)),
        ):
            assert changed != rebound
            refusal = apply(client, opened, label, [PLAIN, *public_function(PACKAGE, "guard", GUARD_SIGNATURE, changed)],
                            succeeds=False)
            assert refusal["code"] in ("InvalidArguments", "ValidationFailed"), refusal
        assert client.call("inspect_workspace", {"workspace_id": opened["workspace_id"]})["revision"] == opened["revision"]
        false_guard = public_function(PACKAGE, "guard", GUARD_SIGNATURE, rebound)
        false_guard[1]["public_contract"] = local("claim")
        false_workspace = apply(client, opened, "false-guard-refinement", [PLAIN, claim, *false_guard])
        assert not client.call("verify_workspace", scope(false_workspace))["report"]["ok"]
        error = client.call("commit_workspace", scope(false_workspace), succeeds=False)
        assert error["code"] == "VerificationFailed", error

        opened = client.call("open_workspace", {"package_name": PACKAGE})
        decimal = historical_row(DECIMAL)
        decimal_body, hits = re.subn(reference, replacement, decimal["canonicalBody"].replace("Usize", "USize"))
        assert hits == 2 and ORIGINAL not in decimal_body
        assert decimal_hash() == "7c117f0321ef54ea22816c577a0d31997939e0f69d8b51d22014c1bd82e02ec4"
        assert decimal_hash(impl, contract) == DECIMAL_HASH
        for label, before, after in (
            ("decimal-pin", impl, ORIGINAL),
            ("decimal-call-order", 'b"_i32"', 'b"i32"'),
            ("decimal-overflow", "2_147_483_647", "2_147_483_648"),
            ("decimal-capacity", "slice::len(result) != 4", "slice::len(result) < 3"),
            ("decimal-out-of-bounds", "result[3]", "result[4]"),
            ("decimal-endian", ">> 24", ">> 16"),
            ("decimal-borrow", 'input, start, b""', '&result[..], start, b""'),
        ):
            changed = decimal_body.replace(before, after, 1)
            assert changed != decimal_body
            refusal = apply(client, opened, label, [
                PLAIN, *public_function(PACKAGE, "decimal", DECIMAL_SIGNATURE, changed),
            ], succeeds=False)
            assert refusal["code"] in ("InvalidArguments", "ValidationFailed"), refusal
        staged_guard = apply(client, opened, "token-consumers", [
            PLAIN, *public_function(PACKAGE, "guard", GUARD_SIGNATURE, rebound),
            *public_function(PACKAGE, "decimal", DECIMAL_SIGNATURE, decimal_body),
            *public_function(PACKAGE, "quoted", QUOTED_SIGNATURE,
                             historical_row(QUOTED)["canonicalBody"].replace(ORIGINAL, impl)),
        ])
        verify(client, staged_guard)
        committed = publish(client, staged_guard)
        guard_impl = staged_guard["identities"]["guard"]
        decimal_impl = staged_guard["identities"]["decimal"]
        quoted_impl = staged_guard["identities"]["quoted"]
        tables = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
        guard_row = tables["functions"][guard_impl]
        decimal_row = tables["functions"][decimal_impl]
        quoted_row = tables["functions"][quoted_impl]
        assert quoted_row["bodyHash"] == quoted_hash(impl, contract)
        assert quoted_row["canonicalTextVersion"] == 1
        assert decimal_row["bodyHash"] == DECIMAL_HASH and decimal_row["canonicalTextVersion"] == 1
        assert "let mut value" in decimal_row["canonicalBody"] and decimal_row["canonicalBody"].count(impl) == 2
        decimal_edges = [edge for edge in tables["verification_obligations"].values()
                         if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == decimal_impl]
        decimal_edge, = decimal_edges
        assert (decimal_edge["calleeImplHash"], decimal_edge["callerRequiredContractHash"]) == (impl, contract)

        write_proofs = prove_operand_writes(guard_row["semanticBody"])
        assert guard_row["bodyHash"] == ACTIVE_GUARD_BODY and guard_row["canonicalTextVersion"] == 1
        assert "let mut slot" in guard_row["canonicalBody"] and guard_row["canonicalBody"].count(impl) == 11
        obligations = [edge for edge in tables["verification_obligations"].values()
                       if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == guard_impl]
        edge, = obligations
        assert (edge["calleeImplHash"], edge["callerRequiredContractHash"]) == (impl, contract), edge
        checkout = clean_git_package(work, {**committed, "package_name": PACKAGE})

    native_receipts = []
    for store in ("file", "sqlite"):
        with session(server, work / store, store) as client:
            imported = client.call("import_package", {"path": str(checkout)})
            assert imported["version_hash"] == committed["version_hash"]
            inspection = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})
            assert inspection["tables"]["functions"][impl] == row
            assert inspection["tables"]["functions"][guard_impl] == guard_row
            assert inspection["tables"]["functions"][decimal_impl] == decimal_row
            assert inspection["tables"]["functions"][quoted_impl] == quoted_row
            error = client.call("build_package", {**BUILD, "expected_version_hash": "0" * 64}, succeeds=False)
            assert error["code"] == "MissingDependency", error
            receipts = []
            for level in (0, 3):
                built = client.call("build_package", {**BUILD, "optimize": level == 3,
                                                      "expected_version_hash": committed["version_hash"]})
                check_native(work, built, level)
                receipts.append(built["build_inputs"])
            native_receipts.append(receipts)
    assert native_receipts[0] == native_receipts[1]
    if stage0 is not None:
        generated = subprocess.check_output([stage0, checkout], timeout=60)
        checks = native_checks(f"llmlang_source_{impl}", f"llmlang_source_{guard_impl}", f"llmlang_source_{decimal_impl}")
        checks = checks.replace("fn main() {", f"""fn main() {{
    let pin = [b'a'; 64];
    let mut text = [b'a'; 66];
    text[0] = b'"';
    text[65] = b'"';
    assert_eq!(llmlang_source_{quoted_impl}(&text, 0, &pin), Ok(66));
    assert_eq!(llmlang_source_{quoted_impl}(&text[..65], 0, &pin), Ok(66));
    assert_eq!(llmlang_source_{quoted_impl}(&text, 0, &pin[..63]), Ok(67));
""")
        seed_source = generated + checks.replace("llmlang_native::", "").encode()
        for level in (0, 3):
            directory = work / f"seed-o{level}"
            directory.mkdir()
            subprocess.run([link_kernel(directory, seed_source, level=level)], check=True, timeout=10)
    print(json.dumps({"bound_checks": bounds, "guard_write_checks": write_proofs, "body_hash": EXPECTED_BODY, "implementation": impl, "version": committed["version_hash"],
                      "guard_body_hash": ACTIVE_GUARD_BODY, "guard_implementation": guard_impl,
                      "scanner_native_cases_per_build": 32258, "guard_native_cases_per_build": 64, "decimal_native_cases_per_build": 962,
                      "decimal_body_hash": DECIMAL_HASH, "decimal_implementation": decimal_impl, "stores": 2, "stage0_replay": stage0 is not None}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--stage0", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-token-scan-") as root:
        exercise(args.server.resolve(strict=True), Path(root), args.stage0)
