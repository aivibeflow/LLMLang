"""Reconstruct the registered matrix without loading the producer."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
import itertools
import json
from pathlib import Path
import re
import sys

D = Path(__file__).resolve().parent
P = json.loads((D/"protocol.json").read_bytes())
ARCHIVES = {
    "raw.json": "f2f4e5b4607749f74330262b4c2fa6233dcfcba0ba37235963476ad474918546",
    "replay.json": "e6472855d1f19103709b2233f930214e13962289dc903c64b03003ed56d76d5f",
}
SOURCE = "0b03d580b03f0fb7a56643d51c587e35683cf6f6ad0f4cae7e7b76ac5c3b3bcd"


def identity(obj):
    return sha256(json.dumps(obj, sort_keys=True).encode()).hexdigest()


def check(raw):
    snapshot = raw["snapshot"]
    assert raw["baseline"] == P["baseline"] and re.fullmatch("[0-9a-f]{64}", snapshot)
    assert raw["inputs"] == {n: sha256((D/n).read_bytes()).hexdigest()
                             for n in ("probe.rs","provider.c","run.py","protocol.json","bodies.json")}
    for key, version in [("llvm","LLVM version: 20.1.8"), ("cranelift","Cranelift version: 0.121.0")]:
        assert version in raw[key] and "adcb3d3b4cd3b7c4cde642f3ed537037f293738e" in raw[key]
    assert identity(raw["operations"]) == "5d426441b08efc66f88c523fd2cf3418efdcce5cec1b62eba268d307e7a8fc2c"
    assert identity(raw["functions"]) == "00e7d8e66bcf47dbf89e4d4290fc9c741303470e46e18d45e5091c6b5098cde1"
    funcs = {f["implHash"]: f["canonicalBody"] for f in raw["functions"]}
    bodies = json.loads((D/"bodies.json").read_bytes())
    counts = Counter()
    artifacts = set()
    roster = itertools.product(P["backends"], P["optimize"], ["missing", *P["targets"]])
    for row, (backend, opt, case) in zip(raw["rows"], roster, strict=True):
        assert (row["backend"], row["case"]) == (backend, case)
        target = "linux-x86_64" if case == "missing" else case
        assert row["request"] == dict(snapshot_id=snapshot, target=target, optimize=opt, artifact_kind="native")
        if case != "linux-x86_64":
            assert set(row) == {"backend","case","request","error","message"}
            code, message, reason = {
                "missing": ("BuildFailed","missing C import archive librtcursor.a for linux-x86_64","missing archive"),
                "macos-aarch64": ("BuildFailed","xcrun: No such file or directory (os error 2)","SDK absent")
            }.get(case, ("UnsupportedProfile","expected linux-x86_64 or macos-aarch64","selector"))
            assert (row["error"], row["message"]) == (code, message)
            counts[reason] += 1
            continue
        assert row["snapshot"] == snapshot and row["source"] == SOURCE
        assert row["verification"] == "unchecked" and "error" not in row
        for field in ("archive","artifact","consumer"):
            assert re.fullmatch("[0-9a-f]{64}", row[field])
        artifacts.add(row["artifact"])
        assert any("llmlang_native" in member for member in row["headers"])
        for header in row["headers"].values():
            assert header.startswith("7f454c460201") and header[32:40] == "01003e00"
        for key, body in bodies.items():
            impl = row["exports"]["cursor."+key].removeprefix("llmlang_source_")
            assert funcs[impl]["source"] == body["canonicalBody"]
        assert len(row["imports"]) == 2
        for key, symbol in [("seek","rt_seek"), ("shut","rt_close")]:
            impl = row["exports"]["cursor."+key].removeprefix("llmlang_source_")
            assert funcs[impl]["foreign"]["symbol"] == symbol
            assert row["imports"][impl] == dict(abi="linux-x86_64-sysv", library="rtcursor",
                                                linkage="static_archive", symbol=symbol)
        counts["executed builds"] += 1
        for (label, trace), (expected, vector) in zip(row["traces"], P["oracle"].items(), strict=True):
            assert label == expected and trace == vector, (backend, opt, label, trace)
            counts["traces"] += 1
    assert len(artifacts) == 4
    return dict(counts=dict(counts), requests=len(raw["rows"]))


def validate(raw, summary):
    assert check(raw) == summary


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    if len(sys.argv) == 1:
        runs = []
        for name, pin in ARCHIVES.items():
            blob = (D/name).read_bytes()
            assert sha256(blob).hexdigest() == pin
            runs.append(json.loads(blob))
        raw, replay = runs
        assert raw["snapshot"] != replay["snapshot"]
        assert check(raw) == check(replay)
    else:
        assert sys.argv[1] == "--fresh" and len(sys.argv) == 3
        raw = json.loads(Path(sys.argv[2]).read_bytes())
    summary = check(raw)
    for mutation in ("omit", "duplicate", "stale", "subject", "verdict", "byte", "close", "machine"):
        test, claim = deepcopy(raw), deepcopy(summary)
        row = test["rows"][1]
        if mutation == "omit":
            test["rows"].pop()
        elif mutation == "duplicate":
            test["rows"][2] = row
        elif mutation == "stale":
            test["baseline"] = "0"*40
        elif mutation == "subject":
            row["request"]["snapshot_id"] = "a"*64
        elif mutation == "verdict":
            claim["counts"]["traces"] += 1
        elif mutation == "byte":
            row["traces"][0][1][2] = 97
        elif mutation == "close":
            row["traces"][0][1][6] = 0
        else:
            row["headers"]["wrong.o"] = "00"*20
        try:
            validate(test, claim)
        except (AssertionError, ValueError):
            continue
        raise RuntimeError(mutation)
    print(json.dumps(summary, indent=2, sort_keys=True))
