"""Compare exact local runtime launch histories with a scoped T33 cancellation projection."""

import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASELINE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
RUNTIME = "draft/src/server/native_local_tasks.rs"
TASK = "agent-test-tasks/examples/T33-scheduler-cancellation.md"
REFERENCE = "research/language-design/RT-01/T33-NATIVE-TRANSITIONS-01/step.body.json"
FIELDS = ("pending_first", "pre", "body", "cleanup", "post", "pre_accepts", "pre_flag", "polls", "drops",
          "body_accepts", "cleanup_accepts", "flag_at_drop_start", "flag_at_drop_end", "ready_at_drop",
          "outcome", "post_accepts", "flag_after_settlement")


def sha(raw):
    """Bind a byte artifact to its exact contents."""
    return sha256(raw).hexdigest()


def local_model(pending_first, pre, body, cleanup, post):
    """Predict public acknowledgments and the result of a cancellation checkpoint."""
    accepted_before = pre > 0
    accepted_in_body = not accepted_before and body > 0
    chosen_cancelled = accepted_before or (pending_first and accepted_in_body)
    observed_before_drop = accepted_before or accepted_in_body
    accepted_in_cleanup = cleanup > 0 and not observed_before_drop
    final_flag = observed_before_drop or accepted_in_cleanup
    polls = 0 if accepted_before else (2 if pending_first and not accepted_in_body else 1)
    return (int(accepted_before), int(accepted_before), polls, 1, int(accepted_in_body),
            int(accepted_in_cleanup), int(observed_before_drop), int(final_flag), 0,
            -1 if chosen_cancelled else 7, 0, int(final_flag))


def projection(record, hide_ack, freeze_flag):
    """Project only the cancellation observations that differ at the cleanup boundary."""
    result = tuple(record[key] for key in ("cleanup_accepts", "flag_at_drop_end", "flag_after_settlement",
                                         "ready_at_drop", "outcome", "post_accepts"))
    ack, flag_in_cleanup, flag_after_settlement, readiness, outcome, post = result
    if hide_ack:
        ack = 0
    if freeze_flag:
        flag_in_cleanup = flag_after_settlement = record["flag_at_drop_start"]
    return ack, flag_in_cleanup, flag_after_settlement, readiness, outcome, post


def verify(lines):
    """Compare every native history and independently evaluate the candidate projections."""
    matrix = list(product(range(2), range(4), range(4), range(4), range(4)))
    counters, witnesses, records = Counter(), {}, []
    for inputs, line in zip(matrix, lines, strict=True):
        observed = tuple(map(int, line.split()))
        assert observed[:5] == inputs and observed[5:] == local_model(*inputs), observed
        row = dict(zip(FIELDS, observed, strict=True))
        records.append(row)
        prior = int(row["pre"] > 0 or (row["pre"] == 0 and row["body"] > 0))
        expected = (0, prior, prior, 0, row["outcome"], 0)
        for label, hide_ack, freeze_flag in (("all_observations", False, False), ("hide_ack", True, False),
                                             ("freeze_flag", False, True), ("hide_ack_and_freeze_flag", True, True)):
            if projection(row, hide_ack, freeze_flag) != expected:
                counters[label] += 1
                witnesses.setdefault(label, {"observed": row, "expected_projection": expected})
            else:
                counters[label] += 0
        counters["cancelled"] += row["outcome"] == -1
        counters["completed"] += row["outcome"] == 7
        counters["ready_in_drop"] += row["ready_at_drop"] != 0
        counters["terminal_request_accepted"] += row["post_accepts"]
    assert len(records) == 512 and counters["cancelled"] + counters["completed"] == 512
    assert counters["all_observations"] == counters["hide_ack"] == counters["freeze_flag"] == 24
    assert counters["hide_ack_and_freeze_flag"] == counters["ready_in_drop"] == counters["terminal_request_accepted"] == 0
    return {"histories": records, "counts_per_optimization": counters, "first_disagreement": witnesses}


def compiled(compiler):
    """Build the exact archived runtime bytes at two native optimization levels."""
    raw = subprocess.check_output(["git", "show", f"{BASELINE}:{RUNTIME}"], cwd=ROOT, timeout=30)
    assert (ROOT / RUNTIME).read_bytes() == raw
    transcripts = []
    with TemporaryDirectory(prefix="llmlang-t33-cancel-phases-") as work:
        directory = Path(work)
        native = directory / "native.rs"
        native.write_bytes(raw)
        for level in (0, 3):
            binary = directory / f"probe-{level}"
            subprocess.run([compiler, "--edition=2021", "-Awarnings", "-C", f"opt-level={level}", HERE / "probe.rs",
                            "-o", binary], check=True, timeout=90,
                           env={**os.environ, "LLMLANG_T33_RUNTIME": str(native)})
            transcripts.append(subprocess.check_output([binary], timeout=30, text=True))
    assert transcripts[0] == transcripts[1]
    return verify(transcripts[0].splitlines()) | {"runtime_sha256": sha(raw)}


def main():
    """Preserve all histories, the audited source and clean per-optimization comparison."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rustc", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    sources = (Path(__file__), HERE / "probe.rs", ROOT / TASK, ROOT / REFERENCE)
    result = compiled(args.rustc)
    print(json.dumps({"baseline": BASELINE, "machine": platform.machine(), "python": platform.python_version(),
                      "rustc": subprocess.check_output([args.rustc, "--version"], text=True).strip(),
                      "rustc_sha256": sha(args.rustc.read_bytes()),
                      "source_sha256": {str(p.relative_to(ROOT)): sha(p.read_bytes()) for p in sources},
                      **result}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
