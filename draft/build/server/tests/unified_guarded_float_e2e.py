"""Re-author archived local calls as ordinary typed, pinned unified calls."""
import os
import subprocess
import re
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from libm_guarded_float_e2e import plan, rows
from mcp_e2e import scope
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest
from unified_cycle_e2e import publish


def author(client, mutate=False):
    ops, ids, roots, closure, hardware = plan(True, mutate)
    functions = {ids[o["id"]]: o for o in ops if o["op"] == "put_function"}
    interfaces = {i["interfaceHash"]: i["name"] for i in rows("interfaces")}
    providers = {interfaces[b["interfaceHash"]].split(".")[1]: b["implHash"]
                 for b in rows("bindings") if not b["arch"] and b["implHash"] in closure}
    workspace = create(client, "libm")
    edited = apply(client, workspace, "contracts", [o for o in ops if o["op"] == "put_contract"])
    contracts = edited["identities"]
    for op in functions.values():
        op["provided_contract"] = contracts[op["provided_contract"]["local"]]
    current = {}
    while len(current) < len(closure):
        layer = []
        for key, op in functions.items():
            if key in current:
                continue

            def exact(match):
                pin = providers[match.group(1)]
                return f'call("{current[pin]}", "{functions[pin]["provided_contract"]}", '

            try:
                body = re.sub(r'call\("([0-9a-f]{64})"', lambda m: f'call("{current[m.group(1)]}"',
                              op["canonical_body"])
                body = re.sub(r"libm::(\w+)\(", exact, body)
            except KeyError:
                continue
            layer.append({**op, "canonical_body": body})
        assert layer
        if not mutate:
            for op in layer:
                if ids[op["id"]] not in hardware:
                    continue
                for arch, system in [("", ""), ("aarch64", "linux"), ("x86_64", "macos")]:
                    failure = apply(client, edited, op["id"] + "target" + system,
                                    [{**op, "arch": arch, "os": system}], succeeds=False)
                    assert "F16C requires" in failure["message"], failure
                wrong = re.sub(r'(call\("[a-f0-9]{64}", ")[a-f0-9]{64}', r'\g<1>' + '0' * 64,
                               op["canonical_body"], count=1)
                assert wrong != op["canonical_body"]
                failure = apply(client, edited, op["id"] + "wrongpin",
                                [{**op, "canonical_body": wrong}], succeeds=False)
                assert "unresolved exact float call" in failure["message"], failure
        print("Staging", [o["id"] for o in layer])
        edited = apply(client, edited, f"stage{len(current)}", layer)
        current.update({ids[o["id"]]: edited["identities"][o["id"]] for o in layer})
    exports = []
    for op in ops:
        if op["op"] == "put_interface":
            implementation = next(b["implementation"]["local"] for b in ops
                                  if b["op"] == "bind" and b["interface"]["local"] == op["id"])
            exports.append({**op, "signature": functions[ids[implementation]]["signature"],
                            "public_contract": contracts[op["public_contract"]["local"]]})
        if op["op"] == "bind":
            exports.append({**op, "implementation": current[ids[op["implementation"]["local"]]]})
    edited = apply(client, edited, "exports", exports)
    preview = client.call("verify_workspace", scope(edited))["report"]
    report = preview["report"]
    checks = report["floating_checks"]
    jobs = {row["implementation_hash"]: row for row in checks if row["kind"] == "body_conformance"}
    print(report["status"], len(checks), "checks")
    if mutate:
        assert not preview["ok"]
        failures = [row for row in jobs.values() if row["status"] != "VERIFIED"]
        assert len(failures) == 3 and all(r["status"] == "REJECTED" for r in failures), failures
        assert {r["counterexample"]["value"]["type"]: r["failed"] for r in failures} == {
            "F16": "word-definedness", "F32": "body-postcondition", "F64": "body-postcondition",
        }, failures
        client.call("commit_workspace", scope(edited), succeeds=False)
        return
    assert preview["ok"] and report["status"] == "PARTIALLY_VERIFIED", report
    assert len(checks) == 52 and all(row["status"] == "VERIFIED" for row in checks)
    for key in roots:
        pin = current[key]
        boundaries = [row for row in report["primitive_boundaries"] if row["implementation_hash"] == pin]
        assert all(row["status"] == "ASSUMED" for row in boundaries)
        assert set(jobs[pin].get("primitive_assumptions", [])) == {
            row["primitive_contract_hash"] for row in boundaries}
        assert len(boundaries) == (2 if key in hardware else 0)
    print("Committed", publish(client, edited)["version_hash"])
    stored = records(client)
    assert set(stored) == set(current.values())
    for key, pin in current.items():
        row = stored[pin]
        assert row["canonicalTextVersion"] == 1
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert row["providedContractHash"] == functions[key]["provided_contract"]
        assert row["arch"] == functions[key]["arch"] and row["os"] == functions[key]["os"]
        identity = {"function_signature_hash": row["functionSignatureHash"],
                    "body_hash": row["bodyHash"], "provided_contract_hash": row["providedContractHash"]}
        if row["arch"]:
            identity.update(arch=row["arch"], os=row["os"])
        assert pin == digest("llmlang-implementation/v2", identity)
        if key in roots:
            assert "call(" in row["canonicalBody"]
            assert ("cpu_supports(" in row["canonicalBody"]) == (key in hardware)
    print("No behavioral obligations", [functions[key]["signature"] for key, pin in current.items()
                                         if pin in report["no_behavioral_obligations"]])
    return stored


def records(client):
    return client.call("inspect_spg", {"package_name": "libm", "mode": "raw"})["tables"]["functions"]


def native(build, root):
    # Use the scalar runtime reference implementation independently of
    # libm's ordinary code and the symbolic F16C models.
    exports = build["exports"]
    names = ["sqrt_f16", "to_f32_f16", "from_f32_f16", "round_ties_even_f32", "round_ties_even_f64"]
    aliases = "\n".join(f"use llmlang_native::{exports['libm.' + name]} as {name};" for name in names)
    source = root / "compare.rs"
    source.write_text(aliases + r"""
use llmlang_native::F16;

fn narrow(x: f32) {
    assert_eq!(from_f32_f16(x).to_bits(), F16::from_f64(x as f64).to_bits(), "{x:?}");
}

fn round(x: f32, y: f64) {
    assert_eq!(round_ties_even_f32(x).to_bits(), x.round_ties_even().to_bits(), "{x:?}");
    assert_eq!(round_ties_even_f64(y).to_bits(), y.round_ties_even().to_bits(), "{y:?}");
}

fn main() {
    println!("F16C available {}", std::is_x86_feature_detected!("f16c"));
    for bits in 0..=u16::MAX {
        let half = F16::from_bits(bits);
        let value = half.to_f64();
        assert_eq!(sqrt_f16(half).to_bits(), half.sqrt().to_bits(), "{bits:#06x}");
        let wide = to_f32_f16(half);
        if value.is_nan() {
            assert!(wide.is_nan());
        } else {
            assert_eq!(wide.to_bits(), (value as f32).to_bits(), "{bits:#06x}");
            round(value as f32, value);
        }
        narrow(value as f32);
        if bits < 0x7bff {
            let next = F16::from_bits(bits + 1).to_f64();
            let mid = (((value + next) / 2.) as f32).to_bits();
            for input in (mid - 1)..=(mid + 1) {
                narrow(f32::from_bits(input));
                narrow(-f32::from_bits(input));
            }
        }
        let tie = bits as f64 - 32767.5;
        round(tie as f32, tie);
    }
    for x in [65519., 65520., 65521., f32::MAX, f32::INFINITY, f32::from_bits(0x7f800001)] {
        narrow(x);
        narrow(-x);
    }
    for n in [22,23,30,31,32,51,52,62,63,64] {
        let x = 2f32.powi(n).to_bits();
        let y = 2f64.powi(n).to_bits();
        for delta in [0,1,2] {
            round(f32::from_bits(x-delta), f64::from_bits(y-u64::from(delta)));
            round(-f32::from_bits(x-delta), -f64::from_bits(y-u64::from(delta)));
        }
    }
}
""")
    executable = root / "compare"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                    "llmlang_native=" + build["artifact"], "-o", executable, source], check=True)
    subprocess.run([executable], check=True, timeout=60)


if __name__ == "__main__":
    binary = Path(sys.argv[1]).resolve()
    with TemporaryDirectory() as directory:
        with session(binary, Path(directory)) as client:
            stored = author(client)
        with session(binary, Path(directory)) as client:
            assert records(client) == stored
            build = client.call("build_package", {"package_name": "libm", "target": "linux-x86_64"})
            native(build, Path(directory))
            print("Recovered and built", len(stored))
    with TemporaryDirectory() as directory:
        with session(binary, Path(directory)) as client:
            author(client, True)
