"""Retain exact resource observations while comparing stable fixture outcomes."""

from hashlib import sha256
import json
from pathlib import Path
import runpy
import sys

HERE = Path(__file__).resolve().parent
independent = runpy.run_path(str(HERE / "run.py"))["independent"]


def split(path):
    """Check raw measurements and isolate only observed execution-dependent fields."""
    raw = Path(path).read_bytes()
    result = json.loads(raw)
    variant = {"receipt_sha256": sha256(raw).hexdigest()}
    build = result["build"]
    assert build.pop("built_snapshot") == build["committed_snapshot"]
    for field in ("builtin_snapshot", "committed_snapshot", "native_sha256"):
        variant[field] = build.pop(field)
    control = result["scope_control"]
    workers = control.pop("workers")
    assert len(set(workers)) == 2 and all(tid > 0 for tid in workers)
    assert result["stable_scope_control"] == control | {"distinct_workers": True, "offload_result": "None"}
    observations = result["observations"]
    assert [independent(case) for case in observations] == result["stable"]
    for case in observations:
        for field in ("spans", "own_cpu_ns", "delegate_cpu_ns", "total_cpu_ns"):
            case.pop(field)
    return result, variant


def main(first, second):
    """Require the grant outcomes, data, scopes and provider coverage to agree."""
    a, va = split(first)
    b, vb = split(second)
    assert a == b
    print(json.dumps(a | {"raw_run_variants": [va, vb]}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main(*sys.argv[1:])
