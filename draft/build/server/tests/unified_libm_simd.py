"""Native observations on the selected Linux SIMD exports, independent of ISA approvals."""
import os
import subprocess


def simd_oracle(build, root):
    symbols = [f"use llmlang_native::{symbol} as {name.split('simd_',1)[1]};"
               for name, symbol in build["exports"].items() if name.startswith(("libm.simd_","builtin.simd_"))]
    assert len(symbols) == 21
    source = root / "simd_oracle.rs"
    source.write_text("\n".join(symbols) + r"""
fn main() {
    let mut bytes = [0u8; 16];
    let mut words = [0i16; 8];
    let mut lanes = [0i32; 4];
    for i in 0..=255u8 {
        let a = core::array::from_fn(|j| i.wrapping_add(j as u8));
        let av = load_u8x16(&a);
        let b = splat_u8x16(i);
        store_u8x16(&mut bytes, add_wrap_u8x16(av, b)).unwrap();
        assert_eq!(bytes, a.map(|x| x.wrapping_add(i)));
        store_u8x16(&mut bytes, add_sat_u8x16(av, b)).unwrap();
        assert_eq!(bytes, a.map(|x| x.saturating_add(i)));
        store_u8x16(&mut bytes, pshufb_u8x16(av, b)).unwrap();
        assert_eq!(bytes, [if i >= 128 {0} else {a[(i & 15) as usize]};16]);
        let w = [i16::MAX, i16::MIN, -123, 123, 0, 1, -1, 42];
        let t = i as i8 as i16;
        store_i16x8(&mut words, add_wrap_i16x8(load_i16x8(&w), splat_i16x8(t))).unwrap();
        assert_eq!(words, w.map(|x| x.wrapping_add(t)));
        store_i16x8(&mut words, add_sat_i16x8(load_i16x8(&w), splat_i16x8(t))).unwrap();
        assert_eq!(words, w.map(|x| x.saturating_add(t)));
        let l = [i32::MIN, -1, 37, i32::MAX];
        let r = [13, 17, -5, 7];
        let lv = load_i32x4(&l);
        let rv = load_i32x4(&r);
        store_i32x4(&mut lanes, add_wrap_i32x4(lv, splat_i32x4(t.into()))).unwrap();
        assert_eq!(lanes, l.map(|x| x.wrapping_add(t.into())));
        store_i32x4(&mut lanes, mul_wrap_i32x4(lv, rv)).unwrap();
        assert_eq!(lanes, core::array::from_fn(|j| l[j].wrapping_mul(r[j])));
        store_i32x4(&mut lanes, shuffle_i32x4(lv, i)).unwrap();
        let lane = |j:usize| ((i >> (2*j)) & 3) as usize;
        assert_eq!(lanes, core::array::from_fn(|j| l[lane(j)]));
        store_i32x4(&mut lanes, shufps_bits_i32x4(lv, rv, i)).unwrap();
        assert_eq!(lanes, core::array::from_fn(|j| (if j < 2 {l} else {r})[lane(j)]));
        let x = 0x89abcdef01234567u64;
        for n in 0..=255u8 {
            let start = i & 63;
            let width = match n & 63 {0 => 64, k => k};
            let expected = (x >> start) & (u64::MAX >> (64-width));
            assert_eq!(extrq_u64(x,i,n), expected);
        }
        let data = (i as u32).wrapping_mul(0x01020304);
        let mut crc = !data;
        for byte in data.to_le_bytes() {
            crc ^= byte as u32;
            for _ in 0..8 { crc = (crc>>1) ^ (0u32.wrapping_sub(crc & 1) & 0x82f63b78); }
        }
        assert_eq!(crc32c_u32(!data,data), crc);
    }
    let halves = |x:f64| [x.to_bits() as i32, (x.to_bits()>>32) as i32];
    let pair = |x:f64,y:f64| [halves(x)[0],halves(x)[1],halves(y)[0],halves(y)[1]];
    for (x,y,z) in [(1.25,-2.,-0.75),(-0.,-0.,-0.),(f64::INFINITY,f64::NEG_INFINITY,f64::from_bits(0x7ff8000000000000))] {
        store_i32x4(&mut lanes,haddpd_bits_i32x4(load_i32x4(&pair(x,y)),load_i32x4(&pair(4.,3.)))).unwrap();
        assert_eq!(lanes,pair(z,7.));
    }
}
""")
    runner = root / "simd_oracle"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                    "llmlang_native=" + build["artifact"], "-o", runner, source], check=True)
    subprocess.run([runner], check=True, timeout=30)
    print("Checked 21 SIMD exports including 65,536 EXTRQ control pairs")


def standalone(binary, lanes=False, review=None):
    """Exercise platform binding checks before running the larger floating catalog."""
    from pathlib import Path
    from tempfile import TemporaryDirectory
    from libm_guarded_float_e2e import operations, rows
    from unified_cycle_e2e import publish, scope
    from unified_duplicates_e2e import create, session
    from unified_size_spelling_e2e import apply

    names = {i["interfaceHash"]: i["name"] for i in rows("interfaces")}
    keys = {b["implHash"] for b in rows("bindings") if names[b["interfaceHash"]].startswith("libm.simd_")}
    functions = {"f" + k[:16] for k in keys}
    ops, _, _ = operations(keys)
    from unified_guarded_float_e2e import active_lane_casts
    functions_by_id = {op["id"]: op for op in ops if op["op"] == "put_function"}
    active_lane_casts({key: functions_by_id["f" + key[:16]] for key in keys})
    bindings = {o["interface"]["local"]: o for o in ops if o["op"] == "bind"
                and o["implementation"]["local"] in functions}
    chosen = [o for o in ops if o.get("id") in functions or o.get("id") in bindings or o in bindings.values()]
    contracts = {o["provided_contract"]["local"] for o in chosen if o["op"] == "put_function"}
    plain, = [o for o in ops if o.get("id") in contracts]
    assert not plain["rules"]
    for op in chosen:
        if op["op"] == "put_interface":
            provider = bindings[op["id"]]["implementation"]["local"]
            op["signature"] = next(o["signature"] for o in chosen if o.get("id") == provider)
    contracts = [plain]
    if lanes:
        from unified_libm_lanes import lane_ops, check_lanes
        rules, proven = lane_ops()
        replacements = {op["id"]: op for op in proven if "id" in op}
        chosen = [replacements.get(op.get("id"), op) for op in chosen]
        contracts.extend(rules)
    with TemporaryDirectory() as temp, session(Path(binary).resolve(), Path(temp)) as client:
        for op in chosen:
            if op["op"] == "put_interface":
                op["name"] = op["name"].replace("libm.", "builtin.")
            if op["op"] == "put_function":
                op["canonical_body"] = op["canonical_body"].replace("libm::simd_", "builtin::simd_")
        ws = create(client, "builtin")
        # The provider still exists. A different binding name must fail selection.
        load = next(o for o in chosen if o.get("name") == "builtin.simd_load_i32x4")
        wrong = [{**o, "name": "builtin.other_load"} if o == load else o for o in chosen]
        failure = apply(client, ws, "missing_load", [*contracts, *wrong], succeeds=False)
        assert "simd_load_i32x4" in failure["message"], failure
        if lanes:
            wrong = [{**o,"public_contract":{"local":"store"}} if o == load else o for o in chosen]
            failure = apply(client, ws, "bad_requirement", [*contracts,*wrong], succeeds=False)
            assert "simd_load_i32x4" in failure["message"], failure
        edited = apply(client, ws, "simd", [*contracts, *chosen])
        result = client.call("verify_workspace", scope(edited))["report"]
        report = result["report"]
        if lanes:
            check_lanes(report)
        assert result["ok"] and report["status"] == ("PARTIALLY_VERIFIED" if lanes else "ASSUMPTIONS_RECORDED")
        assert len(report["primitive_boundaries"]) == 15
        assert len(report["no_behavioral_obligations"]) == (0 if lanes else 11)
        version = publish(client, edited)["version_hash"]
        print("Standalone SIMD package", version)
        build = client.call("build_package", {"package_name": "builtin", "target": "linux-x86_64"})
        simd_oracle(build, Path(temp))
        if review is not None:
            tables = client.call("inspect_spg", {"package_name": "builtin", "mode": "raw"})["tables"]
            return review(report, tables, version)


if __name__ == "__main__":
    import sys
    standalone(sys.argv[1], "--lanes" in sys.argv)
