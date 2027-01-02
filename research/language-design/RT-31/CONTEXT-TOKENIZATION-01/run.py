"""Measure pinned public context renderings with two exact released token vocabularies."""

import argparse
from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
from statistics import median
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TASKS = ROOT / "agent-test-tasks"
GENERATOR = TASKS / "assignment.py"
PINNED = ROOT / "research/toolchain-and-collaboration/RT-14/PINNED-CONTEXT-REPLAY-01"
PREFLIGHT = ROOT / "research/language-design/RT-01/PUBLIC-ASSIGNMENT-PREFLIGHT-01/evidence.json"
BASE = "89e7408da8397622cb5f0d7f86d18ab2b4c87632"
PROFILES = ("pretty_json", "compact_json", "literal_text")
ENCODINGS = ("cl100k_base", "o200k_base")
PACKAGES = {
    "js-tiktoken-1.0.21.tgz": "3b1f24b185565ca9a8d8f51466dfc4f99d67f1f05bc009258710ddb7a8d810fa",
    "base64-js-1.5.1.tgz": "b1b7a945b52685269083425216d6597e33d97bf21699d656e92fdb3eb5210a85",
}


def fingerprint(data):
    """Identify exact UTF-8 or binary artifact bytes."""
    return sha256(data).hexdigest()


def file_id(path):
    """Identify the checked-in input or a tokenizer's installed source."""
    return fingerprint(path.read_bytes())


def git(*args):
    """Read immutable project inputs from the exact repository revision."""
    return subprocess.check_output(("git", "-C", str(ROOT), *args), timeout=40)


def fact(role, origin, text):
    """Package an exact text value together with its role and immutable origin."""
    return {"role": role, "origin": origin, "sha256": fingerprint(text.encode()), "text": text}


def public_packets():
    """Use only the maintained public exporter and frozen public project inputs."""
    api = runpy.run_path(str(GENERATOR))
    receipt = json.loads(PREFLIGHT.read_text())
    for assignment, record in sorted(receipt["records"].items()):
        path = ROOT / record["source"]
        assert file_id(path) == record["source_sha256"]
        assert git("show", f"{BASE}:{record['source']}") == path.read_bytes()
        for release in record["rendered_releases"]:
            stage = release["release"]
            rendered = api["brief"](assignment, stage, inline=True)
            assert fingerprint(rendered.encode()) == release["public_brief_sha256"]
            brief = api["brief"](assignment, stage, inline=False)
            assert brief.startswith(f"# {assignment}.") and "Independent check." not in brief
            packet_id = assignment if stage is None else f"{assignment}-release-{stage}"
            facts = [fact("brief", f"{BASE}:{record['source']}", brief)]
            if assignment >= "T56":
                project, _ = api["project"](assignment)
                project_path = f"agent-test-tasks/examples/projects/{project}"
                payload = git("show", f"{BASE}:{project_path}")
                assert fingerprint(payload) == record["frozen_role"]["project_sha256"]
                facts.append(fact("frozen_project", f"{BASE}:{project_path}", payload.decode()))
            yield packet_id, "public_packet", "released", facts, {item["role"] for item in facts}


def context_packets():
    """Reuse the pinned fact roster, keeping missing required facts separate from coverage."""
    config = json.loads((PINNED / "tasks.json").read_text())
    receipts = json.loads((PINNED / "evidence.json").read_text())
    for task_name, facts in sorted(config["tasks"].items()):
        for revision_index, revision in enumerate(config["snapshots"], 1):
            archive = receipts["tasks"][task_name][revision]
            case = archive["cases"]["missing"]
            assert case["status"] == "unavailable" and case["retry"] == "ready"
            available = {}
            for key in ("contract", "test", "note"):
                file, start = facts[key]
                raw = git("show", f"{revision}:{file}")
                (number, line), = [(number, line) for number, line in enumerate(raw.decode().splitlines(), 1)
                                   if line.startswith(start)]
                item = fact(key, f"{revision}:{file}#L{number}", line)
                prior = archive["sources"][key]
                assert prior["reference"] == {"source": item["origin"], "sha256": item["sha256"]}
                assert prior["blob_sha256"] == fingerprint(raw)
                available[key] = item
            for view, roles in (("full", ("contract", "test", "note")), ("mandatory", ("contract", "test")),
                                ("incomplete", ("contract",)), ("recovered", ("contract", "test"))):
                yield (f"{task_name}-r{revision_index}", "pinned_context", view, [available[k] for k in roles],
                       {"contract", "test"})


def literal_text(data):
    """Frame identical metadata and raw UTF-8 fact text without JSON string escaping."""
    header = {key: data[key] for key in ("packet", "scope")}
    header["count"] = len(data["facts"])
    chunks = [json.dumps(header, ensure_ascii=False, separators=(",", ":")).encode()]
    for entry in data["facts"]:
        body = entry["text"].encode()
        meta = {key: entry[key] for key in ("role", "origin", "sha256")}
        meta["length"] = len(body)
        chunks.extend((json.dumps(meta, ensure_ascii=False, separators=(",", ":")).encode(), body))
    return b"\n".join(chunks) + b"\n"


def decode_literal(source):
    """Read only declared UTF-8 field lengths and require exact end-of-packet."""
    header, remaining = source.split(b"\n", 1)
    out = json.loads(header)
    decoded = []
    for _ in range(out.pop("count")):
        meta, remaining = remaining.split(b"\n", 1)
        entry = json.loads(meta)
        end = entry.pop("length")
        assert remaining[end:end + 1] == b"\n" and end >= 0
        entry["text"] = remaining[:end].decode()
        remaining = remaining[end + 1:]
        decoded.append(entry)
    assert not remaining
    out["facts"] = decoded
    return out


def render(data, profile):
    """Encode the same packet through one profile and verify every recovered field."""
    if profile == "literal_text":
        raw = literal_text(data)
        recovered = decode_literal(raw)
    else:
        options = {"indent": 2} if profile == "pretty_json" else {"separators": (",", ":")}
        raw = (json.dumps(data, ensure_ascii=False, **options) + "\n").encode()
        recovered = json.loads(raw)
    assert recovered == data and all(fingerprint(f["text"].encode()) == f["sha256"] for f in recovered["facts"])
    return raw


def token_measure(tool, texts):
    """Call the exact local tokenizer route and require complete counts."""
    measured = subprocess.check_output(["node", HERE / "tokenize.cjs", tool], input=json.dumps(texts).encode(),
                                       timeout=120)
    sizes = json.loads(measured)
    assert len(sizes) == len(texts) and all(len(row) == len(ENCODINGS) for row in sizes)
    return sizes


def group_stats(rows):
    """Report the median, bounds and paired byte/token order reversals."""
    groups = defaultdict(list)
    for row in rows:
        groups[row["family"], row["scope"]].append(row)
    result = {}
    for (family, scope), cases in sorted(groups.items()):
        for encoding in ENCODINGS:
            cells = {}
            for profile in PROFILES:
                sizes = [case["profiles"][profile]["tokens"][encoding] for case in cases]
                cells[profile] = {"median": median(sizes), "min": min(sizes), "max": max(sizes)}
            changes = 0
            deltas = []
            for case in cases:
                compact, literal = (case["profiles"][p] for p in ("compact_json", "literal_text"))
                delta = literal["tokens"][encoding] - compact["tokens"][encoding]
                deltas.append(delta)
                changes += (literal["bytes"] - compact["bytes"]) * delta < 0
            result[f"{family}/{scope}/{encoding}"] = {"samples": len(cases), "token_counts": cells,
                "literal_minus_compact": {"min": min(deltas), "median": median(deltas), "max": max(deltas)},
                "compact_vs_literal_reversals": changes}
    return result


def main():
    """Measure all public packets and the full, bounded, incomplete and repaired views."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tool", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    package_digests = {name: file_id(args.tool / name) for name in PACKAGES}
    assert package_digests == PACKAGES
    installed = args.tool / "node_modules"
    dist = installed / "js-tiktoken/dist"
    tokenizer_sources = {f.name: file_id(f) for f in (
        dist / "index.cjs", dist / "lite.cjs", *(dist / f"ranks/{name}.cjs" for name in ENCODINGS),
        installed / "base64-js/index.js",
    )}
    rows, strings, measurements = [], [], []
    for packet, family, scope, facts, mandatory in (*public_packets(), *context_packets()):
        msg = {"packet": packet, "scope": scope, "facts": facts}
        exact = mandatory <= {row["role"] for row in facts}
        assert exact == (scope != "incomplete")
        profiles = {}
        for key in PROFILES:
            raw = render(msg, key)
            record = {"bytes": len(raw), "sha256": fingerprint(raw)}
            profiles[key] = record
            strings.append(raw.decode())
            measurements.append(record)
        rows.append({"packet": packet, "family": family, "scope": scope, "required_covered": exact, "required_roles": sorted(mandatory),
                     "facts": [{key: row[key] for key in ("role", "origin", "sha256")} for row in facts],
                     "profiles": profiles})
    assert len(rows) == 89 and len(strings) == 267
    for row, distribution in zip(measurements, token_measure(args.tool, strings), strict=True):
        row["tokens"] = dict(zip(ENCODINGS, distribution, strict=True))
    print(json.dumps({"baseline": BASE, "python": platform.python_version(),
                      "node": subprocess.check_output(["node", "--version"], text=True).strip(),
                      "packages_sha256": package_digests, "tokenizer_files_sha256": tokenizer_sources,
                      "source_sha256": {str(p.relative_to(ROOT)): file_id(p) for p in (Path(__file__),
                          HERE / "tokenize.cjs", GENERATOR, PREFLIGHT, PINNED / "tasks.json", PINNED / "evidence.json")},
                      "summary": group_stats(rows), "packets": rows}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
