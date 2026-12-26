"""Independent, narrow compiler-output audit. No outcome or approval is issued."""
import argparse
from collections import defaultdict
from importlib.metadata import version
import io
import os
import sys
import json
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

from elftools.elf.elffile import ELFFile
from iced_x86 import Decoder, FlowControl as F, Mnemonic as M, Register as R, CpuidFeature as C

from builtin_instruction_e2e import REGISTRY, sha, session, linked, check_library, author, rows, review
from libm_instruction_review import context

PACKET = REGISTRY.parents[3] / "reports/implementation-073-075-libm-builtin-routing.json"
MASKED = "qemu64,-sse3,-ssse3,-sse4.1,-sse4.2,-sse4a,-f16c"
BASE = {C.INTEL8086, C.INTEL286, C.INTEL386, C.X64, C.SSE, C.SSE2}
MASK = {"sse3": 2, "ssse3": 4, "sse4.1": 8, "sse4.2": 16, "sse4a": 32, "f16c": 64}
FORMS = dict(paddb="660ffcc1", paddw="660ffdc1", paddd="660ffec1", paddusb="660fdcc1",
             paddsw="660fedc1", pshufb="660f3800c1", pmulld="660f3840c1", extrq="660f79c1",
             crc32="f20f38f1c1", haddpd="660f7cc1", unpcklpd="660f14c1", unpckhpd="660f15c1",
             addpd="660f58c1", vcvtph2ps="c4e27913c0", vcvtps2ph="c4e3791dc000", sqrtss="f30f51c0")
MODEL = "6a0888e806c2ffc0c5f0733e974f9aea55491950d3c47c98669c8b236dde59ae"
QEMU = "36d35ffe5363bd49bfa9c2b6a048e9fb2e798fea38285a5a45f52d34f9869089"


def need(ok, why):
    if not ok:
        raise ValueError(why)


def symbols(data, kind):
    elf = ELFFile(io.BytesIO(data))
    need(elf["e_type"] == kind and elf["e_machine"] == "EM_X86_64", "image")
    rel = defaultdict(list)
    if kind == "ET_REL":
        for section in elf.iter_sections():
            if section["sh_type"] == "SHT_RELA":
                for r in section.iter_relocations():
                    rel[section["sh_info"]].append((r["r_offset"], r["r_info_type"]))
    for s in elf.get_section_by_name(".symtab").iter_symbols():
        if s["st_info"]["type"] != "STT_FUNC" or not s["st_size"]:
            continue
        idx = s["st_shndx"]
        sec = elf.get_section(idx)
        ip = s["st_value"]
        off = ip - sec["sh_addr"]
        start = off + sec["sh_offset"]
        yield s.name, (ip, data[start:start+s["st_size"]], [
            (p-off, t) for p, t in rel[idx] if off <= p < off+s["st_size"]])


def compiled(rlib):
    out = {}
    for name in subprocess.check_output(["ar", "t", rlib], text=True).splitlines():
        if name.endswith(".o"):
            obj = subprocess.check_output(["ar", "p", rlib, name])
            for key, value in symbols(obj, "ET_REL"):
                need(key not in out, "duplicate object symbol")
                out[key] = value
    return out


class Graph:
    def __init__(self, ip, data):
        self.ip, self.data = ip, data
        self.ins = list(Decoder(64, data, ip=ip))
        self.raw = [data[i.ip-ip:i.next_ip-ip].hex() for i in self.ins]
        self.pred = defaultdict(set)
        self.next = {}
        self.ret = set()
        for i in self.ins:
            flow = i.flow_control
            edges = []
            if flow in (F.CONDITIONAL_BRANCH, F.UNCONDITIONAL_BRANCH):
                edges.append(i.near_branch_target)
            if flow in (F.NEXT, F.CALL, F.INDIRECT_CALL, F.CONDITIONAL_BRANCH):
                if i.next_ip == ip+len(data) and flow in (F.CALL, F.INDIRECT_CALL):
                    self.next[i.ip] = []  # terminal panic or unwind call
                    continue
                edges.append(i.next_ip)
            elif flow == F.RETURN:
                self.ret.add(i.ip)
            elif flow != F.UNCONDITIONAL_BRANCH:
                need(i.mnemonic == M.UD2, "unsupported control flow")
            self.next[i.ip] = edges
            for e in edges:
                self.pred[e].add(i.ip)
        need(self.pred.keys() <= self.next.keys() and self.walk() & self.ret, ("invalid CFG", self.pred.keys()-self.next.keys(),ip+len(data)))

    def walk(self, cut=None):
        todo, seen = [self.ip], set()
        while todo:
            p = todo.pop()
            if p not in seen:
                seen.add(p)
                todo.extend(q for q in self.next[p] if (p, q) != cut)
        return seen

    def chain(self, a, b):
        need(0 <= a <= b < len(self.ins), "sequence")
        for k in range(a+1, b+1):
            need(self.pred[self.ins[k].ip] == {self.ins[k-1].ip}, "interior entry")

    def call(self, addr):
        found = [n for n, i in enumerate(self.ins)
                 if i.flow_control == F.CALL and i.near_branch_target == addr]
        need(len(found) == 1, "direct call")
        n = found[0]
        i = self.ins[n]
        need(not self.walk((i.ip, i.next_ip)) & self.ret, "bypass")
        return n

    def check_round(self, k, half, sqrt):
        seq = (["0fae19", "0fae12"] + (["c4e27913c0", "f30f51c0"] if sqrt else []) +
               ["c4e3791dc000", "c5f97ec0", "0fae11"] if half else
               ["0fae18", "0fae11", self.raw[k], "0fae10"])
        j = k - (4 if sqrt else 2)
        init = j - (3 if half else 4)
        self.chain(init, j+len(seq)-1)
        need(self.raw[j:j+len(seq)] == seq, "restore")
        a, b = self.ins[j-2:j]
        m = self.ins[init]
        need(all(i.memory_base == R.RSP and i.memory_index == R.NONE and i.segment_prefix == R.NONE
                 for i in (m, a, b)) and a.mnemonic == b.mnemonic == M.LEA
             and a.op0_register == self.ins[j].memory_base and b.op0_register == self.ins[j+1].memory_base
             and m.memory_displacement == b.memory_displacement == a.memory_displacement+4
             and self.raw[init].startswith("c7") and m.mnemonic == M.MOV and m.immediate32 == 0x1f80
             and (half or self.ins[j-3].mnemonic == M.MOVDQA and self.ins[j-3].op0_register == R.XMM0),
             "rounding")

    def audit(self, entry, cpu):
        feature = entry["feature"]
        expected = [s.strip().split()[0] for _, form in entry["forms"] for s in form.split(";")]
        indices = {}
        for op in expected:
            found = [k for k, i in enumerate(self.ins) if i.mnemonic == getattr(M, op.upper())]
            need(len(found) == 1 and self.raw[found[0]] == FORMS[op], "operand")
            indices[op] = found[0]
        sites = {op: self.ins[k].ip for op, k in indices.items()}
        optional = {i.ip for i in self.ins if set(i.cpuid_features()) - BASE}
        controls = {}
        if feature != "sse2":
            n = self.call(cpu)
            branch = self.ins[n+2]
            self.chain(n-1, n+2)
            need(self.raw[n-1] == f"bf{MASK[feature]:02x}000000", "feature")
            need(self.raw[n+1] == "a801" and branch.mnemonic == M.JNE, "guard")
            no = self.walk((branch.ip, branch.near_branch_target))
            yes = self.walk((branch.ip, branch.next_ip))
            need(no & self.ret and yes & self.ret, "dispatch return")
            fallback = {p for op, p in sites.items() if op in ("unpcklpd", "unpckhpd", "addpd")}
            need(not no & (optional | (set(sites.values()) - fallback)) and not yes & fallback,
                 "dominance")
            controls.update(bypass=(n+2, 0), feature=(n-1, 1), guard=(n+2, branch.len-2 if branch.len == 2 else 1))
        need(set(sites.values()) <= self.walk(), "dead site")
        if expected == ["vcvtph2ps"]:
            k = indices["vcvtph2ps"]
            self.chain(k-2, k)
            need(self.raw[k-2:k] == ["0fb7c0", "c5f96ec0"], "zero extend")
        moves = [k for k, i in enumerate(self.ins) if i.mnemonic == M.VMOVD]
        need(len(moves) == int(feature == "f16c"), "move")
        allowed = {p for op, p in sites.items() if op not in ("addpd", "unpcklpd", "unpckhpd", "sqrtss")}
        need(optional == (allowed | {self.ins[k].ip for k in moves} if feature != "sse2" else set()),
             "unexpected extension")
        for op, k in indices.items():
            if op in ("haddpd", "addpd", "vcvtps2ph"):
                half = op == "vcvtps2ph"
                sqrt = "sqrtss" in expected
                self.check_round(k, half, sqrt)
                controls["rounding."+op] = (k-(7 if sqrt else 5 if half else 6), -4)
                controls["restore."+op] = (k+(2 if half else 1), -1)
        for op, k in indices.items():
            controls["operand."+op] = (k, -2 if op == "vcvtps2ph" else -1)
            if op == "vcvtps2ph":
                controls["operand.immediate"] = (k, -1)
        return sites, controls


def check_object(body, ref, rel):
    copy = bytearray(body)
    for p, kind in rel:
        need(kind in (2, 4, 9) and p+4 <= len(copy), "relocation")
        if kind == 9 and ref[p-3:p] == b"\x48\x8b\x05" and body[p-3:p] == b"\x48\x8d\x05":
            copy[p-2] = ref[p-2]  # GOTPCREL mov to direct lea relaxation
        copy[p:p+4] = ref[p:p+4]
    need(copy == ref, "object mismatch")


def inspect(image, objects, routes, entries):
    syms = dict(symbols(image.read_bytes(), "ET_DYN"))
    receipt = {}
    def get(part):
        names = [s for s in syms if part in s]
        need(len(names) == 1, part)
        name = names[0]
        ip, body, _ = syms[name]
        _, ref, rel = objects[name]
        check_object(body, ref, rel)
        receipt[part] = dict(rva=ip, size=len(body), linked=sha(body), compiled=sha(ref),
                             relocations=len(rel))
        return Graph(ip, body)

    cpu = get("llmlang_simd12cpu_supports")
    features = get("llmlang_simd8features")
    init = get("llmlang_simd19initialize_features")
    detect = get("llmlang_simd6detect")
    need(cpu.call(features.ip) == 3 and cpu.data[:9].hex() == "504088f888442407e8"
         and cpu.data[13:].hex() == "8a4c240720c83c000f95c0240159c3", "mask test")
    need(any(i.flow_control == F.CALL and i.near_branch_target == init.ip for i in features.ins),
         "cache")
    need(any(i.flow_control == F.CALL and i.near_branch_target == detect.ip for i in init.ins), "init")
    xname, = [name for name in syms if "7_xgetbv" in name and name in objects]
    helper = get(xname)
    need(helper.data.hex() == "89f90f01d048c1e2204809d0c3", "xgetbv")
    xget = helper.ip
    n, = [k for k, i in enumerate(detect.ins) if i.flow_control == F.CALL and i.near_branch_target == xget]
    j = detect.raw.index("250000003c")
    b = detect.ins[j+2]
    detect.chain(j, j+2)
    detect.chain(n-1, n+2)
    need(detect.raw[j+1] == "3d0000003c" and b.mnemonic == M.JE
         and detect.ins[n].ip not in detect.walk((b.ip, b.near_branch_target))
         and detect.raw[n-1] == "31ff" and detect.raw[n+1:n+3] == ["4883e006", "4883f806"], "xcr0")
    checks = {}
    for pin, caller in routes.items():
        if not any(pin in name for name in syms):
            continue
        g = get("llmlang_source_"+pin)
        public = get("llmlang_source_"+caller)
        public.call(g.ip)
        need(all(set(i.cpuid_features()) <= BASE for i in public.ins), "wrapper extension")
        sites, controls = g.audit(entries[pin], cpu.ip)
        for reason, (k, off) in controls.items():
            changed = bytearray(g.data)
            i = g.ins[k]
            if reason == "bypass":
                # Replace complete prologue instructions with a jump past the query.
                end = next(i.next_ip-g.ip for i in g.ins if i.next_ip-g.ip >= 5)
                delta = i.near_branch_target - g.ip - 5
                changed[:end] = b"\xe9" + delta.to_bytes(4, "little", signed=True) + b"\x90"*(end-5)
            else:
                changed[(i.ip if off >= 0 else i.next_ip)-g.ip+off] ^= 1
            try:
                Graph(g.ip, bytes(changed)).audit(entries[pin], cpu.ip)
            except ValueError as e:
                need(str(e) == reason.split(".")[0], (str(e), reason))
            else:
                raise AssertionError(reason)
        checks[pin] = dict(sites=sites, rejected=sorted(controls), caller=caller)
    return dict(symbols=receipt, providers=checks, image=sha(image.read_bytes()))


def probe(image, rlib, qemu):
    """Run separate consumers with directed rounding and pre-existing sticky flags."""
    src = image.with_suffix(".rs")
    half = image.name == "half_oracle"
    setup = """
    let input = F16::from_bits(0x4000);
""" if half else """
    let v = load_i32x4(&[0,0x3ff00000,0,0x3ca00000]); // 1 + 2^-53
    let mut out = [0i32;4];
"""
    calls = """
    let a = from_f32_f16(f32::from_bits(0x3f801000));
    assert_eq!(get(), saved);
    assert_eq!(a.to_bits(),0x3c00);
    assert_eq!(sqrt_f16(input).to_bits(),0x3da8);
    assert_eq!(get(), saved);
    assert_eq!(to_f32_f16(input),2.0);
""" if half else """
    let a = haddpd_bits_i32x4(v,v);
    store_i32x4(&mut out,a).unwrap();
    assert_eq!(out,[0,0x3ff00000,0,0x3ff00000]);
"""
    body = src.read_text().replace("fn main()", "fn oracle()") + """
fn get()->u32 {
    let mut x=0u32;
    unsafe {core::arch::asm!("stmxcsr [{0}]",in(reg) &mut x);}
    x
}
fn set(x:u32) {unsafe {core::arch::asm!("ldmxcsr [{0}]",in(reg) &x);}}
fn main(){
    oracle();
    let old=get();
""" + setup + """
    for mode in 0..4 {
    let saved=0x1f81 | (mode<<13);
    set(saved);
""" + calls + """
    assert_eq!(get(), saved);
    set(old);
    }
}
"""
    source = image.with_name(image.name+"_probe.rs")
    source.write_text(body)
    exe = source.with_suffix("")
    subprocess.run([os.environ.get("RUSTC","rustc"), "--edition=2021", "--extern",
                    "llmlang_native="+str(rlib), "-o", exe, source], check=True)
    # Software half fallbacks have a different FP environment scope.
    profiles = ["max"] if half else ["max", MASKED]
    for cpu in profiles:
        subprocess.run([qemu, "-cpu", cpu, exe], check=True, timeout=90)
    return dict(source=sha(source.read_bytes()), executable=sha(exe.read_bytes()), profiles=profiles,
                initial_mxcsr=[0x1f81 | mode << 13 for mode in range(4)])


def trace(image, report, qemu, enabled):
    """Correlate translated guest PCs with an independent execution trace."""
    log = image.with_suffix(".log")
    cpu = "max" if enabled else MASKED
    command = [qemu, "-cpu", cpu]
    subprocess.run([*command, "-d", "in_asm", "-D", log, image], check=True, timeout=90)
    blocks = defaultdict(dict)
    for block in log.read_text().split("IN: "):
        match = re.match(r"\S*llmlang_source_([0-9a-f]{64})", block)
        if match and match[1] in report["providers"]:
            pcs = [int(v, 16) for v in re.findall(r"^0x([0-9a-f]+):", block, re.M)]
            blocks[match[1]][pcs[0]] = set(pcs)
    need(blocks.keys() == report["providers"].keys(), "unobserved provider")
    base, = {min(tbs)-report["symbols"]["llmlang_source_"+pin]["rva"] for pin, tbs in blocks.items()}
    need(base % 4096 == 0, "base")
    selected = {}
    want = set()
    for pin, tbs in blocks.items():
        want.add(min(tbs))
        selected[pin] = []
        for op, rva in report["providers"][pin]["sites"].items():
            hit = [tb for tb, pcs in tbs.items() if base+rva in pcs]
            fallback = op in ("unpcklpd", "unpckhpd", "addpd")
            need(bool(hit) == (not enabled if fallback else enabled or op.startswith("padd")), op)
            if hit:
                selected[pin].append(op)
                want.add(hit[0])
    filters = ",".join(f"{pc:#x}+1" for pc in sorted(want))
    subprocess.run([*command, "-d", "exec,nochain", "-dfilter", filters, "-D", log, image],
                   check=True, timeout=120)
    with log.open() as stream:
        for line in stream:
            match = re.search(r"\[\w+/(\w+)/", line)
            if match:
                want.discard(int(match[1], 16))
            if not want:
                break
    need(not want, ("missing TB", want))
    log.unlink()
    return dict(cpu=cpu, observed=selected)


def bind(data, expected):
    need(sha(data) == expected, "linked digest")


def collect():
    need(sha(args.qemu.read_bytes()) == QEMU, "emulator")
    need(not sys.flags.optimize, "assertions disabled")
    packet = json.loads(PACKET.read_text())
    registry = json.loads(REGISTRY.read_text())
    entries = registry["providers"]
    ctx = context()
    need(all(registry[k] == ctx[k] for k in ("runtime", "component_registry", "target", "language")), "context")
    need(sha(REGISTRY.read_bytes()) == packet["registry_sha256"], "registry")
    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        if not args.state:
            args.state = root/"author"
            args.state.mkdir()
            names = {i["interfaceHash"]: i["name"] for i in rows("interfaces")}
            simd = {b["implHash"] for b in rows("bindings")
                    if names[b["interfaceHash"]].startswith("libm.simd_")}
            with session(args.server.resolve(), args.state) as client:
                fresh = author(client, additional=simd, lanes=True, builtin_review=review)
                need(all(fresh[k] == packet[k] for k in fresh), "publication")
        shutil.copytree(args.state/"packages", root/"packages")
        shutil.copyfile(args.state/"state.pb", root/"state.pb")
        with session(args.server.resolve(), root) as client:
            build = client.call("build_package", {"package_name":"libm", "target":"linux-x86_64"})
            check_library(build, packet["routes"])
            need(build["instruction_review"] == packet["build_review"], "review binding")
            inputs = build["build_inputs"]
            need(inputs["version_hash"] == packet["libm"] and
                 inputs["imports"]["builtin:native_package"] == packet["builtin"], "version")
            bindings = {b["impl_hash"]: b["interface_hash"] for b in inputs["bindings"]
                        if b["package_name"] == "builtin"}
            need(all(bindings[p] == entries[p]["interface_hash"] for p in entries), "binding")
            observations = linked(build, root, args.qemu)
            need(observations["observations"]["baseline"] == [False]*6 and
                 observations["observations"]["optional"] == [True]*6, "profiles")
            rlib = Path(build["artifact"])
            objects = compiled(rlib)
            reports = {}
            for name in ("half_oracle", "simd_oracle"):
                image = root/name
                report = inspect(image, objects, packet["routes"], entries)
                bind(image.read_bytes(), observations["linked_samples"][name])
                try:
                    bind(image.read_bytes()+b"x", report["image"])
                except ValueError as e:
                    need(str(e) == "linked digest", "binding control")
                else:
                    raise AssertionError("accepted altered image")
                report["rejected_appended_byte"] = True
                report["source"] = sha(image.with_suffix(".rs").read_bytes())
                for enabled in (False, True):
                    report["enabled" if enabled else "masked"] = trace(image, report, args.qemu, enabled)
                bind(image.read_bytes(), report["image"])
                report["mxcsr_probe"] = probe(image, rlib, args.qemu)
                reports[name] = report
            pins = [p for r in reports.values() for p in r["providers"]]
            need(len(pins) == len(set(pins)) == len(entries), "coverage")
            return dict(images=reports, library=sha(rlib.read_bytes()), runtime=registry["runtime"],
                        target=registry["target"], model_archive=MODEL, emulator=QEMU,
                        observations=observations["observations"], server=sha(args.server.read_bytes()),
                        tools={n:version(n) for n in ("iced-x86", "pyelftools")},
                        routing_packet=sha(PACKET.read_bytes()), approval="PENDING",
                        generated_source=inputs["generated_source_sha256"], rustc=inputs["rustc"],
                        review=build["instruction_review"], builtin=packet["builtin"], libm=packet["libm"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--state", type=Path)
    parser.add_argument("qemu", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(json.dumps(collect(), sort_keys=True, indent=2)+"\n")
