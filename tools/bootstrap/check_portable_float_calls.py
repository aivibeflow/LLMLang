"""Exercise current local libm calls via ordinary MCP, without a full libm reverify."""
import argparse
import json
from pathlib import Path
import re

import current_libm_provider as lib
from unified_cycle_e2e import publish, scope
from unified_size_spelling_e2e import apply, create, public_function
from verification_maintained_cache import session

PINS = json.loads((lib.io.ROOT / "draft/src/library/named_function_text/portable_float_pins.json").read_bytes())


def wrapper(name, signature, rule):
    args = "magnitude, sign" if signature.startswith("(magnitude:") else "value"
    fn, api, bind = public_function("libm", "observe_" + name, signature, f"{{ libm::{name}({args}) }}")
    return [dict(fn, provided_contract=rule), dict(api, public_contract=rule), bind]


def catalog(c):
    pub = c.call("import_package", dict(path=str(lib.CORE / "libm")))
    lib.check_publication(pub)
    t = lib.package_tables(c, "libm")
    assert len(t["functions"]) == 121 and len(t["bindings"]) == 143
    pins = {}
    layers = []
    for b in t["bindings"].values():
        api = t["interfaces"][b["interfaceHash"]]
        sig = t["function_signatures"][api["functionSignatureHash"]]["functionSignatureContent"]
        if not re.search("F16|F32|F64", sig) or re.search("F80|F8E", sig):
            continue
        name = api["name"].removeprefix("libm.")
        assert name not in pins and not b["arch"] and not b["os"]
        pin = b["implHash"]
        pins[name] = [pin, api["publicContractHash"]]
        # Alias calls have the same semantic body. Exercise them independently.
        layer = next((group for group in layers if pin not in group), None)
        if layer is None:
            layer = {}
            layers.append(layer)
        layer[pin] = wrapper(name, sig, t["functions"][pin]["providedContractHash"])
    assert pins == PINS and len(pins) == 58 and len(layers[0]) == 35
    for group in layers:
        ws = c.call("open_workspace", dict(package_name="libm"))
        edited = apply(c, ws, "named", sum(group.values(), []))
        print("admitted", len(group), edited["revision"], flush=True)


def stage(c, names):
    ops, ids, _, _, _, functions, providers, _ = lib.active.numerical_plan()
    keep = {providers[n] for n in names}
    while True:
        more = set()
        for k in keep:
            source = functions[k]["canonical_body"]
            more.update(providers[n] for n in re.findall(r"libm::(\w+)\(", source))
            more.update(re.findall(r'call\("([a-f0-9]{64})"', source))
        if more <= keep:
            break
        keep.update(more)
    exports = [o for o in ops if o.get("name", "").split(".")[-1] in names]
    interfaces = {e["id"] for e in exports}
    binds = [o for o in ops if o["op"] == "bind" and o["interface"]["local"] in interfaces]
    contracts = {functions[k]["provided_contract"]["local"] for k in keep}
    contracts.update(o["public_contract"]["local"] for o in exports)
    selected = [o for o in ops if o.get("id") in contracts] + exports + binds
    subset = {k: f for k, f in functions.items() if k in keep}
    plan = selected, ids, keep, keep, set(), subset, providers, set()
    ws, current = lib.active.floating.stage(c, create(c, "libm"), plan)
    callers = []
    for name in names:
        assert current[providers[name]] == PINS[name][0]
        f = functions[providers[name]]
        callers.extend(wrapper(name, f["signature"], f["provided_contract"]))
    return ws, callers, current


def exercise(c, names):
    ws, ops, pins = stage(c, names)
    edited = apply(c, ws, "named", ops)
    print("applied", len(pins), len(names), flush=True)
    result = c.call("verify_workspace", scope(edited))["report"]
    report = result["report"]
    checks = report["floating_checks"]
    pending = [r for r in checks if r["status"] != "VERIFIED"]
    print(report["status"], len(checks), len(pending), str(pending[:1])[:320], flush=True)
    assert result["ok"] and report["status"] == "VERIFIED" and not report["primitive_boundaries"]
    assert not pending
    pub = publish(c, edited)
    print("published", pub["version_hash"], flush=True)
    t = lib.package_tables(c, "libm")
    for name in names:
        key = edited["identities"]["observe_" + name]
        edge, = (e for e in t["verification_obligations"].values()
                 if e["kind"] == "call_compatibility" and e["callerImplHash"] == key)
        assert [edge["calleeImplHash"], edge["callerRequiredContractHash"]] == PINS[name]
    built = c.call("build_package", dict(package_name="libm", target="linux-x86_64"))
    return built


def controls(c):
    t = lib.package_tables(c, "libm")
    ws = c.call("open_workspace", dict(package_name="libm"))
    impl, public = PINS["abs_f32"]
    assert public != t["functions"][impl]["providedContractHash"]
    api, = (key for key, row in t["interfaces"].items() if row["name"] == "libm.abs_f32")
    replacement = dict(op="put_function", id="mutant", signature="(value: F32) -> F32",
                       canonical_body="{ -value }", provided_contract=public)
    bind = dict(op="bind", interface=api, implementation={"local": "mutant"}, expected_implementation=impl)
    cases = {
        "override": [dict(bind, arch="x86_64", os="linux", implementation=impl, expected_implementation=None)],
        "replace": [replacement, bind],
        "wrongdirect": [dict(replacement, canonical_body=f'{{ call("{impl}", "{public}", value) }}')],
        "wrongarg": [dict(replacement, canonical_body="{ libm::abs_f64(value) }")],
        "arity": [dict(replacement, canonical_body="{ libm::copysign_f32(value) }")],
        "unknown": [dict(replacement, canonical_body="{ libm::abs_F32(value) }")],
    }
    for key, ops in cases.items():
        error = apply(c, ws, key, ops, succeeds=False)
        print(key, error["code"], error["message"][:110], flush=True)
        assert error["code"] == "ValidationFailed"
        if key in ("override", "replace"):
            assert "wrong portable float binding" in error["message"]
        if key == "wrongdirect":
            assert "unresolved exact float call" in error["message"]
        assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    bad = apply(c, ws, "wrongresult", [
        dict(op="put_contract", id="falseclaim", rules=[dict(kind="ensures", predicate="bits(result) == bits(value)")]),
        dict(replacement, canonical_body="{ libm::abs_f32(value) }", provided_contract={"local": "falseclaim"}),
    ])
    report = c.call("verify_workspace", scope(bad))["report"]
    assert not report["ok"] and any(row["status"] == "REJECTED"
        and row["implementation_hash"] == bad["identities"]["mutant"]
        for row in report["report"]["floating_checks"])
    assert c.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"
    print("wrong guarantee rejected", flush=True)


def native(build, root, arm):
    import subprocess
    imports = [f"use llmlang_native::{symbol} as {name.split('.')[1]};"
               for name, symbol in build["exports"].items() if name.startswith("libm.observe_")]
    source = r"""
use llmlang_native::F16;
fn main() {
    for raw in 0..=u16::MAX {
        let x = F16::from_bits(raw);
        assert_eq!(observe_abs_f16(x).to_bits(), raw & 0x7fff);
        assert_eq!(observe_copysign_f16(x, F16::from_bits(!raw)).to_bits(), raw ^ 0x8000);
        // Sweep sign, exponent and high payload bits, with a low payload bit too.
        for low in [0, 1] {
            let a = (u32::from(raw) << 16) | low;
            let b = (u64::from(raw) << 48) | u64::from(low);
            let (f, d) = (f32::from_bits(a), f64::from_bits(b));
            assert_eq!(observe_abs_f32(f).to_bits(), a & 0x7fffffff);
            assert_eq!(observe_abs_f64(d).to_bits(), b & 0x7fffffffffffffff);
            assert_eq!(observe_copysign_f32(f, f32::from_bits(!a)).to_bits(), a ^ (1 << 31));
            assert_eq!(observe_copysign_f64(d, f64::from_bits(!b)).to_bits(), b ^ (1 << 63));
            assert_eq!(observe_is_nan_f32(f), a & 0x7fffffff > 0x7f800000);
            assert_eq!(observe_is_finite_f32(f), a & 0x7fffffff < 0x7f800000);
            assert_eq!(observe_is_nan_f64(d), b & 0x7fffffffffffffff > 0x7ff0000000000000);
            assert_eq!(observe_is_finite_f64(d), b & 0x7fffffffffffffff < 0x7ff0000000000000);
        }
    }
}
""" if arm == "bits" else r"""
use llmlang_native::F16;
// Positive finite half values in units of 2^-24. Extend one step to
// 65536 so that the last midpoint tests the overflow boundary.
fn units(h: u16) -> u64 {
    let e = h >> 10;
    if e == 0 { h.into() } else { u64::from(1024 + (h & 1023)) << (e - 1) }
}
fn main() {
    for sign in [0u16, 0x8000] {
        let s = if sign == 0 { 1.0f64 } else { -1.0f64 };
        for h in 0..0x7c00 {
            let x = F16::from_bits(h | sign);
            let value = s * units(h) as f64 / 16777216.0;
            assert_eq!(observe_to_f64_f16(x).to_bits(), value.to_bits());
            assert_eq!(observe_to_f32_f16(x).to_bits(), (value as f32).to_bits());
            // Every midpoint is exact in both wider formats. Probe its
            // two immediate neighbours independently at each precision.
            let mid = s * (units(h) + units(h+1)) as f64 / 33554432.0;
            let (a, b) = (mid.to_bits(), (mid as f32).to_bits());
            for (d, f, expected) in [(a-1,b-1,h), (a,b,h+(h&1)), (a+1,b+1,h+1)] {
                assert_eq!(observe_from_f64_f16(f64::from_bits(d)).to_bits(), sign | expected);
                assert_eq!(observe_from_f32_f16(f32::from_bits(f)).to_bits(), sign | expected);
            }
        }
        let inf = F16::from_bits(sign | 0x7c00);
        assert_eq!(observe_to_f64_f16(inf), s * f64::INFINITY);
        assert_eq!(observe_to_f32_f16(inf), s as f32 * f32::INFINITY);
        for payload in 1..=1023 {
            let nan = F16::from_bits(sign | 0x7c00 | payload);
            let d = (u64::from(sign) << 48) | 0x7ff8000000000000;
            let f = (u32::from(sign) << 16) | 0x7f800000;
            assert_eq!(observe_to_f64_f16(nan).to_bits(), d);
            assert!(observe_to_f32_f16(nan).is_nan());
            assert_eq!(observe_from_f64_f16(f64::from_bits(d | u64::from(payload))).to_bits(), 0x7e00);
            assert_eq!(observe_from_f32_f16(f32::from_bits(f | u32::from(payload))).to_bits(), 0x7e00);
        }
    }
}
"""
    path = root / "oracle.rs"
    path.write_text("\n".join(imports) + "\n" + source)
    subprocess.run(["rustc", "--edition=2021", "--extern", "llmlang_native=" + build["artifact"],
                    path, "-o", root / "oracle"], check=True, timeout=60)
    subprocess.run([root / "oracle"], check=True, timeout=60)
    print("native passed", arm, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("arm", choices=("catalog", "bits", "half"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    args.root.mkdir(parents=True)
    with session(args.binary.resolve(), args.root.resolve() / "state", args.store) as (c, _):
        if args.arm == "catalog":
            catalog(c)
        else:
            names = (["abs_" + ty for ty in ("f16", "f32", "f64")] +
                     ["copysign_" + ty for ty in ("f16", "f32", "f64")] +
                     ["is_nan_f32", "is_nan_f64", "is_finite_f32", "is_finite_f64"]) if args.arm == "bits" else [
                         "from_f32_f16", "from_f64_f16", "to_f32_f16", "to_f64_f16"]
            built = exercise(c, names)
            (args.root / "build.json").write_text(json.dumps(built))
            native(built, args.root, args.arm)
    if args.arm != "catalog":
        with session(args.binary.resolve(), args.root.resolve() / "state", args.store) as (c, _):
            fresh = c.call("open_workspace", dict(package_name="libm"))
            replay = c.call("verify_workspace", scope(fresh))["report"]
            assert replay["ok"] and replay["report"]["status"] == "VERIFIED"
            if args.arm == "bits":
                controls(c)
            print("reopened", args.arm, flush=True)
