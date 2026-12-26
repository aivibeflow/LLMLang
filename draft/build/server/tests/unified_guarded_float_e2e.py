"""Re-author archived local calls as ordinary typed, pinned unified calls."""
from hashlib import sha256
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from libm_guarded_float_e2e import plan, rows
from mcp_e2e import scope
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest
from unified_cycle_e2e import publish


# These historical lane selectors alone use the old source cast spelling.
# Leave the shared historical plan and its serialized evidence unchanged.
LANE_CASTS = {
    "22bf7c0c1b9469beeeca9afd3ef9158d811a21a463c0c31826b23037688e2323":
        ("ae892c5121b55f1d0551cc3f8d9771b548dad28010d277acca6010d1ac531123", 4),
    "a8ae6c219a1f0e8b5f38d5dd0daf359e683aef318a62bdf19fde103a14be3860":
        ("fd6390580c7f7ae356a1e7ceb02d390b9679d9dd0a0bd5f312f4123caea52025", 4),
    "eeedef72e2b30986167a46115aa9486adfcd339935e7ed7189d9b8eafb4a1f24":
        ("ef02ef8e41d8ff91eb0b88713f223a835a58d5647f7f5255d938ebab5e4556fa", 1),
}


def active_lane_casts(functions):
    for key in LANE_CASTS.keys() & functions.keys():
        source = functions[key]["canonical_body"]
        assert (sha256(source.encode()).hexdigest(), source.count(" as Usize")) == LANE_CASTS[key]
        functions[key]["canonical_body"] = source.replace(" as Usize", " as USize")


def strengthen(ops, functions, providers):
    """Give portable public helpers independent ADR-043 guarantees."""
    plain = {op["id"] for op in ops if op["op"] == "put_contract" and not op["rules"]}
    widths = {"e4m3fn": 8, "e5m2": 8, "f16": 16, "f32": 32, "f64": 64, "f80": 80}
    for name, key in sorted(providers.items()):
        op = functions[key]
        if op["provided_contract"]["local"] not in plain:
            continue
        operation, _, suffix = name.rpartition("_")
        if suffix not in widths:
            continue
        if operation == "abs" and suffix == "f80":
            rule = "sign_exponent(result) == (sign_exponent(value) & 0x7fff) and significand(result) == significand(value)"
        elif operation in {"abs", "floor", "ceil", "trunc", "round_ties_even"}:
            rule = f"bits(result) == bits({operation}(value))"
        elif operation == "copysign":
            sign = 1 << (widths[suffix] - 1)
            rule = f"bits(result) == ((bits(magnitude) & {sign-1:#x}) | (bits(sign) & {sign:#x}))"
        elif operation in {"is_nan", "is_finite"}:
            rule = f"result == {operation}(value)"
        elif operation == "from_f32":
            rule = "rounds_to(value, result)"
        elif operation == "to_f32":
            rule = "not is_finite(value) or exact(value, result)"
        else:
            raise AssertionError(name)
        contract = "full_" + name
        ops.append({"op": "put_contract", "id": contract, "rules": [{"kind": "ensures", "predicate": rule}]})
        op["provided_contract"] = {"local": contract}

def prepared_plan(mutate, additional, extended, lanes):
    ops, ids, roots, closure, hardware = plan(True, mutate, additional)
    functions = {ids[o["id"]]: o for o in ops if o["op"] == "put_function"}
    active_lane_casts(functions)
    interfaces = {i["interfaceHash"]: i["name"] for i in rows("interfaces")}
    providers = {interfaces[b["interfaceHash"]].split(".")[1]: b["implHash"]
                 for b in rows("bindings") if not b["arch"] and b["implHash"] in closure}
    simd = {b["implHash"] for b in rows("bindings") if b["implHash"] in closure
            and interfaces[b["interfaceHash"]].startswith("libm.simd_")}
    # Strengthen the four empty helper contracts and retain every original
    # public requirement. ADR-043 includes signed zeros and nonfinite bits.
    for name, operation in [("trunc", "trunc"), ("trunc_f32", "trunc"),
                            ("abs_f32", "abs"), ("abs_f64", "abs")]:
        contract = "full_" + name
        ops.append({"op": "put_contract", "id": contract, "rules": [{
            "kind": "ensures", "predicate": f"bits(result) == bits({operation}(value))"}]})
        functions[providers[name]]["provided_contract"] = {"local": contract}
    for name in ["round_ties_even_f32", "round_ties_even_f64"]:
        contract = functions[providers[name]]["provided_contract"]["local"]
        rules = next(o for o in ops if o.get("id") == contract)["rules"]
        # Partition by the complete exponent. The two exterior ranges
        # include signed zeros, subnormals, infinities and NaN payloads.
        fraction, bias = (23, 127) if name.endswith("32") else (52, 1023)
        exponent = f"(bits(value) & {((2 * bias + 1) << fraction):#x})"
        guards = [f"{exponent} < {(bias - 1) << fraction:#x}",
                  f"{exponent} >= {(bias + fraction) << fraction:#x}"]
        guards.extend(f"{exponent} == {i << fraction:#x}" for i in range(bias - 1, bias + fraction))
        for guard in guards:
            rules.append({"kind": "ensures", "predicate":
                          f"not ({guard}) or (bits(result) == bits(round_ties_even(value)))"})
    if extended:
        strengthen(ops, functions, providers)
    if lanes:
        from unified_libm_lanes import lane_ops
        lane_contracts, lane_providers = lane_ops()
        replacements = {o["id"]: o for o in lane_providers if "id" in o}
        for op in ops:
            if op.get("id") in replacements:
                op.update(replacements[op["id"]])
        ops.extend(lane_contracts)
    return ops, ids, roots, closure, hardware, functions, providers, simd


def stage(client, workspace, prepared, *, check_targets=False):
    ops, ids, roots, closure, hardware, functions, providers, simd = prepared
    edited = apply(client, workspace, "contracts", [o for o in ops if o["op"] == "put_contract"])
    contracts = edited["identities"]
    for op in functions.values():
        op["provided_contract"] = contracts[op["provided_contract"]["local"]]
    current = {}
    dispatch = []
    while len(current) + len(dispatch) < len(closure):
        layer = []
        for key, op in functions.items():
            if key in current or op in dispatch:
                continue

            def exact(match):
                pin = providers[match.group(1)]
                return f'call("{current[pin]}", "{functions[pin]["provided_contract"]}", '

            try:
                body = re.sub(r'call\("([0-9a-f]{64})"', lambda m: f'call("{current[m.group(1)]}"',
                              op["canonical_body"])
                if key not in simd:
                    body = re.sub(r"libm::(\w+)\(", exact, body)
                elif "::simd_" in body:
                    dispatch.append(op)
                    continue
            except KeyError:
                continue
            layer.append({**op, "canonical_body": body})
        assert layer
        if check_targets:
            for op in layer:
                if ids[op["id"]] not in hardware:
                    continue
                for arch, system in [("", ""), ("aarch64", "linux"), ("x86_64", "macos")]:
                    failure = apply(client, edited, op["id"] + "target" + system,
                                    [{**op, "arch": arch, "os": system}], succeeds=False)
                    assert "F16C requires" in failure["message"], failure
                feature = op["canonical_body"].replace('cpu_supports("f16c")', 'cpu_supports("avx")')
                assert feature != op["canonical_body"]
                failure = apply(client, edited, op["id"] + "feature",
                                [{**op, "canonical_body": feature}], succeeds=False)
                assert "unsupported floating proof expression" in failure["message"], failure
                wrong = re.sub(r'(call\("[a-f0-9]{64}", ")[a-f0-9]{64}', r'\g<1>' + '0' * 64,
                               op["canonical_body"], count=1)
                assert wrong != op["canonical_body"]
                failure = apply(client, edited, op["id"] + "wrongpin",
                                [{**op, "canonical_body": wrong}], succeeds=False)
                assert "unresolved exact float call" in failure["message"], failure
        print("Staging", len(layer), "implementations")
        edited = apply(client, edited, f"stage{len(current)}", layer)
        current.update({ids[o["id"]]: edited["identities"][o["id"]] for o in layer})
    # Stage the platform bindings alongside their two dispatchers.
    exports = dispatch.copy()
    for op in ops:
        if op["op"] == "put_interface":
            implementation = next(b["implementation"]["local"] for b in ops
                                  if b["op"] == "bind" and b["interface"]["local"] == op["id"])
            exports.append({**op, "signature": functions[ids[implementation]]["signature"],
                            "public_contract": contracts[op["public_contract"]["local"]]})
        if op["op"] == "bind":
            provider = ids[op["implementation"]["local"]]
            exports.append({**op, "implementation": current.get(provider, op["implementation"])})
    edited = apply(client, edited, "exports", exports)
    current.update({ids[o["id"]]: edited["identities"][o["id"]] for o in dispatch})
    print("Staged", len(current), "implementations")
    return edited, current


def author(client, mutate=False, additional=(), packet=None, extended=False, lanes=False, builtin_review=None):
    prepared = prepared_plan(mutate, additional, extended, lanes)
    ops, ids, roots, closure, hardware, functions, providers, simd = prepared
    if builtin_review:
        from builtin_instruction_e2e import route_providers
        route_providers(ops)
    else:
        # Archive comparison retains the typed bodies, while current
        # ownership puts every raw operation in the builtin package.
        for op in ops:
            if op["op"] == "put_interface":
                op["name"] = op["name"].replace("libm.", "builtin.")
            if op["op"] == "put_function" and ids[op["id"]] in simd:
                op["canonical_body"] = op["canonical_body"].replace("libm::simd_", "builtin::simd_")
    edited, current = stage(client, create(client, "builtin"), prepared,
                            check_targets=not mutate and not additional)
    # A single family shares one verifier deadline. Retry only exhausted
    # deadlines while the same workspace is making progress. The verifier
    # validates its own receipts and rechecks the assumed bodies each time.
    previous = -1
    while True:
        preview = client.call("verify_workspace", scope(edited))["report"]
        report = preview["report"]
        checks = report["floating_checks"]
        pending = [r for r in checks if r["status"] != "VERIFIED"]
        verified = len(checks) - len(pending)
        if (mutate or report["status"] != "UNKNOWN" or verified <= previous or
                not pending or not all(r["status"] == "UNKNOWN" and
                    ("time limit" in r.get("diagnostic", "") or "deadline" in r.get("diagnostic", ""))
                    for r in pending)):
            break
        print("Deadline after", verified, "verified checks. Rechecking the same workspace.")
        previous = verified
    jobs = {row["implementation_hash"]: row for row in checks if row["kind"] == "body_conformance"}
    print(report["status"], len(checks), "checks")
    names = {current[key]: name for name, key in providers.items()}
    for row in checks:
        if row["status"] != "VERIFIED":
            print(names.get(row["implementation_hash"], row["implementation_hash"]), row["status"],
                  row.get("diagnostic"), row.get("failed"), str(row.get("predicate"))[:110])
    if mutate:
        assert not preview["ok"]
        failures = [row for row in jobs.values() if row["status"] != "VERIFIED"]
        assert len(failures) == 3 and all(r["status"] == "REJECTED" for r in failures), failures
        assert {r["counterexample"]["value"]["type"]: r["failed"] for r in failures} == {
            "F16": "word-definedness", "F32": "body-postcondition", "F64": "body-postcondition",
        }, failures
        client.call("commit_workspace", scope(edited), succeeds=False)
        return
    assert preview["ok"] and report["status"] == "PARTIALLY_VERIFIED", report["status"]
    if not additional:
        assert not report["no_behavioral_obligations"]
        assert set(current.values()) == set(jobs)
        assert len(checks) == 69
    expected = {(current[k], primitive) for k in simd
                for token, primitive in [("asm_", "register_asm"), ("cpu_supports(", "cpu_supports")]
                if token in functions[k]["canonical_body"]}
    actual = {(r["implementation_hash"], r["primitive"]) for r in report["primitive_boundaries"]
              if r["implementation_hash"] in {current[k] for k in simd} and r["status"] == "ASSUMED"}
    assert actual == expected, (actual, expected)
    assert len(report["primitive_boundaries"]) == 6 + len(expected)
    assert all(row["target"] == {"arch": "x86_64", "os": "linux"}
               for row in report["primitive_boundaries"])
    assert all(row["status"] == "VERIFIED" for row in checks)
    for key in roots:
        pin = current[key]
        boundaries = [row for row in report["primitive_boundaries"] if row["implementation_hash"] == pin]
        assert all(row["status"] == "ASSUMED" for row in boundaries)
        assert set(jobs[pin].get("primitive_assumptions", [])) == {
            row["primitive_contract_hash"] for row in boundaries}
        assert len(boundaries) == (2 if key in hardware else 0)
        if boundaries:
            assert {row["primitive"] for row in boundaries} == {"cpu_supports", "register_asm"}
    version = publish(client, edited)["version_hash"]
    print("Committed", version)
    if builtin_review:
        return builtin_review(client, version, report, ops, current)
    stored = records(client,"builtin")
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
    empty = sorted(pin for pin in current.values() if pin in report["no_behavioral_obligations"])
    if extended:
        platform = {current[k] for k in simd}
        if lanes:
            from unified_libm_lanes import check_lanes
            check_lanes(report)
            assert not empty
        else:
            assert set(empty) == platform - {pin for pin, _ in expected}
        assert set(current.values()) - platform == set(jobs)
    if simd:
        tables = client.call("inspect_spg", {"package_name": "builtin", "mode": "raw"})["tables"]
        edges = {(current[r["callerImplHash"]], current[r["calleeImplHash"]],
                  functions[r["calleeImplHash"]]["provided_contract"] if lanes else r["callerRequiredContractHash"])
                 for r in rows("verification_obligations")
                 if r["kind"] == "call_compatibility" and r["callerImplHash"] in simd}
        assert len(edges) == 4
        assert edges == {(r["callerImplHash"], r["calleeImplHash"], r["callerRequiredContractHash"])
                         for r in tables["verification_obligations"].values()
                         if r["kind"] == "call_compatibility" and r["callerImplHash"] in {current[k] for k in simd}}
    print("No behavioral obligations", len(empty))
    if packet:
        evidence = {"version": version, "language_version": "2.5.8.1.1",
                    "status": report["status"], "floating_checks": len(checks),
                    "implementations": dict(sorted(current.items())), "no_behavioral_obligations": empty,
                    "guarded": {current[k]: {"body": stored[current[k]]["bodyHash"],
                                             "contract": stored[current[k]]["providedContractHash"],
                                             "source": stored[current[k]]["canonicalBody"],
                                             "assumptions": jobs[current[k]].get("primitive_assumptions", [])}
                                for k in sorted(roots)},
                    "boundaries": report["primitive_boundaries"]}
        if lanes:
            evidence["lane_checks"] = len(report["sequence_checks"])
            evidence["lane_contracts"] = {r["implementation_hash"]: r["predicate"]
                                          for r in report["sequence_checks"] if r["kind"] == "body_conformance"}
        packet.write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n")
    return stored


def records(client, owner="libm"):
    return client.call("inspect_spg", {"package_name": owner, "mode": "raw"})["tables"]["functions"]


def native(build, root):
    # Use the scalar runtime reference implementation independently of
    # libm's ordinary code and the symbolic F16C models.
    exports = build["exports"]
    names = ["sqrt_f16", "to_f32_f16", "from_f32_f16", "round_ties_even_f32", "round_ties_even_f64"]
    aliases = "\n".join(f"use llmlang_native::{exports['builtin.' + name]} as {name};" for name in names)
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
    // These inputs are raw bits, independent of computed NaN arithmetic.
    for bits in [0x7f800000u32, 0x7f800001, 0x7fc12345, 0xff800000, 0xff812345, 0xffc00007] {
        assert_eq!(round_ties_even_f32(f32::from_bits(bits)).to_bits(), bits);
    }
    for bits in [0x7ff0000000000000u64, 0x7ff0000000000001, 0x7ff8123456789abc,
                 0xfff0000000000000, 0xfff0000000001234, 0xfff8000000000007] {
        assert_eq!(round_ties_even_f64(f64::from_bits(bits)).to_bits(), bits);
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
            stored = author(client, packet=Path(sys.argv[2]) if len(sys.argv)>2 else None)
        with session(binary, Path(directory)) as client:
            assert records(client,"builtin") == stored
            build = client.call("build_package", {"package_name": "builtin", "target": "linux-x86_64"})
            native(build, Path(directory))
            print("Recovered and built", len(stored))
    with TemporaryDirectory() as directory:
        with session(binary, Path(directory)) as client:
            author(client, True)
