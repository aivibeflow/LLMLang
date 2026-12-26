"""Recompute paired inference timing and visualize task-level totals."""
import argparse
import base64
import json
import runpy
from pathlib import Path
from statistics import median


def summary(receipt, time):
    rows = receipt["rows"]
    if receipt.get("revision", 1) not in (1, 2) or receipt.get("revision", 1) != time.get("revision", 1):
        raise ValueError("mixed experiment revisions")
    audit = runpy.run_path(str(Path(__file__).resolve().parent.parent / "SGLANG-PINNED-INFERENCE-01/audit_staged.py"))
    if set(rows) != set(audit["TASKS"]):
        raise ValueError("incomplete task roster")
    assert len(time["samples"]) == 18
    modes = ("unconstrained", "xgrammar")
    result = {}
    for task in rows:
        paired = [row for row in time["samples"] if row["task"] == task]
        blocks = [
            [entry for entry in paired if entry["replay"] == replay] for replay in range(3)
        ]
        for replay, block in enumerate(blocks):
            assert [entry["route"] for entry in block] == (list(modes) if replay % 2 == 0 else list(reversed(modes)))
            for entry in block:
                spans = entry["intervals"]
                assert spans["total_ns"] == spans["encode_ns"] + spans["prefill_and_setup_ns"] + spans["generation_ns"]
                assert spans["mask_build_apply_ns"] <= spans["generation_ns"]
                assert spans["model_forward_ns"] <= spans["total_ns"]
        result[task] = {}
        for mode in modes:
            active = [entry["intervals"] for entry in paired if entry["route"] == mode]
            reply = rows[task][mode]
            audit["check_reply"](task, reply, "independent")
            audit["check_control"](receipt, task, 0, rows[task]["prompt"], reply, sglang=False)
            raw = base64.b64decode(reply["reply_base64"], validate=True)
            assert raw.decode("utf-8") == reply["reply"]
            assert reply["budget"] == min(144, 256 - len(reply["prompt_ids"]) + 1)
            if reply["stop"] == "budget":
                assert len(reply["generated_ids"]) == reply["budget"] and reply["generated_ids"][-1] not in (1, 2)
            else:
                assert reply["stop"] == "eos" and reply["generated_ids"][-1] in (1, 2)
                assert len(reply["generated_ids"]) <= reply["budget"]
            opening, marker, tail = raw.partition(b'"task"')
            prefix_stall = opening.strip() == b"{" and bool(marker) and bool(tail) and not tail.strip()
            result[task][mode] = {
                "offered_reply_tokens": len(reply["generated_ids"]), "prompt_tokens": len(reply["prompt_ids"]),
                "stop": reply["stop"], "independent": reply["independent"], "parsed": reply["parsed"],
                "budget": reply["budget"], "bytes": len(raw), "stalls_after_task_key": prefix_stall,
                "milliseconds": {phase: [min(s[phase] for s in active) / 1e6,
                    median(s[phase] for s in active) / 1e6, max(s[phase] for s in active) / 1e6]
                    for phase in active[0]},
            }
        ratios = [next(e["intervals"]["total_ns"] for e in block if e["route"] == modes[1]) /
                  next(e["intervals"]["total_ns"] for e in block if e["route"] == modes[0])
                  for block in blocks]
        result[task]["paired_total_ratio"] = [min(ratios), median(ratios), max(ratios)]
    return {
        "tasks": result,
        "setup_ms": time["common_compilation_and_setup_ns"] / 1e6,
        "route_totals": {mode: {
            "unique_independent_accepts": sum(rows[task][mode]["independent"] == "accepted" and
                                              rows[task][mode]["stop"] == "eos" for task in rows),
            "live_decode_calls": len([entry for entry in time["samples"] if entry["route"] == mode]),
            "aggregate_seconds": sum(entry["intervals"]["total_ns"] for entry in time["samples"]
                                      if entry["route"] == mode) / 1e9,
        } for mode in modes},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    parser.add_argument("time37", type=Path)
    parser.add_argument("time91", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    receipt = json.loads(args.receipt.read_bytes())
    if args.time37.read_bytes() == args.time91.read_bytes():
        raise ValueError("duplicate timing capture")
    data = {seed: summary(receipt, json.loads(path.read_bytes()))
            for seed, path in [("37", args.time37), ("91", args.time91)]}
    if args.chart:
        import matplotlib
        matplotlib.use("svg")
        import matplotlib.pyplot as plt
        plt.rcParams.update({"svg.hashsalt": "xgrammar-pinned-inference-01",
                             "svg.fonttype": "none", "font.size": 10})
        fig, axes = plt.subplots(1, 2, sharey=True, figsize=(9.4, 3.4))
        for ax, (seed, block) in zip(axes, data.items(), strict=True):
            tags = list(block["tasks"])
            for i, task in enumerate(tags):
                for mode, shift, color, marker in (("unconstrained", -0.12, "#214f71", "o"),
                                                   ("xgrammar", 0.12, "#ad5922", "s")):
                    low, mid, high = block["tasks"][task][mode]["milliseconds"]["total_ns"]
                    ax.errorbar(mid, i + shift, xerr=[[mid - low], [high - mid]], fmt=marker,
                                color=color, capsize=3, label=mode if i == 0 else None)
            ax.set_yticks(range(len(tags)), labels=tags)
            ax.set_title(f"Run {seed}")
            ax.set_xlabel("Whole inference time per call (ms)")
            ax.grid(axis="x", alpha=0.25)
        axes[1].legend(loc="best")
        fig.suptitle("Pinned TinyStories staged inference, median and observed range")
        fig.tight_layout()
        fig.savefig(args.chart, metadata={"Date": None})
        args.chart.write_text("\n".join(line.rstrip() for line in args.chart.read_text().splitlines()) + "\n")
    print(json.dumps(data, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
