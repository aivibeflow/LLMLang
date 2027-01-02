"""Resolve archived receipt fields without filtering tracked inputs by suffix."""

import argparse
import ast
from collections import Counter, defaultdict
from functools import cache
from hashlib import file_digest, sha256
import json
from pathlib import Path, PurePosixPath
import posixpath
import sys
import runpy
import tarfile
from io import BytesIO
from itertools import permutations, product
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PRIOR_RECEIPT = HERE.parent / "RECEIPT-SOURCE-RESOLUTION-01/evidence.json"
PRIOR = runpy.run_path(str(HERE.parent / "BRANCH-RECEIPT-IDENTITIES-01/run.py"))
GIT = PRIOR["git"]
TREE = "6361ff9c47719d6feb24b5839236895a4e2dd55b"
KNOWN = {"verified-producer-alias", "verified-historical-path"}
FLOAT_GUARD = "research/formal-verification/RT-32/F64-EXTREMA-GUARD-01/"
ROUNDING = "research/compiler-and-translation/RT-13/LLVM-DYNAMIC-ROUNDING-01/"
LANGUAGE = "research/language-design/RT-01/"
SGLANG = LANGUAGE + "SGLANG-FRONTEND-REPLAY-01/"
SGLANG_REVISION = "40fa10022ceab0c782dd59ce956b70551fbb5c1c"
SEMANTIC = "research/semantic-representation/RT-05/"
PROTOTYPE_SRC = "research/PROTOTYPES/DEPENDENCY-GRAPH-01/src/"
SERVER_STUDIES = ("BAML-SCALAR-REPLAY-01", "GUIDANCE-DEPENDENT-EDITS-01")
NATIVE_MINMAX = "research/semantic-representation/RT-05/NATIVE-F64-MINMAX-01/evidence.json"
ROOTS = ("research/", "draft/", "agent-test-tasks/", "tools/", ".github/")


@cache
def read(tree, path):
    """Return an exact tracked Git blob at a named revision."""
    return GIT("show", f"{tree}:{path}")


def archive_index(tree, wanted):
    """Index every regular archive file and keep matching paths for the requested digests."""
    files, candidates = {}, defaultdict(list)
    with tarfile.open(fileobj=BytesIO(GIT("archive", tree)), mode="r:") as tar:
        for entry in tar:
            if entry.isfile():
                path = PurePosixPath(entry.name).as_posix()
                digest = sha256(tar.extractfile(entry).read()).hexdigest()
                files[path] = digest
                if digest in wanted:
                    candidates[digest].append(path)
    return files, candidates


def verify_row(row):
    """Check that the earlier triage row names a field in the exact archived receipt."""
    receipt = json.loads(read(TREE, row["receipt"]))
    assert (row["field"], row["label"], row["sha256"]) in PRIOR["identities"](receipt)


def own_check_line(path):
    """Locate a producer's literal receipt field that hashes its own file."""
    tree = ast.parse(read(TREE, path))
    matches = []
    for node in ast.walk(tree):
        if not isinstance(node, ast.Dict):
            continue
        for key, value in zip(node.keys, node.values, strict=True):
            if not isinstance(key, ast.Constant) or key.value != "runner_sha256":
                continue
            if ast.unparse(value) in {
                "sha256(Path(__file__).read_bytes()).hexdigest()",
                "digest(Path(__file__))",
                "digest(Path(__file__).read_bytes())",
                "sha(Path(__file__).read_bytes())",
            }:
                matches.append(value.lineno)
    return matches[0] if len(matches) == 1 else None


def load_generator(path):
    """Load the exact generator definitions without entering their compiler or prover driver."""
    module = {"__file__": path, "__name__": "archived_generator"}
    exec(compile(read(TREE, path), path, "exec"), module)
    return module


def semantic_fixture_sources(directory):
    """Regenerate the archived Rust, C++, Python and JavaScript fixtures without building them."""
    studies = ("CROSS-PROFILE-CLEANUP-01", "NAMED-RECORD-01", "UNICODE-BINDING-01")
    source_files = ("__init__.py", "semantic_graph.py")
    dependencies = {PROTOTYPE_SRC + name: read(TREE, PROTOTYPE_SRC + name) for name in source_files}
    for path, raw in dependencies.items():
        target = directory / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(raw)
    modules = []
    saved_paths = list(sys.path)
    try:
        for study in studies:
            path = SEMANTIC + study + "/run.py"
            target = directory / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(read(TREE, path))
            modules.append(runpy.run_path(str(target)))
    finally:
        sys.path[:] = saved_paths
    cleanup, named, unicode = modules
    cases = [(i, decl, init, mode) for i, (decl, init, mode) in
             enumerate(product(cleanup["ORDERS"], cleanup["ORDERS"], cleanup["MODES"]))]
    fields = named["FIELDS"]
    records = []
    for i, (order, kinds) in enumerate(product(permutations(fields), product(named["OPERANDS"], repeat=3))):
        choices = dict(zip(fields, kinds, strict=True))
        layout = [(name, choices[name], fields.index(name), named["VALUES"][name]) for name in order]
        records.append((i, order, choices, layout))
    named_directory, unicode_directory = directory / "named", directory / "unicode"
    named_directory.mkdir()
    unicode_directory.mkdir()
    fixtures = (
        {language: cleanup[f"{language}_source"](cases).encode() for language in ("rust", "cpp")},
        {language: path.read_bytes() for language, path in named["emit"](records, named_directory).items()},
        {language: path.read_bytes() for language, path in unicode["sources"](unicode_directory).items()},
    )
    return {
        (f"{SEMANTIC}{study}/evidence.json", "source_sha256", language): {
            "disposition": "regenerated-source", "producer": f"{SEMANTIC}{study}/run.py",
            "producer_sha256": sha256(read(TREE, f"{SEMANTIC}{study}/run.py")).hexdigest(),
            "generator_dependencies": {path: sha256(raw).hexdigest() for path, raw in dependencies.items()},
            "generated_sha256": sha256(raw).hexdigest(),
        }
        for study, artifact in zip(studies, fixtures, strict=True) for language, raw in artifact.items()
    }


def generated_sources():
    """Regenerate explicitly named LLVM and Lean source inputs and retain their producer identities."""
    rounding_path = ROUNDING + "run.py"
    rounding = load_generator(rounding_path)
    ir, header = rounding["generate"]()
    generated = {
        (ROUNDING + "evidence.json", "source_sha256", label): {
            "disposition": "regenerated-source", "producer": rounding_path,
            "producer_sha256": sha256(read(TREE, rounding_path)).hexdigest(),
            "generated_sha256": sha256(text.encode()).hexdigest(),
        }
        for label, text in (("generated_ir", ir), ("generated_header", header))
    }
    guard_path = FLOAT_GUARD + "run.py"
    guard = load_generator(guard_path)
    archive = read(TREE, NATIVE_MINMAX)
    archive_digest = sha256(archive).hexdigest()
    assert archive_digest == guard["NATIVE_DIGEST"]
    data = json.loads(archive)
    rows = data["observations"]
    assert len(rows) == data["ordered_pairs"] == 1024
    for first in range(0, len(rows), 64):
        source = guard["replay_code"](rows, first, min(first + 64, len(rows)))
        generated[FLOAT_GUARD + "evidence.json", "archive_replay_sources_sha256", f"Replay{first}.lean"] = {
            "disposition": "regenerated-source", "producer": guard_path,
            "producer_sha256": sha256(read(TREE, guard_path)).hexdigest(),
            "input_archive": NATIVE_MINMAX, "input_archive_sha256": archive_digest,
            "generated_sha256": sha256(source.encode()).hexdigest(),
        }
    with TemporaryDirectory(prefix="receipt-source-") as directory:
        generated.update(semantic_fixture_sources(Path(directory)))
    return generated


def external_sources(bundle, server):
    """Read the pinned frontend archive and the exact local Toolchain executable input."""
    receipt = json.loads(read(TREE, SGLANG + "evidence.json"))
    assert receipt["pin"] == SGLANG_REVISION
    external = {}
    with tarfile.open(bundle, mode="r:gz") as tar:
        for name, expected in receipt["source_sha256"].items():
            path = f"python/sglang/{name}"
            raw = tar.extractfile(f"sglang-{SGLANG_REVISION}/{path}").read()
            digest = sha256(raw).hexdigest()
            assert digest == expected
            external[SGLANG + "evidence.json", "source_sha256", name] = {
                "disposition": "external-source-archive", "path": path, "revision": SGLANG_REVISION,
                "input_sha256": digest,
            }
    with server.open("rb") as stream:
        digest = file_digest(stream, "sha256").hexdigest()
    for study, field in zip(SERVER_STUDIES, ("source_sha256", "sources"), strict=True):
        external[f"{LANGUAGE}{study}/evidence.json", field, "server"] = {
            "disposition": "external-server-binary", "input_sha256": digest,
        }
    return external


def resolve(row, current, previous, candidates, generated, external):
    """Record a byte-identical direct path, an explicit self-source binding or a content lead."""
    label, receipt, expected = (row[key] for key in ("label", "receipt", "sha256"))
    direct = label if label.startswith(ROOTS) else posixpath.normpath(posixpath.join(posixpath.dirname(receipt), label))
    if row["classification"] in KNOWN:
        tree = row.get("revision", TREE)
        target = row["verified_path"]
        assert sha256(read(tree, target)).hexdigest() == expected
        return {"disposition": row["classification"], "path": target, "revision": tree}
    if direct != receipt:
        if current.get(direct) == expected:
            return {"disposition": "direct-path-at-review-tree", "path": direct, "revision": TREE}
        if previous.get(direct) == expected:
            return {"disposition": "direct-path-at-baseline", "path": direct, "revision": PRIOR["BASE"]}
    own = posixpath.join(posixpath.dirname(receipt), "check.py")
    if row["field"] == "runner_sha256" and current.get(own) == expected:
        line = own_check_line(own)
        if line is not None:
            return {"disposition": "self-source-checker", "path": own, "revision": TREE, "producer_line": line}
    artifact = generated.pop((receipt, row["field"], label), None)
    if artifact is not None:
        assert artifact["generated_sha256"] == expected
        return artifact
    artifact = external.pop((receipt, row["field"], label), None)
    if artifact is not None:
        assert artifact["input_sha256"] == expected
        return artifact
    paths = sorted(path for path in candidates[expected] if path != receipt)
    return {"disposition": "content-candidates" if paths else "no-current-content-candidate", "candidates": paths}


def main():
    """Retain old classifications and record the independently checked disposition of each flagged field."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sglang_archive", type=Path)
    parser.add_argument("toolchain_server", type=Path)
    args = parser.parse_args()
    previous_study = json.loads(PRIOR_RECEIPT.read_bytes())
    assert TREE == previous_study["tree"] and PRIOR["BASE"] == previous_study["base"]
    rows = previous_study["classified_fields_without_direct_match"]
    wanted = {row["sha256"] for row in rows}
    current, candidates = archive_index(TREE, wanted)
    previous, _ = archive_index(PRIOR["BASE"], set())
    generated = generated_sources()
    external = external_sources(args.sglang_archive, args.toolchain_server)
    results = []
    for row in rows:
        verify_row(row)
        result = resolve(row, current, previous, candidates, generated, external)
        results.append({key: row[key] for key in ("receipt", "field", "label", "sha256", "classification")} | result)
    assert not generated and not external
    before = Counter(row["classification"] for row in results)
    after = Counter(row["disposition"] for row in results)
    suffixes = Counter(PurePosixPath(row["path"]).suffix for row in results
                       if row["disposition"] in {"direct-path-at-review-tree", "direct-path-at-baseline"})
    assert len(results) == sum(before.values()) == sum(after.values()) == 376
    assert not (suffixes.keys() & PRIOR["SUFFIXES"])
    print(json.dumps({
        "review_tree": TREE, "baseline": PRIOR["BASE"], "current_regular_files": len(current),
        "baseline_regular_files": len(previous), "prior_receipt_sha256": sha256(PRIOR_RECEIPT.read_bytes()).hexdigest(),
        "before": before, "after": after, "restored_direct_path_by_suffix": suffixes, "results": results,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
