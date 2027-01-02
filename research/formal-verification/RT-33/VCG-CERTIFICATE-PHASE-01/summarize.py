"""Recompute paired phase statistics and check exact archived proof bytes."""
import argparse
import json
from pathlib import Path
from statistics import median
import subprocess

from check import COLD, PRIOR_WIRE, digest, exact_wire, read, require, sha, unwrap

HERE = Path(__file__).resolve().parent


def bounds(values):
    return {"count": len(values), "min": min(values), "median": median(values), "max": max(values)}


def summarize(raw, plan):
    expected = {(case, block, mode) for case in plan["cases"] for block in range(plan["blocks"])
                for mode in ("cold", "warm")}
    rows = {(row["case"], row["block"], row["mode"]): row for row in raw["samples"]}
    require(rows.keys() == expected and len(raw["samples"]) == len(rows), "missing or repeated measured subjects")
    result = {}
    for case, config in plan["cases"].items():
        entry = {}
        for block in range(plan["blocks"]):
            cold, warm = (rows[case, block, mode] for mode in ("cold", "warm"))
            require(cold["receipt"] == warm["receipt"] and cold["receipt"]["checker"] == "valid"
                    and cold["receipt"]["query_sha256"] == sha(exact_wire(config["expected"]).encode())
                    and not cold["hit"] and warm["hit"], "wrong paired exact receipt")
        for mode in ("cold", "warm"):
            values = [rows[(case, block, mode)] for block in range(plan["blocks"])]
            phases = COLD if mode == "cold" else ("lookup",)
            require(all(row["phases"].keys() == set(phases) and
                        sum(item["wall_ns"] for item in row["phases"].values()) <= row["total"]["wall_ns"]
                        for row in values), "phase boundary or elapsed totals changed")
            entry[mode] = {phase: {metric: bounds([(row["total"] if phase == "total" else row["phases"][phase])[metric]
                                                  for row in values])
                                   for metric in ("wall_ns", "peak_rss_kib")}
                           for phase in (*phases, "total")}
        entry["artifact_bytes"] = rows[case, 0, "cold"]["artifact_bytes"]
        require(all(rows[case, block, "cold"]["artifact_bytes"] == entry["artifact_bytes"]
                    for block in range(plan["blocks"])), "same proof and wire have different sizes")
        result[case] = entry
    return {"counts": {"paired_runs": 2 * plan["blocks"], "pipelines": len(rows),
                       "warm_hits": sum(row["hit"] for row in rows.values())},
            "cases": result, "scratch_regular_file_bytes": raw["scratch_regular_file_bytes"]}


def artifacts(raw, plan, root, archive, cvc5):
    archive.mkdir(exist_ok=True)
    wires = {name: exact_wire(item["expected"]) for name, item in plan["cases"].items()}
    wires["prior_overflow"] = read(root / PRIOR_WIRE)["results"]["first"]["request"]["scope"]["wire"]
    for name, wire in wires.items():
        query = archive / f"{name}.smt2"
        query.write_text(wire)
        response = subprocess.check_output([cvc5, *plan["solver_options"], query.name], cwd=archive, timeout=20)
        proof = archive / f"{name}.alethe"
        proof.write_bytes(unwrap(response))
        if name == "prior_overflow":
            expected = raw["controls"]["prior_overflow"]
            require(expected["wire_sha256"] == digest(query) and expected["proof_sha256"] == digest(proof),
                    "prior exact proof or query bytes differ from measured capture")
        else:
            matching = [row["receipt"] for row in raw["samples"] if row["case"] == name]
            require(all(item["query_sha256"] == digest(query) and item["proof_sha256"] == digest(proof)
                        for item in matching), "archived point proof/query digest does not match every timed row")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("raw", "summary"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--archive", type=Path)
    parser.add_argument("--checkout", type=Path)
    parser.add_argument("--cvc5", type=Path)
    args = parser.parse_args()
    raw = read(args.raw)
    plan = read(HERE / "preregister.json")
    result = summarize(raw, plan)
    args.summary.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
    if args.archive is not None:
        require(args.checkout is not None and args.cvc5 is not None, "proof capture needs original sources and cvc5")
        artifacts(raw, plan, args.checkout.resolve(), args.archive.resolve(), args.cvc5.resolve())


if __name__ == "__main__":
    main()
