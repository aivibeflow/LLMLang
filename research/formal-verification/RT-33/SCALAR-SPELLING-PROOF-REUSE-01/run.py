#!/usr/bin/env python3
"""Measure actual Boogie proof reuse after scoped spelling and behavior changes."""

import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
import shlex
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROFILE = ROOT / "research/language-design/RT-31/PRODUCTION-SCALAR-PROFILES-01"
PRIOR = PROFILE / "evidence.json"
SERVER = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"


def digest(path):
    """Bind an input by its exact stored bytes."""
    return sha256(path.read_bytes()).hexdigest()


def checked_events(journal, offset):
    """Count only the stable solver and Boogie generation events for one preview."""
    raw = journal.read_bytes()
    seen = Counter()
    for line in raw[offset:].splitlines():
        event = json.loads(line)
        seen[(event["category"], event["step"])] += 1
    return len(raw), {
        "generated_function_chunks": seen["generator", "Boogie function obligations"],
        "solver_runs": seen["solver", "Boogie and Z3"],
    }


def reused_roles(check):
    """Map the proof engine's returned procedure identifiers back to obligation roles."""
    by_procedure = {check[role + "_procedure"]: role for role in ("body", "refinement")}
    by_procedure.update({
        record["procedure"]: side + "_domain"
        for side, record in check["domains"].items() if record.get("procedure")
    })
    return sorted(by_procedure[procedure] for procedure in check.get("reused_procedures", []))


def observe(cur, client, module, journal, offset, program, body, expected):
    """Submit one exact variant and independently read the compiler's timing journal."""
    work, authored = module["author"](client, body, program)
    result = client.call("verify_workspace", module["scope"](work))
    report = result["report"]["report"]
    check, = report["checks"]
    offset, actions = checked_events(journal, offset)
    assert report["status"] == expected, (program, body, result)
    assert check["body"] == ("verified" if expected == "VERIFIED" else "error"), check
    assert check["refinement"] == "verified", check
    assert work["identities"]["goal"] == cur["provided_contract"], work
    assert work["identities"]["f"] == cur["implementation"], work
    assert authored["row"]["canonical_body"] == cur["canonical_body"], authored
    assert report["boogie_source_sha256"] == cur["boogie_source_sha256"], report
    witnesses = check.get("body_counterexamples", [])
    if expected == "REJECTED":
        confirmed = [item for item in witnesses if item["status"] == "confirmed-source"]
        assert confirmed
        for item in confirmed:
            assert item["observed_outcome"]["value"] != module["value"](program, item["arguments"]["n"])
    roles = reused_roles(check)
    assert report.get("reused_obligations", 0) == len(roles)
    return offset, {
        "status": report["status"], "implementation": work["identities"]["f"],
        "contract": work["identities"]["goal"], "boogie_sha256": report["boogie_source_sha256"],
        "generation": result["cache_stats"]["generation"],
        "verdicts": result["cache_stats"]["verdicts"],
        "reused_roles": roles, "confirmed_counterexamples": sum(
            item["status"] == "confirmed-source" for item in witnesses), **actions,
    }


def run_case(binary, module, root, name, prior, z3):
    """Check cold, warm, invalid and tool-change positions in one shared cache."""
    structured, compact, fault = module["PROGRAMS"][name]
    canonical = prior["structured"]["canonical_body"]
    comment = compact.replace("{", "{/* spelling control */", 1)
    cases = [
        ("cold_structured", "structured", structured, (1, 1, 0)),
        ("verbatim", "roundtrip", canonical, (0, 0, 2)),
        ("new_compact", "compact", compact, (1, 0, 2)),
        ("new_comment", "comment", comment, (1, 0, 2)),
        ("repeat_comment", "comment", comment, (0, 0, 2)),
        ("changed_behavior", "mutation", fault, (1, 1, 0)),
        ("repeat_changed_behavior", "mutation", fault, (0, 1, 1)),
        ("restored_compact", "compact", compact, (0, 0, 2)),
        ("changed_tool_image", "compact", compact, (0, 1, 0)),
        ("repeat_changed_tool_image", "compact", compact, (0, 0, 2)),
    ]
    root.mkdir()
    wrapper = root / "z3-wrapper"
    script = f'#!/bin/sh\nexec {shlex.quote(str(z3))} "$@"\n'
    wrapper.write_text(script)
    wrapper.chmod(0o700)
    journal = root / "journal.jsonl"
    journal.touch()
    offset = 0
    observations = {}
    try:
        with patch.dict(os.environ, {"Z3": str(wrapper), "LLMLANG_TIMING_JOURNAL": str(journal)}):
            with module["server"](binary, root / "catalog") as client:
                for label, archived, body, counts in cases:
                    if label == "changed_tool_image":
                        wrapper.write_text(script + "# harmless executable image revision\n")
                    expected = prior[archived]["status"]
                    offset, row = observe(prior[archived], client, module, journal, offset, name, body, expected)
                    observed = row["generated_function_chunks"], row["solver_runs"], len(row["reused_roles"])
                    assert observed == counts, (name, label, observed, row)
                    assert row["verdicts"] == {"hits": int(counts[2] > 0), "misses": int(counts[2] == 0)}, row
                    expected_roles = {0: [], 1: ["refinement"],
                                      2: ["body", "refinement"]}[counts[2]]
                    assert row["reused_roles"] == expected_roles, row
                    observations[label] = row
    finally:
        module["shutdown_suite_daemons"]()
    return {"order": [entry[0] for entry in cases], "observations": observations}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "boogie", "z3"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    module = runpy.run_path(str(PROFILE / "run.py"))
    archive = json.loads(PRIOR.read_bytes())
    tools = {name: digest(getattr(args, name)) for name in ("server", "boogie", "z3")}
    assert tools == archive["tools_sha256"], tools
    with TemporaryDirectory(prefix="llmlang-verdict-cache-") as work:
        with patch.dict(os.environ, {"BOOGIE": str(args.boogie)}):
            results = {name: run_case(args.server, module, Path(work) / name, name, prior, args.z3)
                       for name, prior in archive["programs"].items()}
    source = [Path(__file__), PROFILE / "run.py", PRIOR,
              *(ROOT / "draft/src/server" / name for name in ("boogie_verify.rs", "boogie_lower.rs")),
              ROOT / "draft/build/server/tests/mcp_e2e.py"]
    print(json.dumps({"server_revision": SERVER, "python": platform.python_version(),
                      "language_version": archive["language_version"], "tools_sha256": tools,
                      "source_sha256": {str(path.relative_to(ROOT)): digest(path) for path in source},
                      "programs": results}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
