"""Replay the pinned UCM transcripts and check identities against the source cases."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
UCM_SHA = "b47fb2c268929590fabbc0b33f799f441b61ff4d2da672218a2e73ff8a2203c5"
STAGES = ("base", "rename", "reauthor", "replace_provider", "edit_component")


def digest(path):
    """Return the SHA-256 of an executable or evidence input."""
    return sha256(path.read_bytes()).hexdigest()


def execute(ucm, scratch, name, expected_exit):
    """Run one case from an empty codebase with scratch-scoped UCM state."""
    source = scratch / f"{name}.md"
    shutil.copyfile(HERE / source.name, source)
    env = {
        **os.environ,
        **{f"XDG_{kind}_HOME": str(scratch / kind.lower()) for kind in ("DATA", "CACHE", "CONFIG")},
    }
    result = subprocess.run([ucm, "--jit", "off", "transcript", source], cwd=scratch,
                            env=env, capture_output=True, text=True, timeout=60, check=False)
    assert result.returncode == expected_exit, (name, result.returncode, result.stdout, result.stderr)
    return scratch.joinpath(f"{name}.output.md").read_text(encoding="utf-8")


def inspect(output):
    """Recover exact term references, dependency witnesses and watched values."""
    terms = re.findall(r"  1\. -- (#\w+(?:\.\d+)?)\n     (\w+) :", output)
    assert len(terms) == len(STAGES) * 4, terms
    stages = {}
    for index, stage in enumerate(STAGES):
        identities = {name: term for term, name in terms[index * 4 : (index + 1) * 4]}
        assert len(identities) == 4
        roles = ("choose", "left" if stage == "base" else "renamed", "even" if stage == "base" else "tick", "odd")
        stages[stage] = dict(zip(("caller", "provider", "first_member", "second_member"),
                                 (identities[name] for name in roles), strict=True))
    base, rename, reauthor, replace, edit = stages.values()
    assert base == rename == reauthor
    assert base["caller"] != replace["caller"] and base["provider"] != replace["provider"]
    for role in ("first_member", "second_member"):
        assert base[role] == replace[role] and edit[role] != replace[role]
    for role in ("caller", "provider"):
        assert replace[role] == edit[role]
    for row in stages.values():
        first, second = row["first_member"], row["second_member"]
        assert first != second and first.split(".")[0] == second.split(".")[0]

    dependencies = re.findall(r"Dependents of: (\w+)\n\n    Terms:\n\n    1\. (\w+)", output)
    assert dependencies == [("left", "choose"), ("renamed", "choose"), ("renamed", "choose")]

    def parity(name, n, first_step):
        """Evaluate the two source equations over natural numbers."""
        while n:
            step = first_step if name == "first" else 1
            name = "second" if name == "first" else "first"
            n = max(n - step, 0)
        return name == "first"

    expected = [(left, 7, parity("first", 2, step), parity("second", 2, step))
                for left, step in ((3, 1), (4, 1), (4, 2))]
    tuples = re.findall(r"^ +\((\d+), (\d+), (true|false), (true|false)\)$", output, re.MULTILINE)
    observed = [(int(a), int(b), c == "true", d == "true") for a, b, c, d in tuples]
    assert observed == expected, observed
    return {"term_references": stages, "dependents": dependencies, "observed_values": observed}


def main():
    """Verify the binary identity and emit the checked observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ucm", type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    assert digest(args.ucm) == UCM_SHA, "Use the pinned UCM release binary"
    version = subprocess.check_output([args.ucm, "version"], text=True).strip()
    with TemporaryDirectory(prefix="llmlang-ucm-") as directory:
        scratch = Path(directory)
        good = execute(args.ucm, scratch, "identity", 0)
        rejected = execute(args.ucm, scratch, "symmetric", 1)
    diagnostic = 'The following cyclic definition sets could not be completely ordered:\n  * User "odd", User "tick"'
    assert diagnostic in rejected and "Bug reference: E253299" in rejected
    print(json.dumps({
        "ucm_version": version, "ucm_sha256": UCM_SHA,
        "python": os.sys.version.split()[0],
        "inputs_sha256": {name: digest(HERE / name) for name in ("identity.md", "symmetric.md", "run.py")},
        "observations": inspect(good),
        "symmetric_control": {"exit": 1, "diagnostic": diagnostic, "bug_reference": "E253299"},
    }, indent=2))


if __name__ == "__main__":
    main()
