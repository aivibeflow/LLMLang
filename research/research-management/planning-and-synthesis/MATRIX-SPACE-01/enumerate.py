"""Emit the finite product as disjoint local relations and free domains."""
import itertools
import json
import re
import subprocess
from pathlib import Path

p = json.loads(Path(__file__).with_name("protocol.json").read_text())
root = "research/research-management/"
matrix = root + "RESEARCH-OPTION-MATRIX-01.md"
pins = {}


def read(path):
    obj = p["base"] + ":" + path
    pins[path] = subprocess.check_output(["git", "rev-parse", obj], text=True).strip()
    return subprocess.check_output(["git", "show", obj], text=True)


def options(i, cell):
    if i in (34, 35, 55):
        return {"choice": "".join(str(j+1) for j in range(cell.count(".")))}
    if i == 6:
        return {"policy": "".join(re.findall(r"\*\*([A-Z]) ", cell))}
    result = {}
    for name, value in re.findall(r"\b([A-Z]+)-([A-Z])\b", cell):
        result[name] = result.get(name, "") + value
    return result


def classify(rule, v):
    match rule:
        case "core":
            if ''.join(v) not in {"AA", "BB", "CC", "DA"}:
                return "unknown:refinement"
        case "file":
            sf, top, ct = v
            if top == "declarations" and "C" in ct:
                return "conflict:await"
            if top == "executable" and "A" in sf:
                return "conflict:prelude"
        case "termination":
            if set("TP") <= set(v[0]):
                return "conflict:diverge"
        case "call":
            if v[0] == "inferred":
                return "adr:046"
        case "pattern":
            if set("BCD").intersection(v[0]) and v[1] == "leak":
                return "conflict:debt"
        case "close":
            route, promise, live, proof, snapshot = v
            if len(route) > 1 or len(proof) > 1:
                return "unknown:route"
            if route == "1" or (route == "3" and promise == "destroyed"):
                if live == "external":
                    return "conflict:live" if route == "1" else "conflict:pending"
                if live == "unknown":
                    return "unknown:live"
                if route == "1" and proof == "2" and snapshot == "stale":
                    return "unknown:freshness"
        case "capture":
            if v == ("cross", "shared-unsync"):
                return "adr:052"
        case "terminal":
            if v[0] == "request":
                return "adr:053"
        case "inline":
            if v[1] == "unknown":
                return "unknown:effect"
            if v[0] != "os" and v[1] == "block":
                return "adr:070"
        case "variance":
            if v[0] == "unchecked-covariant":
                return "conflict:write"
        case "fatal":
            if set("AB") <= set(v[0]):
                return "conflict:abort"
        case "construction":
            if v[1] == "validated" and "D" not in v[0]:
                return "unknown:guard"
        case _:
            raise ValueError(rule)
    return "survives"


rows = []
domains = {}
active = False
for line, raw in enumerate(read(matrix).splitlines(), 1):
    if raw.startswith("## "):
        active = raw.startswith("## 3.")
    if not active or not raw.startswith("| ") or raw.startswith("| Decision |"):
        continue
    i = len(rows) + 1
    title, cell = raw.split("|")[1:3]
    rows.append([line, title.strip(), raw])
    for axis, letters in options(i, cell).items():
        domains[f"{i}.{axis}"] = [
            "".join(x) for n in range(1, len(letters)+1)
            for x in itertools.combinations(letters, n)]
domains.update({k: v.split() for k, v in p["modes"].items()})
tables = {}
total = remaining = survivors = 1
free = set(domains)
for rule, axes in p["factors"].items():
    free.difference_update(axes)
    table = tables[rule] = [
        [*v, classify(rule, v)] for v in itertools.product(*(domains[a] for a in axes))]
    total *= len(table)
    remaining *= sum(r[-1].split(":")[0] in ("survives", "unknown") for r in table)
    survivors *= sum(r[-1] == "survives" for r in table)
for a in free:
    total *= len(domains[a])
    remaining *= len(domains[a])
    survivors *= len(domains[a])
read(root + "RESEARCH-DEPENDENCY-MAP.md")
folder = root + "planning-and-synthesis/"
read(folder + "FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md")
read(folder + "RESIDUAL-LANGUAGE-VECTORS-01/evidence.json")
registry = json.loads(read(root + "registry/synthesis.json"))
study = next(s for s in registry["studies"] if s["id"] == p["study"].split("/")[0])
for report in study["reports"].values():
    read(report)
for file in subprocess.check_output(["git", "ls-tree", "--name-only", "-r",
                                     p["base"], "draft/adr"], text=True).splitlines():
    if re.match("draft/adr/(046|052|053|065|070)-", file):
        read(file)
print(json.dumps(dict(base=p["base"], pins=pins, rows=rows, domains=domains,
                      free=sorted(free), tables=tables, counts=[total, total-remaining,
                      remaining-survivors, survivors]), sort_keys=True, ensure_ascii=False))
