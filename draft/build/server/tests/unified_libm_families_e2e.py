"""Re-author the supported ordinary families of the shipped libm catalog."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from libm_guarded_float_e2e import operations
from unified_guarded_float_e2e import apply, author, create, native, records, rows, session


def families():
    names = {i["interfaceHash"]: i["name"] for i in rows("interfaces")}
    chosen = {b["implHash"] for b in rows("bindings")
              if not names[b["interfaceHash"]].startswith("libm.simd_") or
              names[b["interfaceHash"]].startswith("libm.simd_store_")}
    # The restoring F80 square root reaches U128 arithmetic. Both aliases
    # select one implementation, whose four private callees stay out too.
    chosen -= {b["implHash"] for b in rows("bindings")
               if names[b["interfaceHash"]] == "libm.sqrt_f80"}
    return chosen


def refusals(client):
    # Keep the original signature, target and contract, including the U128
    # helpers' preconditions. A rejected changeset must not move the workspace.
    ws = create(client, "libm")
    _, _, supported = operations(families())
    historical = {row["implHash"] for row in rows("functions")}
    ops, _, _ = operations(historical)
    by_id = {op["id"]: op for op in ops if "id" in op}
    counts = {}
    private = []
    for key in sorted(historical - supported):
        op = by_id["f" + key[:16]]
        signature = op["signature"]
        if "Vector<" in signature:
            expected = "the unified profile does not admit the Vector<"
        elif "asm_xmm_u64" in op["canonical_body"]:
            expected = "unsupported scalar operator"
        elif "asm_reg_u32" in op["canonical_body"]:
            expected = "expected a plain immutable local name"
        elif "u128" in op["canonical_body"]:
            expected = "arithmetic over U128 is not admitted"
        elif "call(" in op["canonical_body"]:
            expected = "unresolved exact float call"
        else:
            # Two other private normalization helpers have no entry without
            # the F80 square root. Check their syntax in a disposable project.
            assert "F80" in signature
            expected = None
        counts[expected] = counts.get(expected, 0) + 1
        ops = [by_id[op["provided_contract"]["local"]], op]
        if expected is None:
            private.extend(ops)
            continue
        error = apply(client, ws, "refuse" + key[:16], ops, succeeds=False)
        assert expected in error["message"], (key, error)
    assert sorted(counts.values()) == [1, 1, 1, 2, 2, 16]
    assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == 0
    assert apply(client, ws, "private_normalizers", private)["revision"] == 1
    print("Unsupported families and private dependencies", counts)


def small_oracle(build, root):
    """Exhaustive FP8 integral rounding with an independent rational decoder."""
    from fractions import Fraction
    import math
    import os
    import subprocess

    source = root / "compare_fp8.rs"
    lines = ["fn main() {"]
    for suffix, width, bias, limit in [("e4m3fn", 3, 7, 127), ("e5m2", 2, 15, 124)]:
        scale = 1 << width
        positive = {}
        for raw in range(limit):
            exponent, fraction = divmod(raw, scale)
            value = Fraction(fraction + (scale if exponent else 0), scale) * Fraction(2) ** (max(1, exponent) - bias)
            positive[value] = raw
        assert len(positive) == limit
        decoded = {raw: value for value, raw in positive.items()}
        for operation, rounded in [("floor", math.floor), ("ceil", math.ceil),
                                   ("trunc", math.trunc), ("round_ties_even", round)]:
            expected = []
            for bits in range(256):
                sign, magnitude = bits & 128, bits & 127
                if magnitude >= limit:
                    expected.append(bits)
                else:
                    n = rounded((-1 if sign else 1) * decoded[magnitude])
                    expected.append(sign | positive[abs(n)])
            name = operation + "_" + suffix
            symbol = build["exports"]["libm." + name]
            lines.append(f"""
                let expected: [u8; 256] = {expected};
                for bits in 0u8..=255 {{
                    let x = llmlang_native::F8{suffix.upper()}::from_bits(bits);
                    assert_eq!(llmlang_native::{symbol}(x).to_bits(), expected[bits as usize], "{name} {{bits}}");
                }}
            """)
    source.write_text("\n".join(lines + ["}"]))
    executable = root / "compare_fp8"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                    "llmlang_native=" + build["artifact"], "-o", executable, source], check=True)
    subprocess.run([executable], check=True, timeout=30)


def exercise(binary, packet, extended=False, wide=True):
    with TemporaryDirectory() as temp:
        state = Path(temp)
        for recovery in (False, True):
            # Reconstructing the nested restoring-square-root programs in
            # a debug build can take longer than the small-test startup limit.
            with daemon(binary, "--state-store", "file", "--state-dir", state,
                        startup_timeout=120 if recovery else 10) as (url, token):
                with connect_http(url, token=token, timeout=900) as conn:
                    client = TestSession(conn, state)
                    if not recovery:
                        chosen = families()
                        if not wide:
                            roots = {i["interfaceHash"] for i in rows("interfaces")
                                     if i["name"] in ("libm.sqrt_f32", "libm.sqrt_f64")}
                            chosen -= {b["implHash"] for b in rows("bindings") if b["interfaceHash"] in roots}
                        stored = author(client, additional=chosen, packet=packet, extended=extended)
                        assert len(stored) == (111 if wide else 105)
                    else:
                        assert records(client) == stored
                        build = client.call("build_package", {"package_name": "libm", "target": "linux-x86_64"})
                        native(build, state)
                        small_oracle(build, state)
                        print("Recovered and built", len(stored), "functions", len(build["exports"]), "exports")


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("packet", type=Path, nargs="?")
    parser.add_argument("--extended", action="store_true", help="Strengthen every empty floating contract")
    parser.add_argument("--skip-wide-sqrt", action="store_true", help="Omit F32/F64 square roots and private callees")
    args = parser.parse_args()
    binary = args.binary.resolve()
    with TemporaryDirectory() as temp, session(binary, Path(temp)) as client:
        refusals(client)
    exercise(binary, args.packet, args.extended, not args.skip_wide_sqrt)
