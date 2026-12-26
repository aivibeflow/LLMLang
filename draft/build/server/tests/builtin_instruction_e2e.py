"""Publish the instruction providers under builtin and verify exact dependencies."""
import json
from pathlib import Path
import re
import argparse
import subprocess
import shutil
import os
from tempfile import TemporaryDirectory
from unified_guarded_float_e2e import author, rows, session, native
from unified_libm_simd import simd_oracle
from unified_libm_lanes import check_lanes, lane_ops
from builtin_instruction_registry import proposals, REGISTRY, sha
from libm_instruction_review import boundaries, context


def route_providers(ops):
    for op in ops:
        if op["op"] == "bind":
            fn = next(o for o in ops if o.get("id") == op["implementation"]["local"])
            if "asm_xmm_f16c" in fn["canonical_body"]:
                it = next(o for o in ops if o.get("id") == op["interface"]["local"])
                it["public_contract"] = fn["provided_contract"]
    for op in ops:
        if op["op"] == "put_interface":
            op["name"] = op["name"].replace("libm.", "builtin.")
        body = op.get("canonical_body", "")
        if "asm_" not in body:
            continue
        if "asm_xmm_f16c" in body:
            body = body.replace('if cpu_supports("f16c")', 'let available = cpu_supports("f16c");\n    if available')
        else:
            operand = op["signature"][1:].split(":")[0]
            op["signature"] = op["signature"].replace("(" + operand + ":", "(operand:")
            body = re.sub(r"\b" + operand + r"\b", "operand", body)
            body = body.replace("libm::simd_", "builtin::simd_")
        op["canonical_body"] = body


def review(client, version, report, ops, current):
    check_lanes(report)
    tables = client.call("inspect_spg", {"package_name": "builtin", "mode": "raw"})["tables"]
    assert len(report["floating_checks"]) == 69
    records = proposals(tables)
    assert json.loads(json.dumps(records)) == json.loads(REGISTRY.read_text())
    assert all(row["status"] == "ASSUMED" for row in report["primitive_boundaries"])
    build = client.call("build_package", {"package_name": "builtin", "target": "linux-x86_64"})
    with TemporaryDirectory() as temp:
        simd_oracle(build, Path(temp))
        native(build, Path(temp))
    return consumer(client, version, report, tables, ops, current)


def consumer(client, version, report, tables, ops, current):
    from unified_guarded_float_e2e import apply, create, scope, publish
    from unified_size_spelling_e2e import public_function
    target = dict(arch="x86_64", os="linux")
    bindings = {b["implHash"]: b for b in tables["bindings"].values()
                if tables["interfaces"][b["interfaceHash"]]["name"] != "builtin.sqrtf16"}
    pins = {r["implementation_hash"] for r in report["primitive_boundaries"]}
    assert len(pins) == 13
    contracts = [o for o in ops if o["op"] == "put_contract"]
    by_name = {o["name"]: o for o in ops if o["op"] == "put_interface"}
    draft = create(client, "libm")
    required = [{"op":"put_import","library":"builtin","type":"native_package","version":version}]
    _, exports = lane_ops()
    for pin in sorted(pins):
        b = bindings[pin]
        i = tables["interfaces"][b["interfaceHash"]]
        provider = i["name"]
        name = provider.split(".")[1]
        contract = by_name[provider]["public_contract"]
        signature = tables["function_signatures"][i["functionSignatureHash"]]["functionSignatureContent"]
        required.append({**by_name[provider], "signature":signature})
        first = {"simd_pshufb_u8x16":"value", "simd_crc32c_u32":"accumulator", "simd_extrq_u64":"word"}.get(name,"a")
        public = signature.replace("(operand:", "(" + first + ":")
        args = ", ".join(s.split(":")[0] for s in public[1:].split(")")[0].split(", "))
        f, api, bind = public_function("libm",name,public,"{ builtin::"+name+"("+args+") }")
        exports.extend([{**f, "provided_contract":contract, **target},
                        {**api, "public_contract":contract}, {**bind, **target}])
    draft = apply(client,draft,"requires",contracts + required)
    for op in exports:
        for key in ("provided_contract","public_contract"):
            if key in op:
                op[key] = draft["identities"][op[key]["local"]]
    sample = next(o for o in exports if o.get("id") == "simd_add_wrap_i32x4")
    for key, body in [
        ("wrongoperand", "{ builtin::simd_add_wrap_i32x4(b, a) }"),
        ("raw", '{ asm_xmm_v128("paddd {dst}, {src}", a, b) }'),
    ]:
        failure = apply(client, draft, key, [{**sample, "canonical_body":body}], succeeds=False)
        assert ("positional" if key == "wrongoperand" else "require package builtin") in failure["message"], failure
    for key, edit in [("wrongtarget", {"arch":"aarch64"}),
                      ("wrongcontract", {"provided_contract":draft["identities"]["load"]})]:
        failure = apply(client, draft, key, [{**sample, **edit}], succeeds=False)
        assert ("SIMD requires" if key=="wrongtarget" else "mismatched contract") in failure["message"],failure
    edited = apply(client,draft,"routes",exports)
    print("Forwarders staged")
    preview = client.call("verify_workspace",scope(edited))["report"]
    result = preview["report"]
    assert preview["ok"] and result["status"]=="PARTIALLY_VERIFIED", str(preview)[:550]
    checks = result["floating_checks"] + result["sequence_checks"]
    assert all(c["status"]=="VERIFIED" for c in checks)
    assert (len(result["floating_checks"]),len(result["sequence_checks"])) == (28,26)
    assert not result["no_behavioral_obligations"]
    print("Consumer",result["status"],len(result["primitive_boundaries"]),len(result["floating_checks"]),len(result["sequence_checks"]))
    registered = json.loads(REGISTRY.read_text())["providers"]
    observed = {}
    boundaries(result["primitive_boundaries"], context())
    for row in result["primitive_boundaries"]:
        pin = row["implementation_hash"]
        review = row["primitive_contract"]["instruction_review"]
        assert row["status"] == "ASSUMED" and review["approval"] == "PENDING"
        assert review["outcome_selected"] is False and review["linked_receipt"] is None
        assert review["proposal"]["entry"] == registered[pin]
        assert sha(json.dumps(review["proposal"],sort_keys=True,separators=(",",":")).encode()) == review["proposal_sha256"]
        observed.setdefault(pin, {})[row["primitive"]] = row["primitive_contract_hash"]
    assert set(observed)==pins and sum(map(len, observed.values()))==21
    commit = publish(client,edited)
    print("Published consumer",commit["version_hash"])
    stored = client.call("inspect_spg", {"package_name":"libm","mode":"raw"})["tables"]
    routes = {}
    for c in stored["verification_obligations"].values():
        if c["kind"] != "call_compatibility":
            continue
        caller, callee = c["callerImplHash"], c["calleeImplHash"]
        fn = stored["functions"][caller]
        assert callee in pins and c["callerRequiredContractHash"] == registered[callee]["contract"]
        assert fn["canonicalBody"].startswith("{ builtin::")
        if registered[callee]["feature"] == "f16c":
            proof, = [r for r in checks if r["implementation_hash"]==caller and r["kind"]=="body_conformance"]
            assert set(proof["primitive_assumptions"]) == set(observed[callee].values())
        routes[callee] = caller
    assert set(routes) == pins
    return dict(builtin=version,libm=commit["version_hash"],approval="PENDING",status=result["status"],
                routes=routes,boundaries=observed,registry_sha256=sha(REGISTRY.read_bytes()),
                floating=len(result["floating_checks"]),lanes=len(result["sequence_checks"]))


def check_library(build, pins):
    review = build["instruction_review"]
    assert set(review["providers"]) == set(pins)
    assert all(p["outcome_selected"] is False and p["status"] == "NOT_FINAL_EXECUTABLE"
               for p in review["providers"].values())
    assert review["build_inputs_sha256"] == sha(json.dumps(
        build["build_inputs"], sort_keys=True, ensure_ascii=False, separators=(",",":")).encode())


def linked(build, root, emulator):
    assert build["verification_status"] == "unchecked"
    assert len(build["exports"]) == 24
    simd_oracle(build,root)
    exports = build["exports"]
    source = root / "half_oracle.rs"
    imports = [f"use llmlang_native::{exports['libm.'+name]} as {name};"
               for name in ("sqrt_f16","from_f32_f16","to_f32_f16")]
    source.write_text("\n".join(imports) + r"""
use llmlang_native::F16;
fn main(){
    let features = [std::is_x86_feature_detected!("sse3"), std::is_x86_feature_detected!("ssse3"),
        std::is_x86_feature_detected!("sse4.1"), std::is_x86_feature_detected!("sse4.2"),
        std::is_x86_feature_detected!("sse4a"), std::is_x86_feature_detected!("f16c")];
    println!("{features:?}");
    if std::env::args().any(|arg|arg=="baseline") { assert_eq!(features,[false;6]); }
    for raw in 0..=u16::MAX {
        let h=F16::from_bits(raw);
        let x=h.to_f64();
        assert_eq!(sqrt_f16(h).to_bits(),h.sqrt().to_bits());
        if x.is_nan(){assert!(to_f32_f16(h).is_nan());}
        else {assert_eq!(to_f32_f16(h).to_bits(),(x as f32).to_bits());}
        for v in [x as f32, f32::from_bits((raw as u32)<<16)] {
            assert_eq!(from_f32_f16(v).to_bits(), F16::from_f64(v as f64).to_bits());
        }
    }
}
""")
    runner = root / "half_oracle"
    subprocess.run([os.environ.get("RUSTC","rustc"),"--edition=2021","--extern",
                    "llmlang_native="+build["artifact"],"-o",runner,source],check=True)
    images = [runner,root/"simd_oracle"]
    listing = "\n".join(subprocess.check_output(["objdump","-d","-M","intel",image],text=True)
                        for image in images)
    ops = "paddb paddw paddd paddusb paddsw pmulld pshufb crc32 extrq haddpd unpcklpd unpckhpd addpd vcvtph2ps vcvtps2ph sqrtss".split()
    counts = {op:len(re.findall(r"\b"+op+r"\s",listing)) for op in ops}
    assert all(counts.values()),counts
    print("Decoded mnemonic observations",counts)
    observed = {"host":json.loads(subprocess.check_output([runner],timeout=60))}
    if emulator:
        baseline = "qemu64,-sse3,-ssse3,-sse4.1,-sse4.2,-sse4a,-f16c"
        for profile,cpu in [("baseline",baseline),("optional","max")]:
            command = [emulator,"-cpu",cpu]
            observed[profile] = json.loads(subprocess.check_output([*command,runner,profile],timeout=120))
            subprocess.run([*command,images[1]],check=True,timeout=120)
    print("Observed features",observed)
    return dict(observations=observed, mnemonics=counts, linked_receipt=None,
                linked_samples={image.name:sha(image.read_bytes()) for image in images})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary",type=Path)
    parser.add_argument("packet",type=Path)
    parser.add_argument("--qemu",default=shutil.which("qemu-x86_64"))
    args = parser.parse_args()
    names = {i["interfaceHash"]: i["name"] for i in rows("interfaces")}
    simd = {b["implHash"] for b in rows("bindings") if names[b["interfaceHash"]].startswith("libm.simd_")}
    with TemporaryDirectory() as temp:
        root = Path(temp)
        state = root / "author"
        state.mkdir()
        with session(args.binary.resolve(),state) as client:
            packet = author(client,additional=simd,lanes=True,builtin_review=review)
        cold = root / "cold"
        shutil.copytree(state/"packages",cold/"packages")
        shutil.copyfile(state/"state.pb",cold/"state.pb")
        with session(args.binary.resolve(),cold) as client:
            for owner,pins in [("builtin",packet["routes"]),("libm",packet["routes"].values())]:
                stored = client.call("inspect_spg", {"package_name":owner,"mode":"raw"})["tables"]
                assert set(pins) <= stored["functions"].keys()
            build = client.call("build_package", {"package_name":"libm","target":"linux-x86_64"})
            check_library(build,packet["routes"])
            packet.update(linked(build,root,args.qemu))
            packet["build_review"] = build["instruction_review"]
            packet["rustc"] = build["build_inputs"]["rustc"]
            if args.qemu:
                packet["emulator"] = subprocess.check_output([args.qemu,"--version"],text=True).splitlines()[0]
            bad = dict(build["build_inputs"], generated_source_sha256="0"*64)
            failure = client.call("build_package", {"package_name":"libm","target":"linux-x86_64",
                                                   "expected_build_inputs":bad}, succeeds=False)
            assert failure["code"] == "MissingDependency",failure
            args.packet.write_text(json.dumps(packet,sort_keys=True,indent=2)+"\n")
