"""Reconstruct the roster and classify forbidden sets without the producer."""
import collections
import copy
import json
import math
import re
import subprocess
import sys
from pathlib import Path

if not __debug__:
    raise RuntimeError("assertions required")
p = json.loads(Path(__file__).with_name("protocol.json").read_text())
base = p["base"]
root = "research/research-management/"
folder = root + "planning-and-synthesis/"


def git(*args):
    return subprocess.check_output(["git", *args], text=True).rstrip("\n")


def src(path):
    return git("cat-file", "blob", base + ":" + path)


registry = root + "registry/synthesis.json"
s = next(x for x in json.loads(src(registry))["studies"]
         if x["id"] + "/c2" == p["study"])
assert s["criteria"][1]["test"] == p["test"]
matrix = root + "RESEARCH-OPTION-MATRIX-01.md"
prior = folder + "RESIDUAL-LANGUAGE-VECTORS-01/evidence.json"
paths = [matrix, registry, prior, root + "RESEARCH-DEPENDENCY-MAP.md",
         folder + "FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md", *s["reports"].values()]
paths += ["draft/adr/" + n + ".md" for n in [
    "046-generic-user-functions", "052-ownership-and-memory-model",
    "053-threads-coroutines-and-local-storage", "065-affine-resource-contracts",
    "070-scheduling-effect-contracts"]]
pins = {line.split("\t")[1]: line.split()[2]
        for line in git("ls-tree", "-r", base, "--", *paths).splitlines()}
assert set(pins) == set(paths)
coverage = json.loads(src(prior))["coverage"]
lines = src(matrix).splitlines()
expected = []
axes = {}
atoms = 0
for j, line in enumerate(lines, 1):
    fields = line.split("|")
    if len(fields) < 4 or fields[1].strip() not in coverage["rows"]:
        continue
    expected.append([j, fields[1].strip(), line])
    i = len(expected)
    cell = fields[2].replace("**", "").strip()
    tokens = []
    for code in p["manual_axes"][i-1].split():
        if code.isdigit():
            name = "choice"
            labels = "123"[:int(code)]
            assert len(cell.rstrip(".").split(". ")) == len(labels)
        elif code[-1].isdigit():
            name = code[:-1]
            labels = "ABCDEFG"[:int(code[-1])]
        elif i == 6:
            name, labels = "policy", code
            assert [x.strip()[0] for x in cell.split(";")[:-1]] == list(labels)
        else:
            name, labels = code[0], code[1:]
        if i not in (6, 34, 35, 55):
            tokens.extend(name + "-" + c for c in labels)
        atoms += len(labels)
        axes[f"{i}.{name}"] = sorted(
            ("".join(c for k, c in enumerate(labels) if mask >> k & 1)
             for mask in range(1, 2**len(labels))), key=lambda v: (len(v), [labels.index(c) for c in v]))
    assert tokens == [w.strip(".,;") for w in cell.split()
                      if re.fullmatch("[A-Z]+-[A-Z]", w.strip(".,;"))], (i, tokens)
assert len(expected) == len(coverage["rows"]) == len(p["manual_axes"]) == 59
assert set(x[1] for x in expected) == set(coverage["rows"])
assert set(coverage["unmapped_original_39"]) <= set(coverage["rows"])
axes.update({a: modes.split(" ") for a, modes in p["modes"].items()})
assert all(len(d) == len(set(d)) for d in axes.values())


def oracle(key, coord):
    a, *rest = coord
    if key == "close":
        promise, live, proof, age = rest
        if a not in ("1", "2", "3") or proof not in ("1", "2", "3"):
            return "unknown:route"
        if a == "2" or (a == "3" and promise == "logical"):
            return "survives"
        return {"external": {"1": "conflict:live", "3": "conflict:pending"}[a],
                "unknown": "unknown:live",
                "empty": "unknown:freshness" if (a, proof, age) == ("1", "2", "stale")
                else "survives"}[live]
    if key == "file":
        return ({"executable": "conflict:prelude" if a.startswith("A") else "survives",
                 "declarations": "conflict:await" if rest[1].endswith("C") else "survives"}
                [rest[0]])
    if key == "inline":
        return {"none": "survives", "unknown": "unknown:effect",
                "block": "survives" if a == "os" else "adr:070"}[rest[0]]
    if key == "core":
        return "survives" if {"A":"A", "B":"B", "C":"C", "D":"A"}.get(a) == rest[0] else "unknown:refinement"
    if key == "pattern":
        return "survives" if a in ("A", "E", "AE") or rest == ["cleanup"] else "conflict:debt"
    if key == "construction":
        return "survives" if a.endswith("D") or rest == ["shape"] else "unknown:guard"
    if key == "fatal":
        return "conflict:abort" if a.startswith("AB") else "survives"
    if key == "termination":
        return "conflict:diverge" if a.startswith("TP") else "survives"
    return {"call": {("inferred",): "adr:046"},
            "variance": {("unchecked-covariant",): "conflict:write"},
            "terminal": {("request",): "adr:053"},
            "capture": {("cross", "shared-unsync"): "adr:052"}}[key].get(coord, "survives")


def check(data):
    assert data["base"] == base and data["pins"] == pins
    assert data["rows"] == expected and data["domains"] == axes
    assert set(data["tables"]) == set(p["rules"]) == set(p["factors"])
    used = data["free"] + sum(p["factors"].values(), [])
    assert sorted(used) == sorted(axes)
    dist = {frozenset(): math.prod(len(axes[x]) for x in data["free"])}
    local = {}
    for key, names in p["factors"].items():
        rows = data["tables"][key]
        assert len(rows) == math.prod(len(axes[n]) for n in names)
        hist = collections.Counter()
        for index, row in enumerate(rows):
            assert len(row) == len(names)+1
            for name, value in zip(reversed(names), reversed(row[:-1])):
                index, digit = divmod(index, len(axes[name]))
                assert value == axes[name][digit]
            result = oracle(key, tuple(row[:-1]))
            assert row[-1] == result, (key, row)
            hist[result] += 1
        local[key] = dict(hist)
        merged = collections.Counter()
        for flags, count in dist.items():
            for reason, size in hist.items():
                add = set() if reason == "survives" else {reason.split(":")[0]}
                merged[flags | add] += count * size
        dist = merged
    total = math.prod(map(len, axes.values()))
    assert sum(dist.values()) == total
    excluded = sum(n for flags, n in dist.items() if flags.intersection({"adr", "conflict"}))
    assert data["counts"] == [total, excluded, dist[frozenset(["unknown"])], dist[frozenset()]]
    return dict(rows=len(expected), residual=len(coverage["unmapped_original_39"]),
                atoms=atoms, axes=len(axes), free=len(data["free"]), counts=data["counts"],
                local=local, overlap={"+".join(sorted(k)) or "survives":v for k,v in dist.items()})


data = json.loads(Path(sys.argv[1]).read_text())
result = check(data)
tests = {
    "omit": lambda d: d["tables"]["close"].pop(),
    "duplicate": lambda d: d["tables"]["file"].__setitem__(0, d["tables"]["file"][1]),
    "stale": lambda d: d.update(base="0"*40),
    "subject": lambda d: d["rows"][3].__setitem__(1, d["rows"][4][1]),
    "verdict": lambda d: d["tables"]["terminal"][0].__setitem__(-1, "survives"),
    "axis": lambda d: d["domains"].pop("8.I"),
    "pin": lambda d: d["pins"].update({prior:pins[matrix]}),
    "count": lambda d: d["counts"].__setitem__(1, 0)}
for name, mutate in tests.items():
    damaged = copy.deepcopy(data)
    mutate(damaged)
    try:
        check(damaged)
    except AssertionError:
        continue
    raise ValueError(name)
print(json.dumps(dict(result, rejected=list(tests)), indent=2, sort_keys=True))
