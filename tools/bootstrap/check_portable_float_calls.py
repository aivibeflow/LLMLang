"""Exercise current local libm calls via ordinary MCP, without a full libm reverify."""
import argparse
import json
from pathlib import Path
import re
import subprocess

import current_libm_provider as lib
from unified_cycle_e2e import publish, scope
from unified_size_spelling_e2e import apply, create, public_function
from verification_maintained_cache import session

PINS = json.loads((lib.io.ROOT / "draft/src/library/named_function_text/portable_float_pins.json").read_bytes())


def wrapper(name, signature, rule):
    args = "magnitude, sign" if signature.startswith("(magnitude:") else "value"
    fn, api, bind = public_function("libm", "observe_" + name, signature, f"{{ libm::{name}({args}) }}")
    return [dict(fn, provided_contract=rule), dict(api, public_contract=rule), bind]


def catalog(c, root):
    from inventory_float_selection import inventory

    pub = c.call("import_package", dict(path=str(lib.CORE / "libm")))
    lib.check_publication(pub)
    t = lib.package_tables(c, "libm")
    assert len(t["functions"]) == 121 and len(t["bindings"]) == 143
    roster = inventory(lib.io.ROOT, t, PINS)
    (root / "roster.json").write_text(json.dumps(roster, indent=2, sort_keys=True))
    pins = {}
    layers = []
    for b in t["bindings"].values():
        api = t["interfaces"][b["interfaceHash"]]
        sig = t["function_signatures"][api["functionSignatureHash"]]["functionSignatureContent"]
        name = api["name"].removeprefix("libm.")
        if not re.search("F8E|F16|F32|F64|F80", sig):
            continue
        if "F80" in sig and (name.startswith(("from_i", "from_u", "to_i", "to_u", "try_to_", "trunc", "sqrt"))):
            continue
        assert name not in pins and not b["arch"] and not b["os"]
        pin = b["implHash"]
        pins[name] = [pin, api["publicContractHash"]]
        # Alias calls have the same semantic body. Exercise them independently.
        layer = next((group for group in layers if pin not in group), None)
        if layer is None:
            layer = {}
            layers.append(layer)
        layer[pin] = wrapper(name, sig, t["functions"][pin]["providedContractHash"])
    assert pins == PINS and len(pins) == 104 and len(layers[0]) == 76
    for group in layers:
        ws = c.call("open_workspace", dict(package_name="libm"))
        edited = apply(c, ws, "named", sum(group.values(), []))
        print("admitted", len(group), edited["revision"], flush=True)


def stage(c, names, expected=PINS):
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
        assert current[providers[name]] == expected[name][0]
        f = functions[providers[name]]
        callers.extend(wrapper(name, f["signature"], f["provided_contract"]))
    return ws, callers, current


def exercise(c, names):
    ws, ops, pins = stage(c, names)
    if "round_ties_even_f64" in names or any(n.startswith("sqrt_") for n in names):
        result = c.call("verify_workspace", scope(ws))["report"]
        checks = result["report"]["floating_checks"]
        pending = [(r["kind"], r.get("implementation_hash"), r.get("diagnostic"))
                   for r in checks if r["status"] != "VERIFIED"]
        print("providers", result["report"]["status"], len(checks), len(pending), pending[:1], flush=True)
        assert result["ok"] and not pending
    edited = apply(c, ws, "named", ops)
    print("applied", len(pins), len(names), flush=True)
    result = c.call("verify_workspace", scope(edited))["report"]
    report = result["report"]
    checks = report["floating_checks"]
    pending = [r for r in checks if r["status"] != "VERIFIED"]
    failures = [(r["kind"], r.get("implementation_hash"), r.get("diagnostic")) for r in pending]
    print(report["status"], len(checks), len(pending), failures[:1], flush=True)
    assert result["ok"] and report["status"] == "VERIFIED" and not report["primitive_boundaries"]
    assert not pending
    bodies = {row["implementation_hash"] for row in checks if row["kind"] == "body_conformance"}
    assert bodies == set(pins.values()) | {edited["identities"]["observe_" + n] for n in names}
    pub = publish(c, edited)
    print("published", pub["version_hash"], flush=True)
    t = lib.package_tables(c, "libm")
    for name in names:
        key = edited["identities"]["observe_" + name]
        edge, = (e for e in t["verification_obligations"].values()
                 if e["kind"] == "call_compatibility" and e["callerImplHash"] == key)
        assert [edge["calleeImplHash"], edge["callerRequiredContractHash"]] == PINS[name]
    built = c.call("build_package", dict(package_name="libm", target="linux-x86_64"))
    assert built["verification_status"] == "unchecked"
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
    imports = [f"use llmlang_native::{symbol} as {name.split('.')[1]};"
               for name, symbol in build["exports"].items() if name.startswith("libm.observe_")]
    if arm == "bits":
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
"""
    elif arm == "half":
        source = r"""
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
    elif arm == "words":
        source = r"""
use llmlang_native::F16;
fn main() {
    for h in 0..=u16::MAX {
        assert_eq!(observe_to_bits_f16(F16::from_bits(h)), h);
        assert_eq!(observe_from_bits_f16(h).to_bits(), h);
        for low in [0, 1, 65535] {
            let a = (u32::from(h) << 16) | low;
            let b = (u64::from(h) << 48) | u64::from(low);
            assert_eq!(observe_to_bits_f32(f32::from_bits(a)), a);
            assert_eq!(observe_from_bits_f32(a).to_bits(), a);
            assert_eq!(observe_to_bits_f64(f64::from_bits(b)), b);
            assert_eq!(observe_from_bits_f64(b).to_bits(), b);
        }
    }
}
"""
    elif arm.startswith("round"):
        source = r"""
// Rounding oracle over the encoded sign, exponent and significand.
// Zero and nonfinite values pass through, including NaN payloads.
fn expected(raw: u64, width: u32, frac: u32, bias: u64) -> [u64; 4] {
    let sign = raw & (1 << (width-1));
    let abs = raw ^ sign;
    let exp = abs >> frac;
    let one = bias << frac;
    if abs == 0 || exp >= bias + u64::from(frac) { return [raw; 4]; }
    let (down,up,nearest) = if exp < bias {
        (0, one, if abs > ((bias-1) << frac) { one } else { 0 })
    } else {
        let step = 1u64 << (bias + u64::from(frac) - exp);
        let rest = abs & (step-1);
        let lo = abs - rest;
        let hi = if rest == 0 { lo } else { lo+step };
        let odd = (lo | (1<<frac)) & step != 0;
        let tie_up = rest*2 == step && odd;
        (lo, hi, if rest*2 > step || tie_up { hi } else { lo })
    };
    [sign|down, sign|if sign == 0 { down } else { up },
     sign|if sign == 0 { up } else { down }, sign|nearest]
}
fn check(raw: u64) {
    let v = TYPE::from_bits(raw as WORD);
    let want = expected(raw, WIDTH, FRAC, BIAS);
    ROUND_CHECKS
}
fn main() {
    for high in 0..=65535u64 {
        let top = high << (WIDTH-16);
        let mask = (1u64 << (WIDTH-16))-1;
        for low in [0, 1, mask, mask/2] {
            check(top|(low&mask));
        }
    }
}
"""
    elif arm.startswith("sqrt"):
        source = r"""
fn check(raw: u64) {
    let sign = 1u64 << (WIDTH-1);
    let abs = raw & (sign-1);
    let inf = (2*BIAS+1) << FRAC;
    let got = observe_sqrt_fWIDTH(TYPE::from_bits(raw as WORD)).to_bits() as u64;
    if abs == 0 || raw == inf {
        assert_eq!(got, raw);
    } else if raw & sign != 0 || abs > inf {
        if WIDTH == 16 { assert_eq!(got, 0x7e00); }
        else { assert!(got & (sign-1) > inf); }
    } else {
        // Integer square root in units of one output ulp. The midpoint
        // squared lies strictly between consecutive integers.
        let mut e = (abs >> FRAC) as i32 - BIAS;
        let mut m = abs & ((1u64 << FRAC)-1);
        if abs >> FRAC == 0 {
            e += 1;
            while m < (1u64 << FRAC) { m <<= 1; e -= 1; }
        } else {
            m |= 1u64 << FRAC;
        }
        let n = u128::from(m) << (FRAC + (e & 1));
        let r = n.isqrt();
        let rounded = r + u128::from(n-r*r > r);
        let expected = (((e.div_euclid(2)+BIAS-1) as u64) << FRAC) + rounded as u64;
        assert_eq!(got, expected, "{raw:x}");
    }
}
fn main() {
    for high in 0..=65535u64 {
        let top = high << (WIDTH-16);
        let mask = (1u64 << (WIDTH-16))-1;
        for low in [0, 1, mask, mask/2] { check(top|(low&mask)); }
    }
}
"""
    if arm.startswith(("round", "sqrt")):
        width = int(arm[-2:])
        fraction, bias = {16: (10, 15), 32: (23, 127), 64: (52, 1023)}[width]
        ty = "F16" if width == 16 else f"f{width}"
        source = source.replace("TYPE", ty).replace("WORD", f"u{width}").replace("WIDTH", str(width))
        source = source.replace("FRAC", str(fraction)).replace("BIAS", str(bias))
        if width == 16:
            source = "use llmlang_native::F16;\n" + source
    if arm.startswith("round"):
        index = {"trunc": 0, "floor": 1, "ceil": 2, "round_ties_even": 3}
        checks = []
        for name in GROUPS[arm]:
            op = name.rsplit("_", 1)[0]
            checks.append(f'assert_eq!(observe_{name}(v).to_bits() as u64, want[{index[op]}], "{{raw:x}}");')
        source = source.replace("ROUND_CHECKS", "\n    ".join(checks))
    path = root / "oracle.rs"
    path.write_text("\n".join(imports) + "\n" + source)
    subprocess.run(["rustc", "--edition=2021", "--extern", "llmlang_native=" + build["artifact"],
                    path, "-o", root / "oracle"], check=True, timeout=60)
    subprocess.run([root / "oracle"], check=True, timeout=60)
    print("native passed", arm, flush=True)


WIDTHS = ("16", "32", "64")
GROUPS = {
    "bits": [op + "_f" + w for op in ("abs", "copysign") for w in WIDTHS] +
            ["is_nan_f32", "is_nan_f64", "is_finite_f32", "is_finite_f64"],
    "half": ["from_f32_f16", "from_f64_f16", "to_f32_f16", "to_f64_f16"],
    "words": [op + "_bits_f" + w for w in WIDTHS for op in ("to", "from")],
    "round_ties64": ["round_ties_even_f64"],
    "round_basic64": ["trunc_f64", "floor_f64", "ceil_f64"],
    **{"round" + w: [op + "_f" + w for op in ("trunc", "floor", "ceil", "round_ties_even")] for w in WIDTHS},
    **{"sqrt" + w: ["sqrt_f" + w] for w in WIDTHS},
}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("arm", choices=("catalog", "historical", *GROUPS))
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    args.root.mkdir(parents=True)
    with session(args.binary.resolve(), args.root.resolve() / "state", args.store) as (c, _):
        if args.arm == "historical":
            lib.active.families.refusals(c)
        elif args.arm == "catalog":
            catalog(c, args.root)
        else:
            built = exercise(c, GROUPS[args.arm])
            (args.root / "build.json").write_text(json.dumps(built))
            native(built, args.root, args.arm)
    if args.arm in GROUPS:
        with session(args.binary.resolve(), args.root.resolve() / "state", args.store) as (c, _):
            fresh = c.call("open_workspace", dict(package_name="libm"))
            replay = c.call("verify_workspace", scope(fresh))["report"]
            assert replay["ok"] and replay["report"]["status"] == "VERIFIED"
            if args.arm == "bits":
                controls(c)
            print("reopened", args.arm, flush=True)
