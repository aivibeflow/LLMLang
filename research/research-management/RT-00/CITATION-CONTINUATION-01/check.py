"""Reconstruct the added citation set and bind replacement source URLs to Git blobs."""

import argparse
import base64
from collections import Counter
import contextlib
from hashlib import sha1, sha256
import io
import json
from pathlib import Path
import runpy
import subprocess
from urllib.parse import quote, unquote, urlsplit

HERE = Path(__file__).resolve().parent
PAST = HERE.parent / "CORPUS-CITATION-REACHABILITY-01"
PIN = "3b05328c8a0157028a78e123fb681674af010fce"
BASE_URL = "https://github.com/"
REPLACEMENTS = {
    "leanprover/lean4/blob/611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9/src/lean/Lean/Elab/Tactic/BVDecide.lean":
        "leanprover/lean4/blob/611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9/src/Lean/Elab/Tactic/BVDecide.lean",
    "seL4/verification-manifest/blob/master/17.0.0.xml":
        "seL4/verification-manifest/blob/769124de60692b1ad9f52596a1db439f4fccd8f6/17.0.0.xml",
    "ziglang/zig/blob/master/lib/std/fs/Dir.zig":
        "ziglang/zig/blob/e4cbd752c8c05f131051f8c873cff7823177d7d3/lib/std/fs/Dir.zig",
    "ziglang/zig/blob/master/lib/std/posix.zig":
        "ziglang/zig/blob/e4cbd752c8c05f131051f8c873cff7823177d7d3/lib/std/posix.zig",
}


def byte_digest(blob):
    """Identify the exact response or catalog payload."""
    return sha256(blob).hexdigest()


def latest():
    """Run the original Markdown citation parser on the new immutable branch pin."""
    module = runpy.run_path(str(PAST / "catalog.py"))
    entry = module["main"]
    entry.__globals__["BASELINE"] = PIN
    with contextlib.redirect_stdout(io.StringIO()) as stream:
        entry()
    return json.loads(stream.getvalue())


def archive_responses(path, payload, urls):
    """Check that a fresh network observation ledger refers to the same catalog."""
    records = [json.loads(line) for line in path.read_text().splitlines()]
    meta, *requests = records
    assert meta["baseline"] == PIN and meta["catalog_sha256"] == byte_digest(payload)
    keyed = {record["url"]: record for record in requests}
    assert len(keyed) == len(requests) and keyed.keys() == urls.keys()
    assert Counter(record["category"] for record in requests) == meta["results"]
    return meta, keyed


def source(url):
    """Read a public commit-pinned GitHub source object and check its Git blob identity."""
    owner, repo, kind, revision, path = urlsplit(url).path.lstrip("/").split("/", 4)
    assert kind == "blob" and len(revision) == 40
    route = f"repos/{owner}/{repo}/contents/{quote(unquote(path))}?ref={revision}"
    raw = subprocess.check_output(["gh", "api", route])
    result = json.loads(raw)
    assert result["type"] == "file" and result["encoding"] == "base64" and result["path"] == unquote(path)
    contents = base64.b64decode(result["content"])
    assert len(contents) == result["size"]
    assert sha1(f"blob {len(contents)}\0".encode() + contents).hexdigest() == result["sha"]
    return {"git_blob": result["sha"], "sha256": byte_digest(contents), "bytes": len(contents)}


def main():
    """Create a reproducible delta and optionally verify the archived HEAD and source acquisitions."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--observations", type=Path)
    parser.add_argument("--verify-sources", action="store_true")
    args = parser.parse_args()
    original = json.loads((PAST / "catalog.json").read_bytes())
    branch = latest()
    previous, current = original["urls"], branch["urls"]
    gone = sorted(previous.keys() - current.keys())
    new = {url: current[url] for url in sorted(current.keys() - previous.keys())}
    canonical = json.dumps({"baseline": PIN, "urls": new}, indent=2).encode() + b"\n"
    assert len(current) == 1232 and len(new) == 31
    assert gone == sorted(BASE_URL + key for key in REPLACEMENTS)
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / "catalog.json").write_bytes(canonical)
    notes = []
    for removed, replacement in REPLACEMENTS.items():
        old_url, new_url = BASE_URL + removed, BASE_URL + replacement
        assert new_url in new and {entry["path"] for entry in previous[old_url]} == {
            entry["path"] for entry in current[new_url]}
        notes.append({"removed": old_url, "replacement": new_url, "archived_locations": previous[old_url],
                      "current_locations": current[new_url]})
    result = {"base": original["baseline"], "pin": PIN, "documents": branch["documents"],
              "current_urls": len(current), "current_occurrences": branch["occurrences"], "new_urls": len(new),
              "new_occurrences": sum(map(len, new.values())), "removed_urls": len(gone), "replacements": notes}
    if args.observations:
        meta, rows = archive_responses(args.observations, canonical, new)
        assert meta["results"] == {"reachable": 30, "transport_error": 1}
        assert all(rows[note["replacement"]]["http_status"] == 200 for note in notes)
        result["head_observations_sha256"] = byte_digest(args.observations.read_bytes())
        result["head_counts"] = meta["results"]
    if args.verify_sources:
        result["verified_source_blobs"] = {note["replacement"]: source(note["replacement"]) for note in notes}
        revision = subprocess.check_output(["gh", "api", "repos/vllm-project/vllm/commits/v0.10.2", "--jq", ".sha"],
                                           text=True).strip()
        assert revision == "01efc7ef781391e744ed08c3292817a773d654e6"
        result["vllm_tag_commit"] = revision
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
