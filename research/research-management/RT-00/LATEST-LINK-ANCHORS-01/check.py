"""Replay the current corpus link audit before and after two exact fragment repairs."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import tarfile
from tempfile import TemporaryDirectory
from urllib.parse import unquote

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "b7399a9f85fcb7378280ee67e04304bffec51612"
FIXES = {
    "PLAN.md": ("draft/build/server/README.md#hosted-c-imports-from-static-archives",
                "draft/build/server/README.md#hosted-c-imports"),
    "research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-133-GENERATED-RUST-OWNED-RESULTS.md": (
        "../../../draft/adr/016-compiler-bootstrap.md#validation-required-before-acceptance",
        "../../../draft/adr/016-compiler-bootstrap.md#implementation-validation"),
}
SCALARS = ("total", "unique", "successful", "errors", "excludes", "unknown", "unsupported", "timeouts")


def exact_tree(destination, pin=PIN):
    """Extract the pinned evidence and its actual link targets outside the working tree."""
    args = ["git", "-C", ROOT, "archive", "--format=tar", pin]
    with subprocess.Popen(args, stdout=subprocess.PIPE) as archive:
        with tarfile.open(fileobj=archive.stdout, mode="r|") as files:
            files.extractall(destination, filter="data")
        assert archive.wait() == 0


def scan(lychee, root, output):
    """Run the existing offline link/anchor audit over research and the root plan/result pages."""
    command = [lychee, "--offline", "--include-fragments", "--root-dir", root, "--no-progress", "--format", "json",
               "--output", output, "research/**/*.md", "research/**/*.mdx", "PLAN.md", "RESEARCH.md"]
    result = subprocess.run(command, cwd=root, text=True, capture_output=True, timeout=90)
    assert result.returncode == 2 and not result.stderr, result
    report = json.loads(output.read_bytes())
    errors = []
    for origin, entries in report["error_map"].items():
        for entry in entries:
            link = entry["url"]
            assert link.startswith("file://")
            path = unquote(link.removeprefix("file://"))
            target = path.removeprefix(str(root) + "/")
            assert not target.startswith("/"), target
            errors.append({"origin": origin.removeprefix(str(root) + "/"), "target": target,
                           "class": entry["status"]["text"], "span": entry.get("span")})
    errors.sort(key=lambda row: (row["origin"], row["target"], json.dumps(row["span"], sort_keys=True)))
    assert len(errors) == report["errors"]
    return {"counts": {key: report[key] for key in SCALARS}, "exit": result.returncode, "errors": errors}


def checkpoint(lychee, version, pin):
    """Validate that a later tree preserves the same third-party failures and has no authored errors."""
    stored = json.loads((HERE / "evidence.json").read_bytes())
    with TemporaryDirectory(prefix="llmlang-link-checkpoint-") as directory:
        work = Path(directory)
        checkout = work / "tree"
        checkout.mkdir()
        exact_tree(checkout, pin)
        observed = scan(lychee, checkout, work / "scan.json")
        documents = sum(path.is_file() and path.suffix in {".md", ".mdx"} for path in (checkout / "research").rglob("*"))
    assert observed["errors"] == stored["retained_snapshot_errors"]
    return {"pin": pin, "lychee": version, "binary_sha256": sha256(lychee.read_bytes()).hexdigest(),
            "research_documents": documents, "root_documents": ["PLAN.md", "RESEARCH.md"], "counts": observed["counts"],
            "exit": observed["exit"], "first_party_errors": 0,
            "retained_snapshot_errors": observed["errors"]}


def main():
    """Check exact published sources and attribute every unresolved occurrence to its retained origin."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lychee", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--checkpoint")
    args = parser.parse_args()
    version = subprocess.check_output([args.lychee, "--version"], text=True).strip()
    assert version == "lychee 0.24.2"
    if args.checkpoint:
        pin = subprocess.check_output(["git", "-C", ROOT, "rev-parse", "--verify", f"{args.checkpoint}^{{commit}}"], text=True).strip()
        print(json.dumps(checkpoint(args.lychee, version, pin), indent=2, sort_keys=True))
        return
    with TemporaryDirectory(prefix="llmlang-link-anchors-") as directory:
        work = Path(directory)
        checkout = work / "baseline"
        checkout.mkdir()
        exact_tree(checkout)
        baseline = scan(args.lychee, checkout, work / "before.json")
        documents = sum(path.is_file() and path.suffix in {".md", ".mdx"} for path in (checkout / "research").rglob("*"))
        for path, (old, new) in FIXES.items():
            file = checkout / path
            text = file.read_text()
            assert text.count(f"({old})") == 1
            live = (ROOT / path).read_text()
            assert f"({new})" in live and f"({old})" not in live
            file.write_text(text.replace(f"({old})", f"({new})"))
        repaired = scan(args.lychee, checkout, work / "repaired.json")
    archive_prefix = "research/references/snapshots/"
    retained = [error for error in baseline["errors"] if error["origin"].startswith(archive_prefix)]
    fixed = [error for error in baseline["errors"] if not error["origin"].startswith(archive_prefix)]
    assert Counter(row["origin"] for row in fixed) == Counter(FIXES.keys())
    assert {row["class"] for row in fixed} == {"Cannot find fragment"}
    assert repaired["errors"] == retained and len(retained) == 82
    print(json.dumps({"pin": PIN, "lychee": version, "binary_sha256": sha256(args.lychee.read_bytes()).hexdigest(),
                      "research_documents": documents, "baseline_counts": baseline["counts"],
                      "repaired_counts": repaired["counts"], "exit": repaired["exit"], "fixed": fixed,
                      "retained_snapshot_errors": retained, "fragment_replacements": FIXES},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
