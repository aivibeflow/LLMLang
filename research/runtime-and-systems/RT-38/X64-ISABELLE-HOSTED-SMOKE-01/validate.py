"""Check optional workflow shape, shell syntax, and proof-result discrimination."""

import json
from pathlib import Path
import subprocess
import tempfile

import yaml

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
EXPECTED_ACTIONS = [
    "actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683",
    "actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02",
]


def workflow():
    revision = "4139b8bb9990b3cca1e070e4db15549f38045236"
    filename = ".github/workflows/rt38-isabelle-hosted-smoke.yml"
    original = subprocess.check_output(["git", "-C", ROOT, "show", f"{revision}:{filename}"])
    definition = yaml.load(original, Loader=yaml.BaseLoader)
    assert set(definition["on"]) == {"workflow_dispatch"}
    assert definition["permissions"] == {"contents": "read"}
    assert set(definition["jobs"]) == {"qualify-isabelle"}
    job = definition["jobs"]["qualify-isabelle"]
    assert job["runs-on"] == "ubuntu-24.04" and job["timeout-minutes"] == "25"
    assert "permissions" not in job
    steps = job["steps"]
    assert [step["uses"] for step in steps if "uses" in step] == EXPECTED_ACTIONS
    assert steps[0]["with"]["persist-credentials"] == "false"
    assert steps[1]["run"].split()[1] == str(HERE.relative_to(ROOT) / "host.sh")
    assert steps[2]["if"] == "always()"


def shell_and_inputs():
    for path in sorted(HERE.glob("*.sh")):
        subprocess.run(["bash", "-n", path], check=True)
    host = (HERE / "host.sh").read_text()
    proof = (HERE / "prove.sh").read_text()
    assert "sha256:9bd33b183c399327c5d554fc8cde27c29b5d2b20cdc6fe7a604caa3f951018fc" in host
    assert "sha256:56809f7a384ef4164595061efd2899665ec5a57ada526dd8b0813b25eda70d77" in host
    assert 'check_space "$docker_root" "$pull_free_bytes"' in host.split("docker pull")[0]
    assert "docker run --rm --pull=never --platform linux/amd64 --network none" in host
    assert "dst=/study,readonly" in host
    assert 'options -b -g "$option"' in proof
    assert "-o skip_proofs=false -o quick_and_dirty=false" in proof
    for arm in ("valid", "invalid"):
        session = f"LLMLang_Smoke_{arm.title()}"
        assert (HERE / arm / "ROOT").read_text() == f"session {session} = HOL +\n  theories {session}\n"
        theory = (HERE / arm / f"{session}.thy").read_text()
        assert theory.startswith(f"theory {session}\n  imports Main\nbegin\n")
        assert all(token not in theory for token in ("sorry", "oops", "axiomatization"))
    assert "lemma valid_smoke: True\n  by (rule TrueI)" in (HERE / "valid/LLMLang_Smoke_Valid.thy").read_text()
    assert "lemma deliberate_false: False\nproof -\nqed" in (HERE / "invalid/LLMLang_Smoke_Invalid.thy").read_text()


def diagnosis_cases():
    expected = (
        '*** Failed to finish proof (line 7 of "/study/invalid/LLMLang_Smoke_Invalid.thy"):' "\n"
        "*** goal (1 subgoal):\n"
        "***  1. False\n"
    )
    cases = {
        "expected_diagnostic": (1, expected, True),
        "accepted_false_theory": (0, expected, False),
        "interrupted_build": (130, expected, False),
        "missing_tool": (127, "isabelle: not found\n", False),
        "different_pending_goal": (1, expected.replace("1. False", "1. True"), False),
        "different_theory": (1, expected.replace("LLMLang_Smoke_Invalid.thy", "Other.thy"), False),
        "generic_build_failure": (1, "Unfinished session(s)\n", False),
    }
    with tempfile.TemporaryDirectory() as directory:
        incoming = Path(directory) / "transcript.txt"
        for status, transcript, expected_accepted in cases.values():
            incoming.write_text(transcript)
            actual = subprocess.run(
                ["bash", HERE / "require-invalid-proof.sh", str(status), incoming],
                check=False, capture_output=True,
            )
            assert (actual.returncode == 0) == expected_accepted
    return sorted(cases)


def low_space_prevents_pull():
    with tempfile.TemporaryDirectory() as scratch:
        scratch = Path(scratch)
        fake_root = scratch / "daemon-root"
        fake_root.mkdir()
        commands = {
            "uname": "echo x86_64",
            "df": "printf '%s\n' 'Avail' '8589934591'",
            "docker": '''case "$*" in
  "version "*) echo linux/amd64 ;;
  "context show") echo default ;;
  "context inspect "*) echo unix:///var/run/docker.sock ;;
  "info "*) printf '%s\n' "$RT38_TEST_DOCKER_ROOT" ;;
  *) printf '%s\n' "$*" >> "$RT38_TEST_UNEXPECTED_DOCKER"; exit 99 ;;
esac''',
        }
        for name, body in commands.items():
            command = scratch / name
            command.write_text(f"#!/bin/bash\n{body}\n")
            command.chmod(0o700)
        unexpected = scratch / "unexpected-docker.txt"
        env = {
            "PATH": f"{scratch}:/usr/bin:/bin",
            "RT38_TEST_DOCKER_ROOT": str(fake_root),
            "RT38_TEST_UNEXPECTED_DOCKER": str(unexpected),
        }
        result = subprocess.run(
            ["bash", HERE / "host.sh", scratch / "receipt"],
            env=env, capture_output=True, text=True, check=False,
        )
        assert result.returncode == 1 and not unexpected.exists()
        assert "available_bytes=8589934591 required_bytes=8589934592" in result.stdout
        assert "Cannot provision within the measured free space" in result.stdout


if __name__ == "__main__":
    workflow()
    shell_and_inputs()
    low_space_prevents_pull()
    print(json.dumps({
        "workflow_shape": "checked",
        "shell_syntax": "checked",
        "proof_fixture_shape": "checked",
        "synthetic_low_space_refused_before_pull": True,
        "synthetic_diagnosis_controls": diagnosis_cases(),
        "actual_hosted_prover_runs": 0,
    }, indent=2, sort_keys=True))
