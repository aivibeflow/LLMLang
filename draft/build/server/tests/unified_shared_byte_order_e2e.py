"""Replay the shipped read-only framing comparator and its exact search consumer."""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_decimal_reference import arithmetic, binding, compare, integer, local, return_value
from bootstrap_interval_measure_reference import COMPARE, CONTRACT, SEARCHES, PACKAGE as ARCHIVE, prove
from bootstrap_length_reference import fingerprint
from bootstrap_order_reference import comparator_hash
from mcp_e2e import DRAFT
from stage0_kernel_e2e import link_kernel
from unified_bootstrap_token_e2e import PLAIN
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

PACKAGE = "bootstrap_spg_framing"
SEARCH = SEARCHES[0][0]
FRAMING_MAIN = "22859e6a9267a081c41faca9d6fa8d8fe66e7e8a5a9770a4d2cbf691f768f47d"
FRAMING_CATALOG = "4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc"
STATUS_UPDATE = "9e616d9252f2494f1b2561072b6d384566c9d45d00009c8f4485ffb5883c0eb8"
CMP_SIGNATURE = "(left: ByteSlice, right: ByteSlice) -> I32"
FIND_SIGNATURE = "(signatures: ByteSlice, key: ByteSlice) -> Bool"
TARGET = {"target": "linux-x86_64", "package_name": PACKAGE}
SLICE = "Sequence<U8>"


def search_hash(pin):
    def branch(test, yes, no):
        return {"kind": "if", "condition": test, "then_branch": [yes], "else_branch": [no]}

    def assign(id_, value):
        return {"kind": "assign", "place": {"kind": "local", "id": id_}, "value": value}

    low, high, middle, start, order = map(binding, range(2, 7))
    condition = compare("less", low, high)
    stride = integer(64)
    mid = arithmetic("add", low, arithmetic("divide", arithmetic("subtract", high, low), integer(2)))
    window = {"kind": "range_slice", "base": binding(0), "start": start,
              "end": arithmetic("add", start, stride)}
    call = {"kind": "direct_call", "reference": {"impl_hash": pin, "required_contract_hash": CONTRACT},
            "signature": {"parameters": [SLICE, SLICE], "argument_roles": ["shared", "shared"], "result": "i32"},
            "arguments": [window, binding(1)]}
    zero = integer(0, "i32")
    hit = return_value({"kind": "bool", "value": True})
    miss = return_value({"kind": "bool", "value": False})
    return fingerprint([SLICE, SLICE], "bool",
        local(2, "usize", integer(0)),
        local(3, "usize", arithmetic("divide", {"kind": "slice_len", "operand": binding(0)}, stride)),
        {"kind": "while", "condition": condition,
         "measure": {"counter": 2, "bound": high, "direction": "shrink_midpoint_interval"},
         "body": [
             local(4, "usize", mid),
             local(5, "usize", arithmetic("multiply", middle, stride)),
             local(6, "i32", call),
             branch(compare("less", order, zero), assign(2, arithmetic("add", middle, integer(1))),
                    branch(compare("greater", order, zero), assign(3, middle), hit)),
         ]},
        miss,
    )


def probe_native(work, artifact, level, storage, catalog, *, seed=None):
    order, find = (artifact["exports"][f"{PACKAGE}.{name}"] for name in ("compare", "find"))
    program = rf"""
use std::cmp::Ordering;
fn expect(left: &[u8], right: &[u8]) -> i32 {{
    match left.cmp(right) {{ Ordering::Less => -1, Ordering::Equal => 0, Ordering::Greater => 1 }}
}}
fn main() {{
    for left in 0..=255u8 {{
        for right in 0..=255u8 {{
            assert_eq!(llmlang_native::{order}(&[left], &[right]).unwrap(), expect(&[left], &[right]));
        }}
    }}
    let cases: &[&[u8]] = &[b"", b"a", b"a\0", b"a\0b", b"ab", b"a\xff", b"b", &[255]];
    for left in cases {{
        for right in cases {{
            assert_eq!(llmlang_native::{order}(left, right).unwrap(), expect(left, right));
        }}
    }}

    let records: Vec<[u8; 64]> = (0..64).map(|i| {{
        let mut row = [i * 3; 64];
        row[63] = i;
        row
    }}).collect();
    for count in [0, 1, 2, 3, 31, 32, 63, 64] {{
        let mut table: Vec<_> = records[..count].iter().flatten().copied().collect();
        for trailing in [0, 1, 63] {{
            table.truncate(count * 64);
            table.extend(std::iter::repeat(255).take(trailing));
            for key in &records {{
                let expected = records[..count].contains(key);
                assert_eq!(llmlang_native::{find}(&table, key).unwrap(), expected);
                assert!(!llmlang_native::{find}(&table, &key[..63]).unwrap());
                let longer = [key.as_slice(), &[0]].concat();
                assert!(!llmlang_native::{find}(&table, &longer).unwrap());
            }}
            if count != 0 {{
                assert!(llmlang_native::{find}(&table, &table[(count - 1) * 64..count * 64]).unwrap());
            }}
        }}
    }}
    // Empty contracts define this loop even on unsorted bytes.
    let unsorted = [records[2].as_slice(), records[0].as_slice(), records[1].as_slice()].concat();
    assert!(!llmlang_native::{find}(&unsorted, &records[2]).unwrap());
    assert!(llmlang_native::{find}(&unsorted, &records[0]).unwrap());
    let stock = b"{catalog}";
    for key in stock.chunks_exact(64) {{
        assert!(llmlang_native::{find}(stock, key).unwrap());
    }}
    assert!(!llmlang_native::{find}(stock, &[b'z'; 64]).unwrap());
}}
"""
    if seed is None:
        run_native_witness(work, artifact, level, storage, program)
    else:
        directory = work / f"seed-o{level}"
        directory.mkdir()
        rust = seed + program.replace("llmlang_native::", "").encode()
        subprocess.run([link_kernel(directory, rust, level=level)], check=True, timeout=15)


def exercise(server, work, stage0=None):
    archive = ARCHIVE
    rows = {row["implHash"]: row for row in json.loads((archive / "functions.json").read_bytes())}
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in json.loads((archive / "function_signatures.json").read_bytes())}
    assert signatures[rows[COMPARE]["functionSignatureHash"]] == CMP_SIGNATURE
    assert signatures[rows[SEARCH]["functionSignatureHash"]] == FIND_SIGNATURE
    assert rows[COMPARE]["providedContractHash"] == rows[SEARCH]["providedContractHash"] == CONTRACT
    def calls(caller, callee):
        return re.search(r'\bcall\s*\(\s*"' + callee + r'"\s*,\s*"' + CONTRACT + '"',
                         rows[caller]["canonicalBody"])

    assert calls(FRAMING_MAIN, FRAMING_CATALOG)
    assert calls(FRAMING_CATALOG, SEARCH) and calls(FRAMING_CATALOG, STATUS_UPDATE)
    assert calls(SEARCH, COMPARE) and calls(STATUS_UPDATE, COMPARE)
    cmp_source = rows[COMPARE]["canonicalBody"].replace("Usize", "USize")
    initial_search = rows[SEARCH]["canonicalBody"].replace("Usize", "USize")
    compiler = historical_package("bootstrap_rust_compiller") / "function_signatures.json"
    keys = sorted({row["functionSignatureHash"] for row in json.loads(compiler.read_bytes())})
    assert keys and all(re.fullmatch("[0-9a-f]{64}", key) for key in keys)
    catalog = "".join(keys)

    def operations(name, signature, source):
        return [PLAIN, *public_function(PACKAGE, name, signature, source)]

    def inspect(client):
        return client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]

    def refusal(client, workspace, name, label, signature, source):
        error = apply(client, workspace, label, operations(name, signature, source), succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
        state = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert state["revision"] == workspace["revision"]
        return error

    with session(server, work / "author") as client:
        workspace = create(client, PACKAGE)
        for label, signature, source in (
            ("wrong-result", CMP_SIGNATURE.replace("I32", "U32"), cmp_source),
            ("wrong-borrow", CMP_SIGNATURE.replace("ByteSlice", '"&mut [U8]"', 1), cmp_source),
            ("longer-bound", CMP_SIGNATURE, cmp_source.replace("a_length < b_length", "a_length > b_length", 1)),
            ("wrong-side", CMP_SIGNATURE, cmp_source.replace("left[at] < right[at]", "right[at] < left[at]")),
        ):
            refusal(client, workspace, "compare", label, signature, source)
        staged = apply(client, workspace, "shipped-comparator", operations("compare", CMP_SIGNATURE, cmp_source))
        verify(client, staged)
        publish(client, staged)
        cmp_pin = staged["identities"]["compare"]
        cmp_body = comparator_hash()
        assert cmp_body == "0fcb7145e36fcb8dd23b7522fc7da7e2899e579c788e01d196c679e649c3d4ed"

        workspace = client.call("open_workspace", {"package_name": PACKAGE})
        cmp_at_call = initial_search.replace(COMPARE, cmp_pin)
        for label, source in (
            ("historical-comparator", initial_search),
            ("wrong-comparator", cmp_at_call.replace(cmp_pin, "a" * 64)),
            ("wrong-contract", cmp_at_call.replace(CONTRACT, "b" * 64)),
            ("one-short", cmp_at_call.replace("start + 64", "start + 63")),
            ("progress-removed", cmp_at_call.replace("low = middle + 1", "low = middle")),
            ("different-shared-values", cmp_at_call.replace(", key);", ", signatures);")),
        ):
            assert label == "historical-comparator" or source != cmp_at_call
            refusal(client, workspace, "find", label, FIND_SIGNATURE, source)
        staged = apply(client, workspace, "shipped-read-only-search", operations("find", FIND_SIGNATURE, cmp_at_call))
        verify(client, staged)
        publication = publish(client, staged)
        find_pin = staged["identities"]["find"]
        tables = inspect(client)
        for pin, expected, text in ((cmp_pin, cmp_body, "let mut at"), (find_pin, search_hash(cmp_pin), "let mut low")):
            row = tables["functions"][pin]
            assert row["canonicalTextVersion"] == 1 and text in row["canonicalBody"], row
            assert row["bodyHash"] == expected, row
            assert pin == digest("llmlang-implementation/v2", {
                "body_hash": expected, "function_signature_hash": row["functionSignatureHash"],
                "provided_contract_hash": CONTRACT,
            })
        edge, = (edge for edge in tables["verification_obligations"].values()
                 if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == find_pin)
        assert (edge["calleeImplHash"], edge["callerRequiredContractHash"]) == (cmp_pin, CONTRACT)
        dump = Path(publication["package_path"]) / "functions.dump"
        saved = dump.read_bytes()
        workspace = client.call("open_workspace", {"package_name": PACKAGE})
        trivia = apply(client, workspace, "formatting-only", [
            PLAIN, {**public_function(PACKAGE, "find", FIND_SIGNATURE, cmp_at_call)[0],
                    "canonical_body": cmp_at_call.replace("let mut low", "let mut /* trivia */   low")},
        ])
        assert trivia["identities"]["find"] == find_pin
        assert publish(client, trivia)["version_hash"] == publication["version_hash"]
        assert dump.read_bytes() == saved
        checkout = clean_git_package(work / "git", publication)
        receipts = {level: client.call("build_package", {**TARGET, "optimize": bool(level)})["build_inputs"]
                    for level in (0, 3)}

    with session(server, work / "renamed") as client:
        source = re.sub(r"\blength\b", "shared_count", cmp_source)
        staged = apply(client, create(client, PACKAGE), "separate-named-source",
                       operations("compare", CMP_SIGNATURE, source))
        assert staged["identities"]["compare"] == cmp_pin
        verify(client, staged)
        publish(client, staged)
        renamed = inspect(client)["functions"][cmp_pin]
        assert renamed["bodyHash"] == cmp_body
        assert renamed["canonicalBody"] == re.sub(r"\blength\b", "shared_count",
                                                   tables["functions"][cmp_pin]["canonicalBody"])

    goals = prove(os.environ.get("Z3", "z3"), 64, 64)
    stage0_exports = None
    for storage in ("file", "sqlite"):
        with session(server, work / storage, storage) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            restored = client.call("import_package", {"path": str(checkout)})
            assert restored["version_hash"] == publication["version_hash"]
            assert inspect(client)["functions"] == tables["functions"]
            bad = client.call("build_package", {**TARGET, "expected_version_hash": "0" * 64}, succeeds=False)
            assert bad["code"] == "MissingDependency", bad
            workspace = client.call("open_workspace", {"package_name": PACKAGE})
            error = refusal(client, workspace, "find", "cold-historical-pin", FIND_SIGNATURE, initial_search)
            assert "active exact comparator" in error["message"], error
            for level, receipt in receipts.items():
                artifact = client.call("build_package", {**TARGET, "optimize": bool(level),
                                       "expected_build_inputs": receipt})
                assert artifact["build_inputs"] == receipt
                probe_native(work, artifact, level, storage, catalog)
                stage0_exports = artifact["exports"]
    if stage0 is not None:
        seed = subprocess.check_output([stage0, checkout], timeout=60)
        seed_build = {"exports": stage0_exports}
        for level in (0, 3):
            probe_native(work, seed_build, level, "seed", catalog, seed=seed)
        print("Cold Stage 0 Rust seed replay passed at O0/O3.")
    print(f"Comparator {cmp_pin} / {cmp_body}; search {find_pin} / {search_hash(cmp_pin)}.")
    print(f"Cold publication {publication['version_hash']} verified on File/SQLite O0/O3, "
          f"with {len(keys)} shipped compiler signatures. Bounds: {goals}.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--stage0", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-shared-order-") as directory:
        exercise(args.server.resolve(strict=True), Path(directory), args.stage0)
