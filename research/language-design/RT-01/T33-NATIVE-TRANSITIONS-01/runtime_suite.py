"""Preserve categorical results from the maintained production scheduling suite."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[4]
SOURCES = (
    "draft/src/server/native_local_tasks.rs",
    "draft/build/server/tests/mcp_e2e.py",
    "draft/build/server/tests/stackless_handoff_target.py",
    "draft/build/server/tests/local_tasks_target.py",
    "draft/build/server/tests/pinned_fiber_target.py",
)


def summarize(log):
    """Extract scenario results and repeated native test counts without timing noise."""
    output = log.read_text()
    assert "MCP checks passed: scheduling" in output
    record, = re.findall(r"^Timing report: (.+)$", output, flags=re.MULTILINE)
    rows = [json.loads(line) for line in Path(record).read_text().splitlines()]
    scopes = [[row["step"], row["status"]] for row in rows if row["category"] == "scenario"]
    summary, = [row for row in rows if row["category"] == "summary"]
    assert summary["status"] == "passed" and all(status == "passed" for _, status in scopes)
    native = re.findall(r"test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored", output)
    assert [(int(count), int(failed), int(ignored)) for count, failed, ignored in native] == [
        (59, 0, 0), (59, 0, 0), (104, 0, 0), (104, 0, 0),
    ]
    return {"sources": {name: sha256((ROOT / name).read_bytes()).hexdigest() for name in SOURCES},
            "scenarios": scopes, "native_test_runs": [list(map(int, run)) for run in native],
            "reported_result": "passed"}


def main():
    """Convert a successful local scheduling test log to a stable record."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    args = parser.parse_args()
    print(json.dumps(summarize(args.log), indent=2))


if __name__ == "__main__":
    main()
