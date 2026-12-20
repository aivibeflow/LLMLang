"""Extract the source ranges reviewed for the 24-document cohort."""

from hashlib import sha1
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[4]
PLAN_BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
QUEUE = "research/quality-audit/2026-11-23-root-census-observations.json"
SPANS = (
    [(13, 42), (45, 55)], [(54, 110), (149, 184)], [(13, 45)], [(56, 101)],
    [(61, 104)], [(48, 98)], [(58, 106)], [(48, 82)],
    [(15, 42)], [(53, 83)], [(37, 54), (114, 153)], [(9, 36)],
    [(9, 28), (134, 157)], [(43, 65)], [(20, 44)], [(35, 60)],
    [(91, 112), (174, 203), (243, 258)], [(59, 108)], [(1, 11), (82, 111)], [(100, 157)],
    [(14, 24), (40, 60), (101, 118)], [(78, 115)], [(13, 39), (85, 115)], [(598, 639)],
)


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, timeout=60)


def main():
    source = json.loads(git("show", f"{PLAN_BASELINE}:{QUEUE}"))
    baseline = source["baseline_commit"]
    result = []
    for rank, (row, spans) in enumerate(zip(source["review_queue"], SPANS, strict=True), 1):
        data = git("show", f"{baseline}:{row['path']}")
        oid = sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
        if oid != row["blob"]:
            raise ValueError(f"report differs from queue: {row['path']}")
        lines = data.decode("utf-8").splitlines()
        if any(start < 1 or end > len(lines) or start > end for start, end in spans):
            raise ValueError(f"line range out of bounds: {rank}")
        result.append({
            "review_id": f"D{rank:02}",
            "path": row["path"],
            "verified_blob": oid,
            "kind": row["kind"],
            "warning_count_as_recorded": row["warning_count"],
            "reviewed_source_lines": spans,
        })
    print(json.dumps({"plan_baseline": PLAN_BASELINE, "queue_path": QUEUE, "queue_baseline": baseline,
                      "method": "Hash Git object framing and bytes, independent of queue scanner.",
                      "items": result}, indent=2))


if __name__ == "__main__":
    main()
