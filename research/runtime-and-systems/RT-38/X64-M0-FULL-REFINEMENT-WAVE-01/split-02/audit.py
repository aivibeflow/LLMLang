"""Recompute the split-02 terminal frontier independently from the recorded trace."""
from collections import defaultdict
import csv
import hashlib
import json
from pathlib import Path
import re
from check import check


def require(condition, message):
    if not condition:
        raise ValueError(message)


rows = Path("graph.tsv").read_text().splitlines()
plan = check(rows)
expected = defaultdict(set)
for row in rows:
    phase, theory, *_ = row.split("\t")
    expected[phase].add(theory)
log = Path("build.log").read_bytes()
trace = log.decode()
receipt = json.loads(Path("build.json").read_text())
require(receipt["sha256"] == hashlib.sha256(log).hexdigest(), "trace digest")
stages = ["CKernel", "CSpec", *plan][:6]
require(re.findall(r"^Building (\S+) \.\.\.$", trace, re.M) == stages, "starts")
require(re.findall(r"^Finished (\S+) \(", trace, re.M) == stages[:-1], "finishes")
require(list(receipt["sessions"]) == stages, "session roster")
require("***" not in trace, "build diagnostic")
completed = set()
for phase in stages:
    starts, ends = [], []
    for line in trace.splitlines():
        if line.startswith(phase + ": theory "):
            name, *rest = line.split()[2:]
            if not rest:
                starts.append(name)
            elif rest[0] == "100%":
                ends.append(name)
    data = receipt["sessions"][phase]
    require(len(set(starts)) == len(starts) == data["started"], phase)
    require(len(set(ends)) == len(ends) == data["finished"], phase)
    require(set(ends) <= set(starts) and sorted(set(starts)-set(ends)) == data["pending"], phase)
    if phase in expected:
        require(set(starts) <= expected[phase], "wrong theory subject")
        completed.update(ends)
    if phase == stages[-1]:
        require(data["pending"] == ["Refine.Bits_R"] and "return_code" not in data, "frontier")
        require("Refine.InvariantsPre_H" in ends, "prior failure not passed")
    else:
        require(data["return_code"] == 0 and data["heap_bytes"] > 0 and not data["pending"], phase)
        if phase in expected:
            require(set(ends) == expected[phase], phase)
    print(phase, len(ends), "finished", len(starts), "started")

old = json.loads(Path("../split-01/terminal-receipt.json").read_text())["sessions"]
prior = {n for p in ("RT38_PC99_Cut", "CBaseRefine")
         for n, state in old[p][p]["theories"].items() if state == "finished"}
print("After CSpec", len(completed), "previously unfinished", len(completed - prior),
      "previously finished but now deferred", len(prior - completed))
with open("memory.csv") as stream:
    samples = list(csv.DictReader(stream))
end = json.loads(Path("termination.json").read_text())
require(end["reason"] == "new cgroup OOM" and end["exit"] == -15, "termination")
require(float(samples[-1]["elapsed_s"]) == end["elapsed_s"], "elapsed")
for field in ("oom", "oom_kill"):
    require(all(row[field] == "0" for row in samples[:-1]) and samples[-1][field] == "1", field)
print(len(samples), "samples", end["elapsed_s"], "seconds")
for key in ("current_B", "anon_B", "file_B", "peak_B"):
    print(key, max(int(row[key]) for row in samples))
