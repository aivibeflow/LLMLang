"""Audit the exact citation delta added during verification and X64 research."""

import argparse
from collections import Counter
import contextlib
from hashlib import sha256
import io
import json
from pathlib import Path
import platform
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PRIOR = "3b05328c8a0157028a78e123fb681674af010fce"
PIN = "e80332e5c07acb492cf51fe142cb7d6bda26ba95"
CATALOG = HERE.parent / "CORPUS-CITATION-REACHABILITY-01/catalog.py"
PROBE = CATALOG.with_name("probe.py")
SOURCE_CHECK = HERE.parent / "CITATION-CONTINUATION-01/check.py"
GITHUB = "https://github.com/"
SOURCE_ROUTES = {
    "https://cvc5.github.io/docs/latest/proofs/proofs.html":
        "cvc5/cvc5/blob/282d5e0c84baf49c780704c532f87ba66d8b513d/docs/proofs/proofs.rst",
    "https://cvc5.github.io/docs/latest/proofs/output_cpc.html":
        "cvc5/cvc5/blob/282d5e0c84baf49c780704c532f87ba66d8b513d/docs/proofs/output_cpc.rst",
    "https://cvc5.github.io/docs/latest/proofs/output_alethe.html":
        "cvc5/cvc5/blob/282d5e0c84baf49c780704c532f87ba66d8b513d/docs/proofs/output_alethe.rst",
    "https://smtcoq.github.io/":
        "smtcoq/smtcoq/blob/53608432daeae58cf1b7e8dfb17c14671b3e47b9/README.md",
    "https://docs.sel4.systems/Hardware/":
        "seL4/docs/blob/97021d2f0b9458703d2254a34553a57f1f2ec3a1/Hardware/index.md",
}
RELATED_SIMPLEX = ("isabelle-prover/mirror-afp-devel/blob/"
                   "b64022d80e2e60ef05a33db53988790d1a48fbd1/metadata/entries/Simplex.toml")


def catalog(revision):
    """Use the historical Markdown parser on an immutable tree."""
    entry = runpy.run_path(str(CATALOG))["main"]
    entry.__globals__["BASELINE"] = revision
    with contextlib.redirect_stdout(io.StringIO()) as output:
        entry()
    return json.loads(output.getvalue())


def exact(path):
    """Check that the reused citation tools agree with the current comparison pin."""
    data = path.read_bytes()
    ref = f"{PIN}:{path.relative_to(ROOT)}"
    assert data == subprocess.check_output(["git", "show", ref], cwd=ROOT)
    return sha256(data).hexdigest()


def observations(path, payload, wanted):
    """Validate the archived public HEAD ledger without re-requesting its URLs."""
    rows = [json.loads(line) for line in path.read_text().splitlines()]
    meta, *results = rows
    assert meta["baseline"] == PIN and meta["catalog_sha256"] == sha256(payload).hexdigest()
    requests = {row["url"]: row for row in results}
    assert len(requests) == len(results) and requests.keys() == wanted.keys()
    assert Counter(row["category"] for row in results) == meta["results"]
    return {"counts": meta["results"], "ledger_sha256": sha256(path.read_bytes()).hexdigest(),
            "affected_occurrences_by_response": {
                category: sum(len(wanted[row["url"]]) for row in results if row["category"] == category)
                for category in meta["results"]
            }}


def main():
    """Produce only the added request roster and pin every original citation occurrence."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--observations", type=Path)
    parser.add_argument("--sources", type=Path)
    parser.add_argument("--fetch-sources", action="store_true")
    args = parser.parse_args()
    tools = {tool.parent.name + "/" + tool.name: exact(tool) for tool in (CATALOG, PROBE, SOURCE_CHECK)}
    prior, latest = catalog(PRIOR), catalog(PIN)
    previous, current = prior["urls"], latest["urls"]
    additions = {url: current[url] for url in sorted(current.keys() - previous.keys())}
    removed = {url: previous[url] for url in sorted(previous.keys() - current.keys())}
    payload = (json.dumps({"baseline": PIN, "urls": additions}, indent=2) + "\n").encode()
    args.output.write_bytes(payload)
    attrs = ("documents", "unique_request_urls", "occurrences")
    result = {
        "prior": {"revision": PRIOR, **{key: prior[key] for key in attrs}},
        "latest": {"revision": PIN, **{key: latest[key] for key in attrs}},
        "added_urls": len(additions), "added_occurrences": sum(map(len, additions.values())),
        "removed_urls_and_occurrences": removed, "catalog_sha256": sha256(payload).hexdigest(),
        "python": platform.python_version(), "tool_sha256": tools,
    }
    if args.observations:
        result["head"] = observations(args.observations, payload, additions)
    if args.sources:
        assert set(SOURCE_ROUTES) <= additions.keys()
        if args.fetch_sources:
            source = runpy.run_path(str(SOURCE_CHECK))["source"]
            material = {origin: {"source": GITHUB + route, **source(GITHUB + route)}
                        for origin, route in SOURCE_ROUTES.items()}
            related = {"source": GITHUB + RELATED_SIMPLEX, **source(GITHUB + RELATED_SIMPLEX)}
            args.sources.write_text(json.dumps({"pinned_replacements": material, "related_simplex": related},
                                               sort_keys=True, indent=2) + "\n")
        recorded = json.loads(args.sources.read_bytes())
        assert {origin: row["source"] for origin, row in recorded["pinned_replacements"].items()} == {
            origin: GITHUB + route for origin, route in SOURCE_ROUTES.items()
        }
        assert recorded["related_simplex"]["source"] == GITHUB + RELATED_SIMPLEX
        result["source_observations_sha256"] = sha256(args.sources.read_bytes()).hexdigest()
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
