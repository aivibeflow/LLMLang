"""Publish and restore the compiler's token scanner with a Boolean byte match."""

import argparse
import json
import os
import re
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_token_reference import scanner_hash
from bootstrap_u149_repin_e2e import run_bound_queries
from mcp_e2e import DRAFT, local, scope
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, function, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


PACKAGE = "bootstrap_token_scan"
ENTRY = f"{PACKAGE}.scan"
SIGNATURE = "(input: ByteSlice, start: USize, token: ByteSlice) -> USize"
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}
BUILD = {"target": "linux-x86_64", "package_name": PACKAGE}
GUARD = "dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9"
ORIGINAL = "5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f"
EXPECTED_BODY = "f3df7643d615f21861c58286608439026da9f776249663bfcfe09af98ca86a63"


def historical_row(impl):
    archive = DRAFT / "packages/bootstrap_rust_compiller/functions.json"
    row, = (row for row in json.loads(archive.read_bytes()) if row["implHash"] == impl)
    return row


def source():
    return historical_row(ORIGINAL)["canonicalBody"]


def check_native(work, built, level):
    symbol = built["exports"][ENTRY]
    runner = work / f"token-{level}.rs"
    runner.write_text(r"""fn word(byte: u8) -> bool {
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
fn main() {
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
}
""".replace("NATIVE", symbol), encoding="utf-8")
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


def exercise(server, work):
    bounds = prove_bounds()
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
        checkout = clean_git_package(work, {**committed, "package_name": PACKAGE})
        guard = historical_row(GUARD)["canonicalBody"]
        reference = rf'call\("{ORIGINAL}", "[0-9a-f]{{64}}",'
        replacement = f'call("{impl}", "{row["providedContractHash"]}",'
        rebound, calls = re.subn(reference, replacement, guard.replace("Usize", "USize"))
        assert calls == 11 and ORIGINAL not in rebound
        opened = client.call("open_workspace", {"package_name": PACKAGE})
        refusal = apply(client, opened, "borrowed-guard", [
            PLAIN, function("guard", '(input: ByteSlice, result: "&mut [U8]") -> Bool', rebound),
        ], succeeds=False)
        assert refusal == {"code": "InvalidArguments", "message": "the unified profile does not admit the ByteSlice type"}
        assert client.call("inspect_workspace", {"workspace_id": opened["workspace_id"]})["revision"] == opened["revision"]

    native_receipts = []
    for store in ("file", "sqlite"):
        with session(server, work / store, store) as client:
            imported = client.call("import_package", {"path": str(checkout)})
            assert imported["version_hash"] == committed["version_hash"]
            inspection = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})
            assert inspection["tables"]["functions"][impl] == row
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
    print(json.dumps({"bound_checks": bounds, "body_hash": EXPECTED_BODY, "implementation": impl, "version": committed["version_hash"],
                      "native_cases_per_build": 32258, "stores": 2}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-token-scan-") as root:
        exercise(args.server.resolve(strict=True), Path(root))
