#!/usr/bin/env python3
"""Replay two current research reports and a numeric control for a proposal."""

import csv
import json
from math import isqrt
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
HELPER = "research/formal-verification/RT-08/RT-08-HELPER-COVERAGE.md"
CUTOFF = "research/semantic-representation/RT-35/RT-35-RETRIEVAL-CUTOFF.md"
WEB = "research/compiler-and-translation/RT-13/RT-13-LLMLANG-WEB-DEPLOYMENT-AND-BROWSER-JS.md"


def git(*cmd):
    return subprocess.check_output(["git", *cmd], text=True).strip()


def fence(text, language):
    block, = re.findall(rf"(?ms)^\x60{{3}}{language}\n(.+?)^\x60{{3}}$", text)
    return block


def execute(root, command):
    return subprocess.check_output(command, cwd=root, text=True,
                                   env={**os.environ, "PATH": str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"],
                                        "PYTHONHASHSEED": "1",
                                        "PYTHONOPTIMIZE": "0"})


def multiplicity(gross):
    if gross == 0:
        return 20
    factors = set()
    for small in range(1, isqrt(gross) + 1):
        large, remainder = divmod(gross, small)
        if remainder == 0:
            factors.update((small, large))
    return sum(1 for quantity in factors if quantity <= 20 and gross // quantity <= 2000)


def helper(root):
    text = (root / HELPER).read_text()
    data = execute(root, ["sh", "-c", fence(text, "sh")])
    assert data == fence(text, "csv")
    counts = [multiplicity(gross) for gross in range(40001)]
    rows = [{key: int(value) for key, value in row.items()}
            for row in csv.DictReader(data.splitlines())]
    for row in rows:
        window = counts[row["first_cent"]:row["last_cent"] + 1]
        assert (sum(window), sum(count > 0 for count in window), window.count(0)) == (
            row["quotes"], row["reachable"], row["missing"]
        )
    assert counts[2998:3001] == [1, 0, 10]
    return rows


def cutoff(root):
    text = (root / CUTOFF).read_text()
    script = fence(text, "sh")
    original = 'assert raw == Path("evidence.json").read_bytes()'
    assert script.count(original) == 1
    adjusted = (
        'archive = json.loads(Path("evidence.json").read_bytes())\n'
        'runtime = json.loads(raw)\n'
        'versions = {"archived": archive.pop("python"), "fresh": runtime.pop("python")}\n'
        'assert runtime == archive\n'
        'print(json.dumps(versions, sort_keys=True))'
    )
    output = execute(root, ["sh", "-c", script.replace(original, adjusted)])
    versions, output = output.split("\n", 1)
    table, payload = output.split("\n{", 1)
    steps = json.loads("{" + payload)
    assert steps == json.loads(fence(text, "json"))
    return {"python_metadata": json.loads(versions), "rendered_rows": table.splitlines(),
            "counts_by_cutoff": steps,
            "context_channel_cutoff_checks": 36 * 5 * 48}


def web(root):
    source = """
const assert = require("node:assert/strict");
const input = 9007199254740993n;
const rounded = JSON.parse('{"id":9007199254740993}').id;
const encoded = JSON.stringify({id: input.toString(10)});
const decoded = BigInt(JSON.parse(encoded).id);
assert.equal(BigInt(rounded), input - 1n);
assert.equal(decoded, input);
console.log(JSON.stringify({input: input.toString(), rounded: rounded.toString(),
                            encoded, decoded: decoded.toString()}));
"""
    return json.loads(execute(root, ["node", "-e", source]))


def main():
    # The RT-35 report invokes Git to verify its own source pin. A shared
    # temporary clone supplies history without using pending worktree changes.
    with TemporaryDirectory(prefix="rt00-claim-delta-") as directory:
        root = Path(directory) / "source"
        subprocess.run(["git", "clone", "--quiet", "--shared", "--no-checkout",
                        git("rev-parse", "--show-toplevel"), str(root)], check=True)
        subprocess.run(["git", "-C", str(root), "checkout", "--quiet", "--detach", BASELINE],
                       check=True)
        findings = {
            "baseline": BASELINE,
            "sources": {path: git("rev-parse", f"{BASELINE}:{path}")
                        for path in (HELPER, CUTOFF, WEB)},
            "helper_coverage": helper(root),
            "retrieval_cutoff": cutoff(root),
            "web_numeric_control": web(root),
        }
    print(json.dumps(findings, indent=2))


if __name__ == "__main__":
    main()
