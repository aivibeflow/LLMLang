"""Replay a candidate bounded projector against an authenticated native capture.

The inputs are the complete Rust translation unit captured at rustc, the selected
projector record with its baseline exports, the scoped publication, and O0/O3
build_inputs receipts. The fixture adds a test-only sibling Rust item. It never
authors a compact command or stages a launcher.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_scoped_command_projector_e2e import (
    RUST_LITERALS_AND_COMMENTS, emitted_item,
)
from bootstrap_spg_framing_e2e import field_bytes
from unified_first_block_e2e import COMPILER, command_build_links, projector_windows
from unified_stdlib_vector_e2e import (
    ACTIVE_RENDERER_PROJECTOR, ARCHIVED_RENDERER_LINKS, SOURCE_REWRITES,
    rewrite_fixture, run_native_witness,
)
from unified_size_spelling_e2e import digest


CANDIDATE = "bounded_current_projector_candidate"
NATIVE_SYMBOL = re.compile(rb"\bllmlang_source_[0-9a-f]{64}\b")
MODE_FOUR_LINKS = b"8467d0fcc441b3e7a60b61736a57c534afb80b3106d6abaeaa74947af2cd668f"


def masked(source):
    """Expose only Rust code while preserving every original byte offset."""
    return RUST_LITERALS_AND_COMMENTS.sub(lambda match: b" " * len(match[0]), source)


def bounded_item(full, selected_symbol, launcher_symbol):
    """Remove the single adjacent launcher branch, preserving every retained byte."""
    prototype = rb"^pub fn " + selected_symbol.encode() + rb"\s*\("
    assert re.match(prototype, full), "expected the actual selected projector item"
    start = masked(full).index(b"{")
    body = full[start:]
    opening, cut, resume = projector_windows(body.decode())
    assert 0 < opening < cut < resume < len(body)
    removed = masked(body[cut:resume])
    retained = masked(body[:cut] + body[resume:])
    assert re.match(rb"\s*if\s+source_mode\s*==\s*4\s*\{", removed)
    assert re.match(rb"\s*if\s+source_mode\s*==\s*3\s*\{", masked(body[resume:]))
    assert NATIVE_SYMBOL.findall(removed).count(launcher_symbol.encode()) == 1
    assert launcher_symbol.encode() not in NATIVE_SYMBOL.findall(retained)
    header = full[:start].replace(selected_symbol.encode(), CANDIDATE.encode(), 1)
    candidate = (header + body[:opening] + b" if source_mode > 3 { return Ok(Vec::new()); } "
                 + body[opening:cut] + body[resume:])
    return candidate, (start + opening, start + cut, start + resume)


def check_cut_controls(full, symbol, launcher, cuts):
    """Fail if the authenticated cut moves, duplicates, or matches a non-launcher mode."""
    _, cut, resume = cuts
    branch = full[cut:resume]
    wrong_mode, changed = re.subn(rb"(if\s+source_mode\s*==\s*)4\b", rb"\g<1>2", branch, count=1)
    assert changed == 1
    for different in (
        full[:cut] + wrong_mode + full[resume:],
        full[:cut] + branch + branch + full[resume:],
        full[:cut] + full[resume:-1] + branch + full[-1:],
    ):
        try:
            bounded_item(different, symbol, launcher)
        except (AssertionError, ValueError):
            continue
        raise AssertionError("different launcher window reached the bounded fixture")


def check_capture(compiled, selected, publication, receipts):
    """Tie native source and exact helper symbols to the selected row and build receipts."""
    row = selected["projector"]
    assert (row["arch"], row["os"], row["canonicalTextVersion"]) == ("x86_64", "linux", 1)
    assert digest("llmlang-semantic-ast/v1", row["semanticBody"]) == row["bodyHash"]
    assert digest("llmlang-implementation/v2", {
        "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
        "provided_contract_hash": row["providedContractHash"], "arch": row["arch"], "os": row["os"],
    }) == row["implHash"]
    assert set(receipts) == {"0", "3"}
    source_digest = hashlib.sha256(compiled).hexdigest()
    exports = selected["baseline"]["exports"]
    names = (ACTIVE_RENDERER_PROJECTOR, "rewrite_launcher", "rewrite_renderer")
    symbols = [exports[f"{COMPILER}.{name}"] for name in names]
    assert symbols[0] == f"llmlang_source_{row['implHash']}"
    pins = {symbol.removeprefix("llmlang_source_") for symbol in symbols}
    links = None
    for level, receipt in receipts.items():
        assert receipt["package_name"] == COMPILER and receipt["target"] == "linux-x86_64"
        assert receipt["artifact_kind"] == "native" and receipt["optimize"] is (level == "3")
        assert receipt["generated_source_sha256"] == source_digest
        assert pins <= {edge["impl_hash"] for edge in receipt["bindings"] if edge["package_name"] == COMPILER}
        pair = command_build_links({"build_inputs": receipt}, publication)
        assert links is None or pair == links
        links = pair
    assert links != ARCHIVED_RENDERER_LINKS
    return symbols, links, source_digest


def row_frame(body, pin, contract, signature, subject, arch=b"", os_name=b""):
    return field_bytes([pin, body, contract, signature, arch, os_name, signature, subject])


def run_cases(work, artifact, level, symbols, links, contract):
    """Run the retained renderer and compare the omitted route with the original native item."""
    projector, launcher, renderer = symbols
    _, launcher_body, _, _, _ = rewrite_fixture(SOURCE_REWRITES["rewrite_launcher"])
    _, renderer_body, _, _, _ = rewrite_fixture(SOURCE_REWRITES["rewrite_renderer"])
    launch_pin = b"55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45"
    launch_signature = b"c" * 64
    render_pin = b"bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3"
    render_signature = b"92cc8408632a0ca1e8854bdc7a9a0fc230e49f614542ad8cd54c40e4dab9bef8"
    launch = row_frame(launcher_body, launch_pin, contract, launch_signature, b"() -> U8", b"x86_64", b"linux")
    render = row_frame(renderer_body, render_pin, contract, render_signature,
                       b"(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec")
    run_native_witness(work, {"artifact": artifact}, level, "bounded-projector-witness", f"""
fn main() {{
    let full = llmlang_native::{projector};
    let bounded = llmlang_native::{CANDIDATE};
    let contract = b"{contract.decode()}";
    let launch = &{list(launch)};
    let launch_pin = b"{launch_pin.decode()}";
    let launch_sig = b"{launch_signature.decode()}";
    let launch_links = b"{MODE_FOUR_LINKS.decode()}";
    let original = full(launch, launch_pin, contract, launch_sig, 4, launch_links).unwrap();
    assert!(!original.is_empty());
    assert_eq!(original, llmlang_native::{launcher}(&{list(launcher_body)}).unwrap());
    for mode in [4, 255] {{
        assert!(bounded(launch, launch_pin, contract, launch_sig, mode, launch_links).unwrap().is_empty());
    }}

    let render = &{list(render)};
    let render_pin = b"{render_pin.decode()}";
    let render_sig = b"{render_signature.decode()}";
    let links = &{list(links)};
    let original = full(render, render_pin, contract, render_sig, 3, links).unwrap();
    assert_eq!(original.len(), 10698);
    assert_eq!(original, llmlang_native::{renderer}(&{list(renderer_body)}).unwrap());
    assert_eq!(bounded(render, render_pin, contract, render_sig, 3, links).unwrap(), original);
    for pair in [&links[..127], &{list(ARCHIVED_RENDERER_LINKS)}[..]] {{
        assert!(bounded(render, render_pin, contract, render_sig, 3, pair).unwrap().is_empty());
    }}
    assert!(bounded(&render[..render.len()-1], render_pin, contract, render_sig, 3, links).unwrap().is_empty());
}}
""")


def compare(compiled, selected, publication, receipts, work):
    symbols, links, source_digest = check_capture(compiled, selected, publication, receipts)
    projector, launcher, _ = symbols
    full = emitted_item(compiled, projector)
    bounded, cuts = bounded_item(full, projector, launcher)
    check_cut_controls(full, projector, launcher, cuts)
    rustc = os.environ.get("RUSTC", "rustc")
    version = subprocess.check_output([rustc, "--version"], text=True).strip()
    assert all(receipt["rustc"] == version for receipt in receipts.values())
    combined = work / "bounded-projector-context.rs"
    combined.write_bytes(compiled + b"\n" + bounded + b"\n")
    for level in (0, 3):
        artifact = work / f"libllmlang_native_bounded_{level}.rlib"
        subprocess.run([
            rustc, "--edition=2021", "--crate-name", "llmlang_native", "--crate-type", "rlib",
            "--target", "x86_64-unknown-linux-gnu", "-C", "target-cpu=x86-64", "-C", "overflow-checks=yes",
            "-C", f"opt-level={level}", str(combined), "-o", str(artifact),
        ], check=True, capture_output=True, timeout=120)
        run_cases(work, artifact, level, symbols, links, selected["projector"]["providedContractHash"].encode())
    return {"capture_sha256": source_digest, "target": "linux-x86_64", "rustc": version,
            "version_hash": publication["version_hash"], "projector_impl_hash": selected["projector"]["implHash"],
            "native_item_bytes": len(full), "native_item_cut_offsets": cuts,
            "bounded_bytes": len(bounded), "bounded_sha256": hashlib.sha256(bounded).hexdigest(),
            "optimization_levels": [0, 3]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiled_source", type=Path)
    parser.add_argument("selected_projector", type=Path)
    parser.add_argument("scoped_publication", type=Path)
    parser.add_argument("build_receipts", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-current-compact-projector-") as directory:
        result = compare(args.compiled_source.read_bytes(), json.loads(args.selected_projector.read_bytes()),
                         json.loads(args.scoped_publication.read_bytes()), json.loads(args.build_receipts.read_bytes()),
                         Path(directory))
    print(json.dumps(result, indent=2, sort_keys=True), flush=True)
