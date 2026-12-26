"""Re-author the supported ordinary families of the shipped libm catalog."""
import json
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory

from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from libm_guarded_float_e2e import operations
from unified_libm_simd import simd_oracle
from unified_guarded_float_e2e import LANE_CASTS, active_lane_casts, apply, author, create, native, records, rows, session


def families(include_private=True):
    names = {i["interfaceHash"]: i["name"] for i in rows("interfaces")}
    chosen = {b["implHash"] for b in rows("bindings")}
    # The restoring F80 square root reaches U128 arithmetic. Both aliases
    # select one implementation. Keep its two independent normalizers private.
    chosen -= {b["implHash"] for b in rows("bindings")
               if names[b["interfaceHash"]] == "libm.sqrt_f80"}
    if include_private:
        _, _, reachable = operations(chosen)
        private = {r["implHash"] for r in rows("functions")
                   if r["implHash"] not in reachable and "f80::" in r["canonicalBody"]
                   and "call(" not in r["canonicalBody"] and "u128" not in r["canonicalBody"]}
        assert len(private) == 2
        chosen.update(private)
    return chosen


def refusals(client):
    # Keep the original signature, target and contract, including the U128
    # helpers' preconditions. A rejected changeset must not move the workspace.
    ws = create(client, "libm")
    _, _, supported = operations(families(False))
    historical = {row["implHash"] for row in rows("functions")}
    ops, _, _ = operations(historical)
    by_id = {op["id"]: op for op in ops if "id" in op}
    selectors = {key: by_id["f" + key[:16]] for key in LANE_CASTS}
    active_lane_casts(selectors)
    for key, op in selectors.items():
        contract = by_id[op["provided_contract"]["local"]]
        for spelling in ("Usize", "usize", "ISize", "IWord", "UWord", "U64"):
            changed = op["canonical_body"].replace(" as USize]", f" as {spelling}]", 1)
            assert changed != op["canonical_body"]
            error = apply(client, ws, key[:12] + spelling, [contract, {**op, "canonical_body": changed}],
                          succeeds=False)
            assert "unsupported SIMD" in error["message"], error
    # These edits preserve the prototype. None can acquire the unedited
    # instruction's identity or borrow its feature or target preconditions.
    for before, after in [('cpu_supports("sse4a")', 'cpu_supports("sse3")'),
                          ('cpu_supports("sse4.2")', 'cpu_supports("sse4.1")'),
                          ('cpu_supports("ssse3")', 'cpu_supports("sse3")'),
                          ('paddd {dst}', 'paddw {dst}'),
                          ('<< 8u8) | ((width', '<< 7u8) | ((width'),
                          ('0x82f6_3b78u32', '0x82f6_3b79u32'),
                          ('right[3] as I64', 'right[2] as I64'),
                          ('0x7ff8_0000i32', '0x7ff0_0000i32')]:
        original, = [o for o in ops if before in o.get("canonical_body", "")]
        contract = by_id[original["provided_contract"]["local"]]
        changed = {**original, "canonical_body": original["canonical_body"].replace(before, after)}
        error = apply(client, ws, f"edit{ops.index(original)}{len(before)}", [contract, changed], succeeds=False)
        assert "unsupported SIMD" in error["message"], error
    for arch, system in [("", ""), ("aarch64", "linux"), ("x86_64", "macos")]:
        error = apply(client, ws, "target" + system, [contract, {**original, "arch": arch, "os": system}],
                      succeeds=False)
        assert "SIMD requires Linux x86-64" in error["message"], error
    counts = {}
    private = []
    for key in sorted(historical - supported):
        op = by_id["f" + key[:16]]
        signature = op["signature"]
        if "u128" in op["canonical_body"]:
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
    assert sorted(counts.values()) == [1, 2, 2]
    assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == 0
    assert apply(client, ws, "private_normalizers", private)["revision"] == 1
    print("Unsupported families and private dependencies", counts)


def small_oracle(build, root, *, owner="builtin"):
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
            symbol = build["exports"][owner + "." + name]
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


def cold_build(client):
    # Compilation rechecks the guarded subset on the recovered publication.
    # Its shared deadline is independent of the authoring verification.
    previous = 0
    while True:
        reply = client.client.call_tool("build_package", {"package_name":"builtin", "target":"linux-x86_64"})
        if not reply.get("isError"):
            return reply["structuredContent"]
        error = reply.get("structuredContent") or json.loads(reply["content"][0]["text"])
        result = error["verification"]["report"]["report"]
        pending = [c for c in result["floating_checks"] if c["status"] != "VERIFIED"]
        verified = len(result["floating_checks"]) - len(pending)
        assert (error["code"] == "VerificationFailed" and result["status"] == "UNKNOWN"
                and verified > previous and pending and all(c["status"] == "UNKNOWN"
                and c.get("diagnostic") == "verification time limit" for c in pending)), error["message"]
        print("Cold deadline after", verified, "checks. Rechecking the same publication.")
        previous = verified


def exercise(binary, packet, extended=False, wide=True, lanes=False):
    with TemporaryDirectory() as temp:
        for recovery in (False, True):
            state = Path(temp) / ("cold" if recovery else "author")
            state.mkdir()
            if recovery:
                previous = Path(temp) / "author"
                shutil.copytree(previous / "packages", state / "packages")
                shutil.copyfile(previous / "state.pb", state / "state.pb")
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
                        stored = author(client, additional=chosen, packet=packet, extended=extended, lanes=lanes)
                        assert len(stored) == (131 if wide else 125)
                    else:
                        assert records(client,"builtin") == stored
                        build = cold_build(client)
                        native(build, state)
                        small_oracle(build, state)
                        simd_oracle(build, state)
                        print("Recovered and built", len(stored), "functions", len(build["exports"]), "exports")


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("packet", type=Path, nargs="?")
    parser.add_argument("--extended", action="store_true", help="Strengthen every empty floating contract")
    parser.add_argument("--skip-wide-sqrt", action="store_true", help="Omit F32/F64 square roots and private callees")
    parser.add_argument("--lanes", action="store_true", help="Add lane contracts to the extended family")
    args = parser.parse_args()
    binary = args.binary.resolve()
    with TemporaryDirectory() as temp, session(binary, Path(temp)) as client:
        refusals(client)
    exercise(binary, args.packet, args.extended or args.lanes, not args.skip_wide_sqrt, args.lanes)
