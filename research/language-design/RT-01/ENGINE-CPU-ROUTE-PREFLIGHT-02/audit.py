"""Offline check of the archived 8573C observation, independent of capture.py."""
from copy import deepcopy
import json
from pathlib import Path

if not __debug__:
    raise RuntimeError("Assertions required")
here = Path(__file__).resolve().parent
old = json.loads((here.with_name("ENGINE-CPU-ROUTE-PREFLIGHT-01") / "evidence.json").read_text())
assert old["host"]["common"]["avx512_bf16"] is False


def check(d):
    assert d["base"] == "b7aba77bc1c0562250d445dbdc994a4f0618decf"
    assert d["affinity"] == list(range(5)) == [r["cpu"] for r in d["rows"]]
    assert [s.split()[7] for s in d["instructions"]] == ["vdpbf16ps", "vpdpbusd"]
    for row in d["rows"]:
        assert row["model"] == "INTEL(R) XEON(R) PLATINUM 8573C"
        a, b, c, e = row["native"]["leaf7"]
        assert a >= 1
        features = {"avx512f": b >> 16, "avx512_vnni": c >> 11,
                    "avx512_bf16": row["native"]["leaf7_1"][0] >> 5,
                    "amx_tile": e >> 24, "amx_int8": e >> 25, "amx_bf16": e >> 22}
        for name, bit in features.items():
            assert bool(bit & 1) == (name in row["flags"]) == name.startswith("avx512")
        assert row["exit"] == 0 and not row["stderr"]
        lines = row["stdout"].splitlines()
        assert len(lines) == 16
        for line in lines:
            f, i = line.split()
            assert float.fromhex(f) == sum(x*y for x,y in zip([1.,1.], [1.,1.]))
            assert int(i) == sum(x*y for x,y in zip([1]*4, [1]*4))
    assert d["feature_pass"] is True
    assert d["devices"] == [] and d["candidates"] == []
    assert d["commands"] == dict.fromkeys(["vllm", "sglang", "rocminfo", "nvidia-smi"])
    assert d["python"] == {path: [version, dict.fromkeys(
        ["sglang", "vllm", "torch", "xgrammar", "transformers"], False)]
        for path, version in [("/usr/bin/python3", "3.13.5"),
                              ("/workspace/.llmlang-venv/bin/python3", "3.12.14")]}


receipt = json.loads((here / "evidence.json").read_text())
check(receipt)
for mutate in [
    lambda d: d["rows"].pop(),
    lambda d: d["rows"].append(d["rows"][0]),
    lambda d: d.update(base="stale"),
    lambda d: d["rows"][1].update(cpu=4),
    lambda d: d.update(feature_pass=False),
    lambda d: d["rows"][0]["native"]["leaf7_1"].__setitem__(0, 0),
    lambda d: d["rows"][0].update(stdout="0x0p0 4\n"*16),
    lambda d: d["candidates"].append("tokenizer.json"),
]:
    altered = deepcopy(receipt)
    mutate(altered)
    try:
        check(altered)
    except AssertionError:
        continue
    raise RuntimeError("Accepted altered receipt")
print("5 CPUs, 80 lanes per instruction, 8 rejected controls")
