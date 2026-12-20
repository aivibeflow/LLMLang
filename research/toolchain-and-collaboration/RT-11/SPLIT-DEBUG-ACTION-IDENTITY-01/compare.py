"""Independently recompute exact ELF action and artifact comparisons from two seeds."""

import argparse
from hashlib import sha256
import json
from pathlib import Path


PAIRS = {
    "gnu_repeat": ("gnu_initial", "gnu_repeat"),
    "llvm_retained_fresh": ("llvm_retained", "llvm_fresh"),
    "gnu_retained_fresh": ("gnu_initial", "gnu_fresh"),
    "gnu_to_llvm_retained": ("gnu_initial", "llvm_retained"),
}
SURFACES = ("unstripped", "primary", "debug", "text_sha256", "debuglink", "outcome")


def action_key(row):
    """Recompute a study-local fingerprint, with no claim of policy authority."""
    return sha256(json.dumps(row, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def equality(left, right):
    """Compare independently recorded quantities for exact equality."""
    return {key: left[key] == right[key] for key in SURFACES}


def summarize(raw):
    """Match ordinary routes and same-input direct packaging repetitions."""
    ordinary = raw["ordinary"]
    outputs = raw["direct"]
    g1, g2, l1, l2 = outputs
    assert [row["tool"] for row in outputs] == ["gnu", "gnu", "llvm", "llvm"]
    assert all(row["unstripped"] == ordinary["gnu_initial"]["unstripped"] for row in outputs)
    commands = [row["arguments"] for row in ordinary["gnu_initial"]["objcopy"]]
    assert all(commands == [step["arguments"] for step in row["objcopy"]] for row in ordinary.values())
    request = raw["request"]
    projected = [{"input": row["unstripped"], "commands": commands, "name": f"{request['snapshot_id']}-{request['target']}"}
                 for row in outputs]
    complete = [candidate | {"tool_sha256": raw["objcopy"][row["tool"]]["sha256"]}
                for row, candidate in zip(outputs, projected, strict=True)]
    return {
        "ordinary": {label: equality(ordinary[left], ordinary[right]) | {
            "compiler_input": ordinary[left]["compiler"] == ordinary[right]["compiler"],
        } for label, (left, right) in PAIRS.items()},
        "direct": {"gnu_repeat": equality(g1, g2), "llvm_repeat": equality(l1, l2),
                   "cross_tool": equality(g1, l1), "gnu_ordinary_comparison": equality(g1, ordinary["gnu_initial"])},
        "counts": {"ordinary_builds": len(ordinary), "direct_packaging_pairs": len(outputs),
                   "compiler_invocations": sum(len(row["compiler"]) for row in ordinary.values()),
                   "ordinary_objcopy_invocations": sum(len(row["objcopy"]) for row in ordinary.values()),
                   "exact_input_only_action_encodings": len(set(map(action_key, projected))),
                   "input_and_tool_action_encodings": len(set(map(action_key, complete)))},
        "runtime_outcomes": sorted({tuple(row["outcome"]) for row in [*ordinary.values(), *outputs]}),
        "retained_snapshot": request["snapshot_id"],
    }


def main():
    """Require all categorical exact-byte and runtime observations to agree across reruns."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("replays", nargs="+", type=Path)
    args = parser.parse_args()
    results = [summarize(json.loads(path.read_text())) for path in args.replays]
    assert all(row == results[0] for row in results[1:]), results
    print(json.dumps(results[0], indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
