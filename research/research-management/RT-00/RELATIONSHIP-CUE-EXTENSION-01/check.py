"""Compare additional relationship cues against exact controls and a fixed review sample."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy

HERE = Path(__file__).resolve().parent
PIN = "d9be1d9efdd319dc4a37b3b58302f1619de5b403"
WRAPPER = HERE.parent / "RELATIONSHIP-DELTA-01/run.py"
CONTROLS = HERE.parent / "RELATIONSHIP-CONTINUATION-01/evidence.json"
SEED = "llmlang-relationship-cue-sample-01"
PATTERNS = {
    "followup": r"follow[- ]up|\bextends\b",
    "history": r"\bearlier\b|\bprevious\b",
    "study": r"\badditional\b|\breplay\b",
}


def read_json(path):
    """Load the reviewed choices and known controls by repository location."""
    return json.loads(path.read_bytes())


def rank(paths):
    """Choose the eight reviewed pairs in each marginal candidate set reproducibly."""
    return sha256((SEED + "\0" + "\0".join(paths)).encode()).hexdigest()


def main():
    """Hold the screen fixed except for the cue expression and preserve exact sampled positions."""
    wrapper = runpy.run_path(str(WRAPPER))
    screen, key = wrapper["screen"], wrapper["key"]
    module = screen.__globals__["audit"]
    manual = read_json(HERE / "review.json")
    controls = {tuple(sorted((row["source"], row["target"]))) for row in read_json(CONTROLS)["missed_controls"]}
    assert len(controls) == 4
    earlier = screen(PIN)
    previous = {key(row): row for row in earlier["candidates"]}
    assert len(previous) == 788 and not controls.intersection(previous)
    pattern = module.CUE.pattern
    results = {}
    for name, expression in PATTERNS.items():
        pattern += "|" + expression
        module.CUE = re.compile(pattern, re.I)
        report = screen(PIN)
        current = {key(row): row for row in report["candidates"]}
        assert previous.keys() <= current.keys()
        added = current.keys() - previous.keys()
        sample = sorted(added, key=rank)[:8]
        assert len(sample) == len(manual[name])
        reviewed = []
        for paths, item in zip(sample, manual[name], strict=True):
            assert paths == tuple(item["paths"])
            reviewed.append(item | {"cues": current[paths]["sources"],
                                    "blobs": [report["source_blobs"][path] for path in paths]})
        results[name] = {
            "count": len(current), "added": len(added), "recovered_controls": sorted(current.keys() & controls),
            "sample": reviewed, "sample_counts": Counter(row["disposition"] for row in reviewed),
            "historical_controls": report["known_controls"],
        }
        previous = current
    assert [(item["count"], item["added"], len(item["recovered_controls"])) for item in results.values()] == [
        (1031, 243, 3), (1278, 247, 4), (1757, 479, 4),
    ]
    print(json.dumps({"pin": PIN, "documents": earlier["research_markdown"], "base_candidates": 788,
                      "sample_seed": SEED, "patterns": PATTERNS, "results": results},
                     indent=2, sort_keys=True, ensure_ascii=False))


if __name__ == "__main__":
    main()
