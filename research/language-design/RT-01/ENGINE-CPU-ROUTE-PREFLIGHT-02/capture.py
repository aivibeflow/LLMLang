"""Capture local prerequisites only. No model or network operations."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
prior = here.with_name("ENGINE-CPU-ROUTE-PREFLIGHT-01")


def run(*args):
    return subprocess.check_output(args, text=True, timeout=5).strip()


info = {}
for block in Path("/proc/cpuinfo").read_text().strip().split("\n\n"):
    row = dict([v.strip() for v in line.split(":", 1)] for line in block.splitlines() if ":" in line)
    info[int(row["processor"])] = row
data = dict(base=json.loads((here / "protocol.json").read_text())["base"],
            affinity=sorted(os.sched_getaffinity(0)), rows=[],
            gcc=run("gcc", "--version").splitlines()[0],
            objdump=run("objdump", "--version").splitlines()[0],
            limits={k: Path("/sys/fs/cgroup", k).read_text().strip()
                    for k in ("cpu.max", "memory.max")})
with tempfile.TemporaryDirectory() as tmp:
    bits, lanes = Path(tmp, "bits"), Path(tmp, "lanes")
    run("gcc", prior / "cpuid.c", "-o", bits)
    run("gcc", "-O0", "-mavx512bf16", "-mavx512vnni", here / "lanes.c", "-o", lanes)
    data["instructions"] = [s.strip() for s in run("objdump", "-d", lanes).splitlines()
                            if "vdpbf16ps" in s or "vpdpbusd" in s]
    for cpu in data["affinity"]:
        pin = ["taskset", "-c", str(cpu)]
        child = subprocess.run(pin + [lanes], text=True, capture_output=True, timeout=5)
        data["rows"].append(dict(cpu=cpu, model=info[cpu]["model name"],
                                 flags=info[cpu]["flags"].split(),
                                 native=json.loads(run(*pin, bits)), exit=child.returncode,
                                 stdout=child.stdout, stderr=child.stderr))
data["feature_pass"] = all(r["exit"] == 0 and
                           {"avx512f", "avx512_bf16", "avx512_vnni"} <= set(r["flags"])
                           for r in data["rows"]) and len(data["instructions"]) == 2
data["devices"] = sorted(str(p) for pat in ("nvidia*", "dri", "kfd", "accel") for p in Path("/dev").glob(pat))
data["commands"] = {k: shutil.which(k) for k in ("vllm", "sglang", "nvidia-smi", "rocminfo")}
data["python"] = {}
for exe in sorted({sys.executable, "/workspace/.llmlang-venv/bin/python3", "/usr/bin/python3"}):
    data["python"][exe] = json.loads(run(exe, "-B", "-c", """
import importlib.util, json, platform
print(json.dumps([platform.python_version(), {k: bool(importlib.util.find_spec(k))
    for k in ('sglang','vllm','torch','xgrammar','transformers')}]))
"""))
roots = ["/workspace", "/opt", "/usr/local", str(Path.home()/".cache")]
data["candidates"] = sorted(subprocess.check_output([
    "find", *roots, "(", "-name", "sglang", "-o", "-name", "vllm",
    "-o", "-name", "sglang*.whl", "-o", "-name", "vllm*.whl",
    "-o", "-name", "*.safetensors", "-o", "-name", "tokenizer.json",
    "-o", "-name", "*.gguf", "-o", "-name", "pytorch_model*.bin",
    "-o", "-name", "models--*", ")"], text=True).splitlines())
print(json.dumps(data, indent=2))
