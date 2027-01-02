"""Independently project the scoped preflight comparison from its observed records."""

from hashlib import sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
QUICK = {"AINVS_QUICK_AND_DIRTY", "REFINE_QUICK_AND_DIRTY", "CREFINE_QUICK_AND_DIRTY"}
DIRECT = {"SKIP_REFINE_PROOFS", "SORRY_BITFIELD_PROOFS"}


def main():
    """Recompute a comparison table without importing the launcher observer."""
    report = json.loads((HERE / "evidence.json").read_text())
    assert report["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert report["checker_sha256"] == sha256((HERE / "check.py").read_bytes()).hexdigest()
    assert report["host_machine"] == "x86_64" and report["isabelle_sessions_executed"] == 0
    expected = {
        "host-default": ("ARM", "imx6", set(), ""),
        "explicit-x64-clean": ("X64", "pc99", set(), ""),
        "x64-empty-direct": ("X64", "pc99", set(), ""),
        "x64-empty-quick": ("X64", "pc99", QUICK, ""),
        "x64-zero-quick": ("X64", "pc99", QUICK, ""),
        "x64-zero-direct": ("X64", "pc99", DIRECT, "-DSORRY_BITFIELD_PROOFS=0"),
    }
    summary = {}
    tests = []
    unavailable_preference_queries = 0
    for label, row in report["checks"].items():
        architecture, platform, eligible, cmake_argument = expected[label]
        env = row["launcher"]["child_environment"]
        argv = row["launcher"]["arguments"]
        assert argv[-5:] == ["-L", "ASpec", "ExecSpec", "Refine", "CRefine"]
        assert env["L4V_ARCH"] == architecture and row["make"]["platform"] == platform
        assert row["make"]["preset"] == f"seL4/configs/{architecture}_verified.cmake"
        assert all(flag in env and len(env[flag]) for flag in eligible)
        assert set(row["eligible_flagged_groups"]) == eligible
        assert row["make"]["kernel_cmake_extra_options"] == cmake_argument
        for command in row["make"]["printed_proof_commands"]:
            assert " -o skip_proofs=false -o quick_and_dirty=false " in command
        assert row["launcher"]["proof_engines_or_make_invoked_by_selector"] == 0
        assert row["launcher"]["preference_probe"]["exec_failure"] == "ENOENT"
        unavailable_preference_queries += 1
        tests.append(set(row["launcher"]["selected_tests"]))
        summary[label] = {"architecture": architecture, "platform": platform,
                          "flagged_group_count": len(eligible), "cmake_argument": cmake_argument}
    assert set(summary) == set(expected) and len(tests) == 6
    assert all(row == tests[0] and len(row) == 16 for row in tests)
    assert len(report["source_conditions"]["groups"]) == 8
    print(json.dumps({"cases": summary, "identical_selected_test_names": 16,
                      "unavailable_preference_queries": unavailable_preference_queries,
                      "source_proof_conditions": 8, "checked_sessions": 0}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
