"""Check the terminal retry against the frozen DAG, attempt 1 receipts and prior trace."""
from pathlib import Path
import csv
import hashlib
import json
import re
from check import check


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


trial = Path("followup")
graph = (trial / "graph.tsv").read_text().splitlines()
plan = check(graph, json.loads((trial / "cuts.json").read_text()))
phases = list(plan)
saved = json.loads(Path("build.json").read_text())["sessions"]
prefix = [f"{name} {field} {row[field]}" for name, row in saved.items()
          if "return_code" in row for field in ("heap_sha256", "database_sha256")]
require((trial / "prefix.sha256").read_text().splitlines() == prefix, "prefix mismatch")
log = (trial / "build.log").read_bytes()
receipt = json.loads((trial / "build.json").read_text())
require(hashlib.sha256(log).hexdigest() == receipt["sha256"], "trace digest")
text = log.decode()
stages = phases[3:10]
require(list(receipt["sessions"]) == stages, "receipt roster")
require(re.findall(r"^Building (\S+) \.\.\.$", text, re.M) == stages, "start roster")
require(re.findall(r"^Finished (\S+) \(", text, re.M) == stages[:-1], "finish roster")
require("***" not in text, "build diagnostic")
nodes = {stage: {line.split("\t")[1] for line in graph if line.startswith(stage + "\t")}
         for stage in phases}
verified = set.union(*(nodes[phase] for phase in phases[:3]))
for stage in stages:
    started = re.findall(rf"^{stage}: theory (\S+)$", text, re.M)
    done = re.findall(rf"^{stage}: theory (\S+) 100% ", text, re.M)
    data = receipt["sessions"][stage]
    require(len(started) == len(set(started)) == data["started"], stage)
    require(len(done) == len(set(done)) == data["finished"], stage)
    require(set(done) <= set(started) <= nodes[stage], stage)
    require(sorted(set(started)-set(done)) == data["pending"], stage)
    if stage == stages[-1]:
        require(data["pending"] == ["Refine.ArchIpc_R"] and "return_code" not in data, stage)
    else:
        require(set(done) == nodes[stage] and data["return_code"] == 0 and data["heap_bytes"] > 0, stage)
        verified.update(done)
    print(stage, len(done), "finished of", plan[stage])
require("Refine.Bits_R" in verified and "Refine.InvariantsPre_H" in verified, "frontier")
old = json.loads(Path("../split-01/terminal-receipt.json").read_text())["sessions"]
prior = {n for p in ("RT38_PC99_Cut", "CBaseRefine")
         for n, state in old[p][p]["theories"].items() if state == "finished"}
print("Verified prefix", len(verified), "of", sum(plan.values()) - plan["CRefine"])
print("Including partial markers", len(verified | set(done)))
print("Prefix absent from prior finished set", len(verified - prior), "deferred", len(prior - verified))
with (trial / "memory.csv").open() as f:
    samples = list(csv.DictReader(f))
termination = json.loads((trial / "termination.json").read_text())
require(termination["reason"] == "proof deadline" and termination["exit"] == -15, "exit")
require(float(samples[-1]["elapsed_s"]) == termination["elapsed_s"], "timer")
require(all(row["oom"] == row["oom_kill"] == "1" for row in samples), "OOM")
print(len(samples), "samples", termination["elapsed_s"], "seconds")
for field in ("current_B", "anon_B", "file_B", "peak_B"):
    print(field, max(int(row[field]) for row in samples))
print("Combined seconds", termination["elapsed_s"] + json.loads(Path("termination.json").read_text())["elapsed_s"])
