"""Compare exact wording overlap in the pinned research Markdown corpus."""

from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

PIN = "b2ed6c43ba1d05d4b1d54ff73d56834a4c3b2e00"
FENCE = re.compile(r"^ {0,3}(```+|~~~+)[^\n]*\n.*?^ {0,3}\1[ \t]*$", re.M | re.S)
LINK = re.compile(r"\[([^\]\n]*)\]\([^\s)]+\)")
WORD = re.compile(r"\w+")
WIDTH = 5
LENGTH = 100
PROTOTYPE = "research/PROTOTYPES/DEPENDENCY-GRAPH-01/"


def normalize(text):
    """Retain visible words outside recognized fenced blocks and normal inline URL destinations."""
    prose = FENCE.sub(lambda match: "\n" * match[0].count("\n"), text)
    return LINK.sub(r"\1", prose).casefold()


def phrases(words):
    """Return exact distinct strings of consecutive word tokens."""
    return set(map(" ".join, zip(*(words[offset:] for offset in range(WIDTH)))))


def inventory():
    """Stream the immutable archive and index exact first-party Markdown and MDX documents."""
    archive = subprocess.Popen(["git", "archive", PIN, "research"], stdout=subprocess.PIPE)
    indexed, excluded = {}, []
    with archive, tarfile.open(fileobj=archive.stdout, mode="r|") as stream:
        for entry in stream:
            if not entry.isfile() or not entry.name.endswith((".md", ".mdx")):
                continue
            if entry.name.startswith("research/references/snapshots/"):
                excluded.append(entry.name)
                continue
            raw = stream.extractfile(entry).read()
            words = WORD.findall(normalize(raw.decode()))
            indexed[entry.name] = {"sha256": sha256(raw).hexdigest(), "phrases": phrases(words), "words": len(words)}
        assert archive.wait() == 0
    return indexed, sorted(excluded)


def examples(path, common):
    """Bind reproducible source lines for shared phrases within a candidate document."""
    raw = subprocess.check_output(["git", "show", f"{PIN}:{path}"])
    flat = normalize(raw.decode())
    words = [(token[0], flat.count("\n", 0, token.start()) + 1) for token in WORD.finditer(flat)]
    spans = []
    for offset in range(len(words) - WIDTH + 1):
        snippet = " ".join(word for word, _ in words[offset:offset + WIDTH])
        if snippet in common:
            spans.append((offset, words[offset][1], words[offset + WIDTH - 1][1]))
    runs = []
    for offset, first, last in spans:
        if runs and runs[-1][1] + 1 == offset:
            runs[-1][1] = offset
            runs[-1][3] = last
        else:
            runs.append([offset, offset, first, last])
    return [{"lines": [first, last], "words": end - start + WIDTH,
             "excerpt": " ".join(word for word, _ in words[start:start + min(12, end - start + WIDTH)])}
            for start, end, first, last in sorted(runs, key=lambda row: (row[0] - row[1], row[0]))[:3]]


def replay_prototypes():
    """Run the two existing suites against separately extracted exact source and test files."""
    results = {}
    with TemporaryDirectory(prefix="llmlang-overlap-prototypes-") as directory:
        root = Path(directory)
        for study in ("dependency_discovery", "counterfactual_analysis"):
            names = (f"src/{study}.py", f"tests/test_{study}.py")
            sources = {}
            for name in names:
                path = PROTOTYPE + name
                raw = subprocess.check_output(["git", "show", f"{PIN}:{path}"])
                local = root / name
                local.parent.mkdir(exist_ok=True)
                local.write_bytes(raw)
                sources[path] = sha256(raw).hexdigest()
            output = subprocess.run([sys.executable, "-B", "-m", "unittest", "discover", "-s", "tests",
                                     "-p", f"test_{study}.py", "-v"], cwd=root,
                                    text=True, capture_output=True, check=True, timeout=30)
            assert not output.stdout and output.stderr.rstrip().endswith("\nOK")
            names = re.findall(r"^(test_.+?) \.\.\. ok$", output.stderr, re.M)
            count, = re.findall(r"^Ran (\d+) tests in ", output.stderr, re.M)
            assert len(names) == int(count)
            results[study] = {"sources_sha256": sources, "passed": names, "exit_status": output.returncode}
    return results


def main():
    """Apply both declared screens to every eligible pair and preserve the full flagged cohort."""
    indexed, excluded = inventory()
    eligible = {path: row for path, row in indexed.items() if len(row["phrases"]) >= LENGTH}
    candidates = []
    strict = pairs = 0
    for (left, left_data), (right, right_data) in combinations(sorted(eligible.items()), 2):
        first, second = left_data["phrases"], right_data["phrases"]
        common = first & second
        small = min(len(first), len(second))
        shared = len(common)
        pairs += 1
        if shared >= 80 and shared * 3 >= small:
            strict += 1
        if shared >= 30 and shared * 10 >= small:
            candidates.append({"left": left, "right": right, "shared": shared, "smaller_length": small,
                               "union": len(first) + len(second) - shared,
                               "left_spans": examples(left, common), "right_spans": examples(right, common)})
    candidates.sort(key=lambda row: (-row["shared"] / row["smaller_length"], row["left"], row["right"]))
    print(json.dumps({
        "pin": PIN, "python": platform.python_version(),
        "git": subprocess.check_output(["git", "--version"], text=True).strip(),
        "parameters": {"words_per_phrase": WIDTH, "minimum_distinct_phrases": LENGTH,
                       "strict": {"minimum_shared": 80, "fraction_of_smaller": "1/3"},
                       "exploratory": {"minimum_shared": 30, "fraction_of_smaller": "1/10"}},
        "compared_pairs": pairs, "strict_pairs": strict, "exploratory_pairs": candidates,
        "prototype_replays": replay_prototypes(),
        "excluded_snapshots": excluded, "minimum_length_exclusions": sorted(indexed.keys() - eligible.keys()),
        "documents": {path: {"sha256": row["sha256"], "words": row["words"],
                             "distinct_phrases": len(row["phrases"])} for path, row in indexed.items()},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
