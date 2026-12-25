"""Reproduce conditional ADR-051 evidence without adding a trust entry."""
from pathlib import Path
from copy import deepcopy
import argparse
import hashlib
import json
import re

import z3 as z
from libm_instruction_model import (Execution, FEATURE, SMT_OUTPUT, expected, packed, query,
                                    ieee_bridge, product_bound, crc_induction)
from unified_libm_simd import standalone
from unified_size_spelling_e2e import digest

DRAFT = Path(__file__).resolve().parents[3]
BASE = DRAFT / "reports/implementation-073-075-libm-lane-evidence.json"
TARGET = {"arch": "x86_64", "os": "linux"}
FORMS = {
    "add_wrap_u8x16": ("paddb", "16 sums modulo 256"),
    "add_wrap_i16x8": ("paddw", "8 sums modulo 65536"),
    "add_wrap_i32x4": ("paddd", "4 sums modulo 2^32"),
    "add_sat_u8x16": ("paddusb", "16 unsigned sums clamped to [0,255]"),
    "add_sat_i16x8": ("paddsw", "8 signed sums clamped to [-32768,32767]"),
    "mul_wrap_i32x4": ("pmulld", "4 products modulo 2^32"),
    "pshufb_u8x16": ("pshufb", "16 bytes, zero on selector bit 7, otherwise select by low nibble"),
    "haddpd_bits_i32x4": ("haddpd", "adjacent binary64 sums within a then b, RNE, NaN 0x7ff8000000000000"),
    "extrq_u64": ("extrq", "zero-extended field at index mod 64, length mod 64 (0 means 64), clipped at end"),
    "crc32c_u32": ("crc32", "32 reflected steps LSB first, polynomial 0x82f63b78, no complements"),
}
CAPS = {
    "sse2": "Linux x86-64 baseline, enabled and preserved XMM state",
    "sse3": "CPUID.1:ECX[0]", "ssse3": "CPUID.1:ECX[9]",
    "sse4.1": "CPUID.1:ECX[19]", "sse4.2": "CPUID.1:ECX[20]",
    "sse4a": "CPUID.80000001H:ECX[6]",
    "f16c": "CPUID.1:ECX[26..29] all set and (XGETBV(0) & 6) == 6",
}
HALF = {
    "vcvtps2ph": "non-NaN binary32 to low binary16, immediate 0 RNE",
    "vcvtph2ps": "non-NaN, non-subnormal binary16 to exact binary32, zero upper inputs",
    "vcvtph2ps; sqrtss; vcvtps2ph": "ordered nonnegative binary16 including -0, widen exactly, binary32 RNE sqrt, binary16 RNE",
}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def identity(items):
    return "sha256:" + sha(json.dumps(items, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode())


def context():
    src = DRAFT / "src"
    registry = (src / "library/language_version.rs").read_text().split("const COMPONENTS:")[1].split("];")[0]
    components = [c.encode() for c in re.findall('"([a-z_]+)"', registry)]
    digest_ = sha(b"LLMLANG\0language-component-registry\0" +
                  b"".join(len(c).to_bytes(4, "big")+c for c in components))
    server = src / "server"
    runtime = (server / "primitive_contracts.rs").read_text().split('let runtime = hash(&[')[1].split('])?')[0]
    names = re.findall(r'include_str!\("([^"]+)"\)', runtime)
    require('"llmlang-primitive-runtime/v3"' in runtime and names, "runtime layout")
    files = {name: (server/name).read_bytes() for name in names}
    return {"runtime": identity(["llmlang-primitive-runtime/v3", *(v.decode() for v in files.values())]),
            "runtime_inputs": {name: sha(v) for name, v in files.items()},
            "language": "2.5.8.1.1", "component_registry": digest_, "target": TARGET}


def boundaries(entries, ctx):
    result = {}
    for row in entries:
        name = row["primitive"]
        key = row["implementation_hash"]
        require(row["target"] == TARGET and row["status"] == "ASSUMED", "scope or status drift")
        require(row["primitive_runtime_digest"] == ctx["runtime"], "runtime drift")
        schema = {"cpu_supports": "llmlang-cpu-supports-boundary/v1",
                  "register_asm": "llmlang-register-asm-boundary/v1"}[name]
        require(row["primitive_contract_hash"] == identity([schema, TARGET, key, ctx["runtime"],
                ctx["language"], ctx["component_registry"], row["primitive_contract"]]), "premise drift")
        group = result.setdefault(key, {})
        require(name not in group, "duplicate premise")
        group[name] = row
    require(len(entries) == 21 and len(result) == 13, "incomplete review")
    return result


def validate_row(row, pin, group):
    require(row["arch"] == TARGET["arch"] and row["os"] == TARGET["os"], "wrong implementation scope")
    require(row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"]), "changed body")
    data = {"function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"], **TARGET}
    require(pin == row["implHash"] == digest("llmlang-implementation/v2", data), "wrong implementation")
    require(all(r["contract_hash"] == row["providedContractHash"] for r in group.values()), "wrong contract")


def check_edges(tables, checks, pin, name):
    edges = [e for e in tables["verification_obligations"].values()
             if e["kind"] == "call_compatibility" and e["callerImplHash"] == pin]
    shape = {"mul_wrap_i32x4": "i32x4", "pshufb_u8x16": "u8x16"}.get(name)
    require(len(edges) == (2 if shape else 0), "block edge count")
    refs = {}
    for op in ("store", "load") if shape else ():
        interface, = [i for i in tables["interfaces"].values() if i["name"] == f"builtin.simd_{op}_{shape}"]
        binding, = [b for b in tables["bindings"].values() if b["interfaceHash"] == interface["interfaceHash"]]
        require(all(binding[k] == v for k, v in TARGET.items()), "block binding scope")
        helper, required = binding["implHash"], interface["publicContractHash"]
        require(any(e["calleeImplHash"] == helper and e["callerRequiredContractHash"] == required
                    for e in edges), "wrong block call")
        require(tables["functions"][helper]["providedContractHash"] == required, "block contract")
        for kind in ("call_refinement", "body_conformance"):
            check, = [c for c in checks if c["implementation_hash"] == helper and c["kind"] == kind
                      and (kind != "call_refinement" or c["caller_impl_hash"] == pin)]
            require(check["status"] == "VERIFIED" and check["contract_hash"] == required
                    and check["predicate"].startswith("simd_"+op+"_lanes("), "missing lane proof")
        refs[op] = {"implementation": helper, "contract": required, "rule": check["rule_hash"]}
    return refs


def check_path(body, name, enabled):
    opcode, _ = FORMS[name]
    feature = FEATURE.get(opcode)
    run = Execution(body, feature, enabled)
    require(run.guards == ([feature] if feature else []), "dispatch coverage")
    wanted = [opcode] if enabled else (["unpcklpd", "unpckhpd", "addpd"] if opcode == "haddpd" else [])
    expected_forms = []
    for op in wanted:
        kind = {"crc32": "asm_reg_u32", "extrq": "asm_xmm_u64"}.get(op, "asm_xmm_v128")
        suffix = " {dst:e}, {src:e}" if op == "crc32" else " {dst}, {src}"
        expected_forms.append((kind, op+suffix, FEATURE.get(op, "sse2")))
    require(run.forms == expected_forms, "wrong template or guard")
    expected_effects = []
    if not enabled and opcode in ("pmulld", "pshufb"):
        shape = body["result"]
        expected_effects = [("store", shape, 2), ("store", shape, 3),
                            ("load", shape, 4 if opcode == "pmulld" else 3)]
    require(run.effects == expected_effects, "wrong block frame")
    require(all(slot >= len(run.args) for _, _, slot in run.effects), "nonlocal block")
    out, spec = run.output, expected(name, run.args)
    goal = packed(out) == packed(spec) if isinstance(out, list) else out == spec
    tests = []
    if run.safe:
        tests.append(query("domain, indices, loop measures and checked operations", [], z.And(*run.safe)))
    if run.isa:
        tests.append(query("premises have a model", run.isa, z.BoolVal(False), z.sat))
        tests.append(query("without ISA relation counterexample exists", [], goal, z.sat))
    tests.append(query("observed result", run.isa, goal))
    return {"required_report": enabled if feature else None, "register_forms": run.forms,
            "block_effects": run.effects, "proofs": tests,
            "frame": "ordinary value inputs only, writes restricted to private locals",
            "mxcsr": "save, 0x1f80, restore" if opcode == "haddpd" else "unchanged",
            "result_scope": "conditional on proposed ISA" if run.isa else "software given branch selection"}


def guard_checks(feature):
    # Model detect() returning a ready cache byte with symbolic CPUID
    # leaves and XCR0. The exact source bytes are part of the runtime pin.
    basic, ext, ecx, ext_ecx, xcr0 = z.BitVecs("basic ext ecx ext_ecx xcr0", 32)
    ready = z.BitVecVal(128, 8)
    cache = ready
    for slot, bit in enumerate((0, 9, 19, 20), 1):
        cache |= z.If(z.And(z.UGE(basic, 1), ecx & (1 << bit) != 0),
                      z.BitVecVal(1 << slot, 8), z.BitVecVal(0, 8))
    cache |= z.If(z.And(z.UGE(ext, 0x80000001), ext_ecx & 64 != 0),
                  z.BitVecVal(32, 8), z.BitVecVal(0, 8))
    cache |= z.If(z.And(z.UGE(basic, 1), ecx & 0x3c000000 == 0x3c000000, xcr0 & 6 == 6),
                  z.BitVecVal(64, 8), z.BitVecVal(0, 8))
    flag = {"sse3": 2, "ssse3": 4, "sse4.1": 8, "sse4.2": 16, "sse4a": 32, "f16c": 64}[feature]
    detected = cache & flag != 0
    if feature == "sse4a":
        usable = z.And(z.UGT(ext, 0x80000000), z.Extract(6, 6, ext_ecx) == 1)
    else:
        cpu = {"sse3": [0], "ssse3": [9], "sse4.1": [19], "sse4.2": [20],
               "f16c": [26, 27, 28, 29]}[feature]
        required = [z.Extract(bit, bit, ecx) == 1 for bit in cpu]
        if feature == "f16c":
            required += [z.Extract(bit, bit, xcr0) == 1 for bit in (1, 2)]
        usable = z.And(basic != 0, *required)
    wrong = cache & (4 if flag == 2 else 2) != 0
    return [query("ready byte selects exactly the required CPU and state bits", [], detected == usable),
            query("feature arm reachable", [detected], z.BoolVal(False), z.sat),
            query("fallback reachable", [z.Not(detected)], z.BoolVal(False), z.sat),
            query("wrong feature permits unsafe entry", [], z.Implies(wrong, usable), z.sat)]


def audit(report, tables, version, fresh):
    base = json.loads(BASE.read_text())
    ctx = context()
    inventory = boundaries(base["boundaries"], ctx)
    entries = report["primitive_boundaries"] + fresh["boundaries"]
    require(sorted(entries, key=str_key) == sorted(base["boundaries"], key=str_key), "different MCP premises")
    require(report["status"] == fresh["status"] == "PARTIALLY_VERIFIED", "wrong MCP verdict")
    require(fresh["floating_checks"] == 69 and len(report["sequence_checks"]) == 26, "incomplete replay")
    require(set(tables["functions"]) <= set(base["implementations"].values()), "different provider set")
    records = {}
    for b in tables["bindings"].values():
        pin = b["implHash"]
        if pin not in inventory:
            continue
        row = tables["functions"][pin]
        group = inventory[pin]
        interface = tables["interfaces"][b["interfaceHash"]]
        name = interface["name"].removeprefix("builtin.simd_")
        require(all(b[k] == v for k, v in TARGET.items()) and b["versionHash"] == version, "binding")
        require(interface["functionSignatureHash"] == row["functionSignatureHash"]
                and interface["publicContractHash"] == row["providedContractHash"], "interface")
        validate_row(row, pin, group)
        refs = check_edges(tables, report["sequence_checks"], pin, name)
        op, result = FORMS[name]
        feature = FEATURE.get(op)
        require(set(group) == ({"register_asm", "cpu_supports"} if feature else {"register_asm"}), "feature")
        paths = [check_path(row["semanticBody"]["body"], name, True)]
        if feature:
            paths.append(check_path(row["semanticBody"]["body"], name, False))
        records[pin] = {"interface": interface, "body": row["bodyHash"], "named_source": row["canonicalBody"],
                        "result": result, "paths": paths, "feature": feature or "sse2",
                        "premises": group, "block_proofs": refs}
    require(len(records) == len(FORMS), "missing SIMD provider")
    for pin, row in fresh["guarded"].items():
        if pin not in inventory:
            continue
        group = inventory[pin]
        require(row == base["guarded"][pin] and set(row["assumptions"]) ==
                {x["primitive_contract_hash"] for x in group.values()}, "wrong F16C binding")
        require(all(row["contract"] == x["contract_hash"] for x in group.values()), "F16C contract")
        form, = re.findall(r'asm_xmm_f16c\("([^"]+)"', row["source"])
        records[pin] = {"body": row["body"], "named_source": row["source"], "feature": "f16c",
                        "form": form, "result": HALF[form], "premises": group,
                        "result_scope": "existing guarded floating proof with exact listed premises"}
    require(records.keys() == inventory.keys(), "missing boundary")
    return {"schema": "libm-conditional-review/v1", "approval": "PENDING", "context": ctx,
            "evidence": {"family_version": base["version"], "family_packet_sha256": sha(BASE.read_bytes()),
                         "simd_version": version, "guarded_version": fresh["version"],
                         "mcp_status": report["status"], "z3": z.get_version_string(),
                         "model_sha256": sha(Path(__file__).with_name("libm_instruction_model.py").read_bytes()),
                         "driver_sha256": sha(Path(__file__).read_bytes())},
            "scope": {
                "baseline": "Linux x86-64, SSE2 and OS-preserved XMM, independent optional features",
                "frame": "no caller memory writes, register output only, EFLAGS preserved. Private scratch, feature cache and MXCSR effects as documented",
                "environment": "CPUID leaves accessible, stable process capabilities, valid XGETBV(0), correct cache publication and progress",
                "excluded": ["hardware approval", "linked-code domination", "compiler equivalence",
                             "timing", "asynchronous observation", "unobserved upper lanes", "computed NaN payloads"],
                "reference": "implementation-073-075-libm-instruction-review.md",
            },
            "capabilities": CAPS, "capability_checks": {f: guard_checks(f) for f in sorted(CAPS) if f != "sse2"},
            "lemmas": [product_bound(), crc_induction(), ieee_bridge()], "providers": records}


def str_key(row):
    return row["primitive_contract_hash"]


def controls(report, tables, ctx):
    tests = []

    def refuse(label, action, expected):
        try:
            action()
        except ValueError as error:
            require(str(error) == expected, (label, error))
            tests.append({"edit": label, "refused": expected})
        else:
            raise ValueError("accepted " + label)

    original = json.loads(BASE.read_text())["boundaries"]
    for field, value, reason in (("primitive_runtime_digest", "sha256:"+"0"*64, "runtime drift"),
                                 ("target", {"arch": "aarch64", "os": "linux"}, "scope or status drift"),
                                 ("status", "VERIFIED", "scope or status drift"),
                                 ("implementation_hash", "0"*64, "premise drift"),
                                 ("primitive_contract_hash", "sha256:"+"0"*64, "premise drift")):
        changed = deepcopy(original)
        changed[0][field] = value
        refuse(field, lambda: boundaries(changed, ctx), reason)
    reserve = boundaries(original, ctx)
    by_name = {tables["interfaces"][b["interfaceHash"]]["name"].removeprefix("builtin.simd_"): b["implHash"]
               for b in tables["bindings"].values()}
    pin = by_name["mul_wrap_i32x4"]
    row = deepcopy(tables["functions"][pin])
    guard = row["semanticBody"]["body"]["statements"][0]["condition"]
    guard["feature"] = "sse4a"
    refuse("changed guard, old body hash", lambda: validate_row(row, pin, reserve[pin]), "changed body")
    refuse("feature substitution", lambda: check_path(row["semanticBody"]["body"], "mul_wrap_i32x4", True),
           "wrong feature")
    stripped = deepcopy(report["sequence_checks"])
    for check in stripped:
        if check["implementation_hash"] == by_name["load_i32x4"]:
            check["status"] = "UNKNOWN"
    refuse("unknown load proof", lambda: check_edges(tables, stripped, pin, "mul_wrap_i32x4"),
           "missing lane proof")
    altered = deepcopy(tables)
    for binding in altered["bindings"].values():
        if binding["implHash"] == by_name["load_i32x4"]:
            binding["implHash"] = by_name["load_u8x16"]
    refuse("wrong block provider", lambda: check_edges(altered, report["sequence_checks"], pin, "mul_wrap_i32x4"),
           "wrong block call")

    # Bypass the body hash ONLY inside these isolated negative tests to
    # check the relation itself catches changed operands and frame effects.
    for name, old, new, enabled in [
        ("crc32c_u32", '"2197175160"', '"2197175161"', False),
        ("pshufb_u8x16", '"128"', '"64"', False),
        ("extrq_u64", '"count": 8', '"count": 7', True),
        ("haddpd_bits_i32x4", '"2146959360"', '"2146959361"', False),
        ("add_sat_u8x16", '"src": {"id": 1', '"src": {"id": 0', True),
    ]:
        body = tables["functions"][by_name[name]]["semanticBody"]["body"]
        text = json.dumps(body, sort_keys=True)
        require(old in text, name)
        broken = json.loads(text.replace(old, new, 1))
        run = Execution(broken, FEATURE.get(FORMS[name][0]), enabled)
        ref = expected(name, run.args)
        goal = packed(run.output) == packed(ref) if isinstance(ref, list) else run.output == ref
        tests.append(query("mutant " + name, run.isa, z.And(goal, *run.safe), z.sat))
    return tests


def review(report, tables, version, fresh):
    packet = audit(report, tables, version, fresh)
    packet["negative_controls"] = controls(report, tables, packet["context"])
    return packet


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("guarded_packet", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--queries", type=Path, help="Export the SMT-LIB queries under their SHA-256 filenames")
    args = parser.parse_args()
    require(__debug__, "tests require Python assertions")
    if args.queries is not None:
        args.queries.mkdir(parents=True, exist_ok=True)
        SMT_OUTPUT.set(args.queries)
    fresh = json.loads(args.guarded_packet.read_text())
    packet = standalone(args.binary, lanes=True,
                        review=lambda r, t, v: review(r, t, v, fresh))
    args.output.write_text(json.dumps(packet, sort_keys=True, indent=2) + "\n")
    print("Pending review", len(packet["providers"]), "providers, 21 exact boundaries")
