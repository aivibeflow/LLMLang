"""Publish the hosted projector from the stock helper's exact named dependency closure."""

import os
from pathlib import Path
import subprocess

from bootstrap_current_frame_preflight_e2e import COMPILER, EMPTY, retain_types
from bootstrap_stock_launcher_closure_e2e import selected
from unified_bootstrap_token_e2e import operand_guard_hash, prove_operand_writes
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create
from unified_first_block_e2e import package_tables
from unified_size_spelling_e2e import apply

GUARD = "e6fb8c5f80fdd3bbe7b3a4b25e1d9560cb114816945c9cba0d575349aefd2244"
PROJECTOR = "669373e90a6dd347f26b2743e13a9bc6de1debb750de885422d7fad1888abcbf"


def stored_guard(scanner):
    template = Path(__file__).resolve().parents[3] / "src/library/named_function_text/token_guard.rs"
    source = template.read_text().split('const STORED_SOURCE: &str = r#"')[1].split('"#;')[0]
    return source.replace("__scanner", scanner).replace("__scan_contract", EMPTY).replace("__", "")


def check_guard(tables):
    scanner = selected(tables, "scan")
    assert selected(tables, "operand_guard") == GUARD and selected(tables, "row_projector") == PROJECTOR
    guard = tables["functions"][GUARD]
    assert guard["providedContractHash"] == EMPTY
    assert guard["bodyHash"] == operand_guard_hash(scanner, EMPTY, stored=True)
    checks = prove_operand_writes(guard["semanticBody"], stored=True)
    print("Guard writes", checks, flush=True)


def publish_helper(client, stock, stdlib):
    old_guard = selected(stock, "operand_guard")
    old_projector = selected(stock, "row_projector")
    assert old_guard == "66c2af40bde20f3b669ee7c82f11f90f7fabaee2858140f66a64a5607354316b"
    assert old_projector == "5d727dccac8afe3e18d159ba970215031d362f477dc8fa7a0e15b31b2eecec50"
    replacements = {old_guard: GUARD, old_projector: PROJECTOR}
    ws = apply(
        client,
        create(client, COMPILER),
        "provider",
        [dict(op="put_import", type="native_package", library="stdlib", version=stdlib)],
    )
    ws, _ = retain_types(client, ws, package_tables(client, "stdlib"))
    contracts = [
        dict(
            op="put_contract",
            id=f"c{i}",
            rules=[
                dict(kind=r["kind"], predicate=r["predicate"]["expression"])
                for r in stock["contract_rules"].values()
                if r["contractHash"] == h
            ],
        )
        for i, h in enumerate(stock["contracts"])
    ]
    ws = apply(client, ws, "contracts", contracts)
    assert set(ws["identities"].values()) == set(stock["contracts"])

    def signature(row):
        return stock["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]

    interfaces = [
        dict(
            op="put_interface",
            id=f"i{i}",
            name=r["name"],
            signature=signature(r),
            public_contract=r["publicContractHash"],
        )
        for i, r in enumerate(stock["interfaces"].values())
    ]
    ws = apply(client, ws, "interfaces", interfaces)
    assert set(ws["identities"].values()) == set(stock["interfaces"])
    bindings = {b["implHash"]: b for b in stock["bindings"].values()}
    pending = set(bindings)
    assert len(pending) == len(stock["functions"]) == 34
    # Stage each dependency layer before resolving its callers. Reconstruct a
    # fresh package to avoid retaining displaced unbound implementations.
    edges = {
        k: {
            r["calleeImplHash"]
            for r in stock["verification_obligations"].values()
            if r["kind"] == "call_compatibility" and r["callerImplHash"] == k
        }
        for k in pending
    }
    while pending:
        batch = sorted(k for k in pending if not edges[k] & pending)
        assert batch
        operations = []
        pins = {}
        for pin in batch:
            row = stock["functions"][pin]
            binding = bindings[pin]
            body = row["canonicalBody"]
            if pin == old_guard:
                body = stored_guard(selected(stock, "scan"))
            elif pin == old_projector:
                assert body.count(old_guard) == 1
                body = body.replace(old_guard, GUARD)
            target = {k: row[k] for k in ("arch", "os") if row[k]}
            name = stock["interfaces"][binding["interfaceHash"]]["name"].split(".")[-1]
            pins[name] = replacements.get(pin, pin)
            operations.extend(
                [
                    dict(
                        op="put_function",
                        id=name,
                        signature=signature(row),
                        canonical_body=body,
                        provided_contract=row["providedContractHash"],
                        **target,
                    ),
                    dict(
                        op="bind",
                        interface=binding["interfaceHash"],
                        implementation=dict(local=name),
                        expected_implementation=None,
                        **target,
                    ),
                ]
            )
        print("Authoring", sorted(pins), flush=True)
        ws = apply(client, ws, f"layer{len(pending)}", operations)
        assert ws["identities"] == pins, ws["identities"]
        pending.difference_update(batch)
    verify(client, ws)
    publication = publish(client, ws)
    assert publication["version_hash"] == "a8719f6b3acc7e13a59265bf280361d69c5795e6c92319685a7c3accbaa4817d"
    cold = package_tables(client, COMPILER)
    assert set(cold["functions"]) == {replacements.get(k, k) for k in bindings}
    check_guard(cold)
    print("Published hosted dependencies", publication["version_hash"], flush=True)
    return publication


def check_parser(client, work):
    """Exercise the exact scan and guard bindings before the hosted publication."""
    from unified_bootstrap_token_e2e import (
        BUILD,
        PACKAGE,
        PLAIN,
        SIGNATURE,
        GUARD_SIGNATURE,
        public_function,
        source,
    )

    ws = apply(
        client,
        create(client, PACKAGE),
        "scan",
        [PLAIN, *public_function(PACKAGE, "scan", SIGNATURE, source())],
    )
    scanner = ws["identities"]["scan"]
    body = stored_guard(scanner)

    def proposal(text):
        return [PLAIN, *public_function(PACKAGE, "operand_guard", GUARD_SIGNATURE, text)]

    for label, before, after in (
        ("suffix", 'b"1i32"', 'b"2i32"'),
        ("stale", scanner, "0" * 64),
        ("bound", "slot < 4", "slot < 5"),
        ("binding", 'b"length"', 'b"Length"'),
        ("write", "result[slot] = 1", "result[slot] = 0"),
    ):
        changed = body.replace(before, after)
        assert changed != body
        failed = apply(client, ws, label, proposal(changed), succeeds=False)
        assert failed["code"] == "ValidationFailed", failed
    ws = apply(client, ws, "guard", proposal(body))
    assert ws["identities"]["operand_guard"] == GUARD
    verify(client, ws)
    pub = publish(client, ws)
    built = client.call(
        "build_package", dict(BUILD, optimize=False, expected_version_hash=pub["version_hash"])
    )
    symbol = built["exports"][PACKAGE + ".operand_guard"]
    code = """
fn main() {
    for n in 0u8..16 {
        let mut bits = [0u8; 4];
        for i in 0..4 { bits[i] = (n >> i) & 1; }
        let names = ["length", "capacity"];
        let a = names[bits[0] as usize];
        let b = names[bits[1] as usize];
        let x = bits[2];
        let y = bits[3];
        for text in [
            format!("{{ if ({a} < {b}) {{ return {x}i32; }} return {y}i32; }}"),
            format!("{{ if {a} < {b} {{ return {x}_i32; }} return {y}_i32; }}"),
        ] {
            let mut out = [0xa5; 6];
            assert!(llmlang_native::OPERANDS(text.as_bytes(),&mut out[1..5]).unwrap());
            assert_eq!(&out[1..5],&bits);
            assert_eq!([out[0], out[5]], [0xa5; 2]);
            for width in [0,1,2,3,5,6] {
                let original=out;
                assert!(!llmlang_native::OPERANDS(text.as_bytes(), &mut out[..width]).unwrap());
                assert_eq!(out, original);
            }
        }
    }
}
""".replace("OPERANDS", symbol)
    src = work / "parser.rs"
    src.write_text(code)
    exe = work / "parser"
    subprocess.run(
        [
            os.environ.get("RUSTC", "rustc"),
            "--edition=2021",
            "--extern",
            "llmlang_native=" + built["artifact"],
            src,
            "-o",
            exe,
        ],
        check=True,
        timeout=60,
    )
    subprocess.run([exe], check=True, timeout=10)
    print("32 parser cases, 192 wrong widths, 5 rejected source changes", flush=True)
