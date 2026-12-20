"""Re-derive named ASpec file membership, exact Git bytes and cross-run invariants."""

import argparse
from copy import deepcopy
import gzip
from hashlib import sha1, sha256
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
RT = Path("research/runtime-and-systems/RT-38")
PRIOR = RT / "X64-EXECSPEC-COLD-INPUT-01"
DOCUMENT = "spec/abstract/document/"
MACHINE = "spec/machine/X64/Kernel_Config.thy"
GENERATED = (DOCUMENT + "VERSION.tex", DOCUMENT + "git-root.tex", DOCUMENT + "gitrev.tex")
ROOT_DOCS = {DOCUMENT + leaf for leaf in (
    "VERSION.tex", "git-root.tex", "root.tex", "root.bib", "defs.bib", "ulem.sty", "imgs/CDT.pdf",
    "imgs/seL4-background_01.pdf", "imgs/seL4-background_03.pdf", "imgs/seL4-background_04.pdf",
    "imgs/sel4objects_01.pdf", "imgs/sel4objects_05.pdf", "imgs/sel4_internals_01.pdf", "X64/ARCH.tex",
)}
ROOT_THEORIES = {f"spec/abstract/{stem}.thy" for stem in ("Syscall_A", "Intro_Doc", "Glossary_Doc")}


def file_id(raw):
    return {"bytes": len(raw), "sha256": sha256(raw).hexdigest()}


def object_bytes(repository, *arguments):
    return subprocess.check_output(["git", "-C", repository, *arguments])


def from_frozen(checkout, path):
    return object_bytes(checkout, "show", f"{PLAN['baseline']}:{path}")


def tracked(checkout, previous, paths):
    """Enumerate the upstream tree separately and load exact objects by ID."""
    tree = object_bytes(checkout, "ls-tree", "-rz", previous).split(b"\0")
    rows = {}
    for node in filter(None, tree):
        metadata, name = node.split(b"\t", 1)
        name = name.decode()
        if name in paths:
            mode, kind, oid = metadata.decode().split()
            assert mode in {"100644", "100755"} and kind == "blob"
            payload = object_bytes(checkout, "cat-file", kind, oid)
            assert sha1(f"blob {len(payload)}\0".encode() + payload).hexdigest() == oid
            rows[name] = (file_id(payload) | {"git_blob": oid}, payload)
    assert rows.keys() == paths
    return rows


def manifest(data):
    return {path: digest for digest, path in (line.split("  ", 1) for line in data.decode().splitlines())}


def root_file_check(root, root_tex):
    """Compare a second projection of the original ROOT and its indirect TeX reference."""
    aspec = root.split(b'session ASpec in "abstract" = Word_Lib +', 1)[1].split(b"session ExecSpec", 1)[0]
    lines = [line.strip().split(b"(*", 1)[0].strip() for line in aspec.splitlines()]
    tokens = [line[1:-1].decode() for line in lines if line.startswith(b'"') and line.endswith(b'"')]
    docs = {DOCUMENT + file for file in tokens if "." in file}
    arch, = [line.decode() for line in lines if line.startswith(b"document_files (")]
    assert arch == 'document_files (in "document/$L4V_ARCH")'
    assert (docs - {DOCUMENT + "ARCH.tex"}) | {DOCUMENT + "X64/ARCH.tex"} == ROOT_DOCS
    names = set(tokens) & {Path(item).stem for item in ROOT_THEORIES}
    assert {f"spec/abstract/{name}.thy" for name in names} == ROOT_THEORIES
    assert b"options [document=pdf]" in lines and b"ExecSpec" in lines
    real_tex = [line for line in root_tex.splitlines() if not line.lstrip().startswith(b"%")]
    opened = {path.decode() for line in real_tex
              for path in re.findall(rb"\\openin\\myfilehandle=([^\s]+)\\relax", line)}
    assert opened == {"git-root.tex", r"\gitroot/spec/abstract/document/gitrev.tex"}


def record(run, expected_documents, version, prior, config):
    assert run["source_commits"] == PLAN["sources"]
    assert Path(run["guard"]["ISABELLE_OUTPUT"]).parent == Path(run["checkout"]).parent
    assert run["command"] == PLAN["command"] and run["guard"]["invocations"] == 0
    assert run["dry_command"] == ["make", "-n", "-C", "spec", "L4V_ARCH=X64", "ASpec-files"]
    assert set(run["root_direct_documents"]) == ROOT_DOCS and set(run["root_direct_theories"]) == ROOT_THEORIES
    assert run["aspec_direct_session_dependencies"] == ["HOL-Library", "Lib", "ExecSpec"]
    assert run["tex_indirect_checkout_revision"] == GENERATED[2] and GENERATED[2] not in ROOT_DOCS
    assert run["tracked"] == {path: row for path, (row, _) in expected_documents.items()}
    assert run["release_git_file"] == version[0]
    payloads = {}
    for path, row in run["generated"].items():
        payload = bytes.fromhex(row["hex"])
        assert {k: row[k] for k in ("bytes", "sha256")} == file_id(payload)
        payloads[path] = payload
    assert set(payloads) == set(GENERATED)
    assert payloads[GENERATED[0]] == version[1]
    assert payloads[GENERATED[1]].decode() == run["checkout"]
    assert payloads[GENERATED[2]] == PLAN["sources"]["l4v"][:15].encode()
    selected = run["execspec_projection"]
    assert selected["design_count"] == 72 and selected["exact_baseline_matches"] == 75
    files = selected["files"]
    assert len(files) == len(prior) == 76 and files.keys() == prior.keys()
    assert all(row["sha256"] == prior[path] for path, row in files.items() if path != MACHINE)
    machine = selected["machine_metadata_normalized"]
    assert machine["normalized_theory_sha256"] == config["theory_sha256"]
    assert machine["definitions"] == config["constants"]
    assert machine["exact_machine_theory_sha256"] == files[MACHINE]["sha256"]
    assert machine["theory_bytes"] == files[MACHINE]["bytes"]
    assert run["measurement"]["elapsed_ns"] > 0 and run["measurement"]["cpu_seconds"] > 0
    assert run["measurement"]["maximum_child_rss_kib"] > 0
    return payloads


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--sources", type=Path, required=True)
    args = parser.parse_args()
    track = (ROOT_DOCS - set(GENERATED)) | ROOT_THEORIES | {"spec/ROOT", "spec/Makefile"}
    docs = tracked(args.sources / "l4v", PLAN["sources"]["l4v"], track)
    root_file_check(docs["spec/ROOT"][1], docs[DOCUMENT + "root.tex"][1])
    version = tracked(args.sources / "seL4", PLAN["sources"]["seL4"], {"VERSION"})["VERSION"]
    prior = manifest(from_frozen(args.checkout, PRIOR / "first-inputs.sha256"))
    config = json.loads(from_frozen(args.checkout, RT / "SEL4-X64-KERNEL-CONFIG-01/evidence.json"))["profiles"]["default"]
    sources = [args.first.read_bytes(), args.second.read_bytes()]
    first, second = map(json.loads, sources)
    for receipt, run in ((args.first, first), (args.second, second)):
        for leaf, key in (("generate.log", "upstream_make_log"), ("aspec-files-dry-run.log", "upstream_dry_log")):
            log = receipt.with_name(leaf)
            payload = log.read_bytes() if log.exists() else gzip.decompress(log.with_suffix(".log.gz").read_bytes())
            assert file_id(payload) == run[key]
    for name in ("source_trees", "source_commits", "tools", "research_artifacts", "tracked"):
        assert first[name] == second[name]
    assert first["guard"]["script_sha256"] == second["guard"]["script_sha256"]
    a, b = (record(run, docs, version, prior, config) for run in (first, second))
    assert first["checkout"] != second["checkout"]
    assert {path for path in a if a[path] != b[path]} == {GENERATED[1]}
    for change in ("crossed_root_locator", "missing_declared_file"):
        candidate = deepcopy(first)
        if change == "crossed_root_locator":
            candidate["generated"][GENERATED[1]] = second["generated"][GENERATED[1]]
        else:
            candidate["root_direct_documents"].remove(DOCUMENT + "X64/ARCH.tex")
        try:
            record(candidate, docs, version, prior, config)
        except AssertionError:
            pass
        else:
            raise AssertionError(f"negative control accepted: {change}")
    prior_manifest = (first["execspec_projection"]["files"], second["execspec_projection"]["files"])
    assert {path for path in prior if prior_manifest[0][path] != prior_manifest[1][path]} == {MACHINE}
    declared = {path for path in ROOT_DOCS if path in docs}
    result = {"baseline": PLAN["baseline"], "root_direct_documents": len(ROOT_DOCS),
              "tracked_direct_documents": len(declared), "generated_direct_documents": len(ROOT_DOCS - declared),
              "document_payload_bytes_each": [sum(docs[path][0]["bytes"] for path in declared)
                                               + sum(len(values[path]) for path in ROOT_DOCS - declared)
                                               for values in (a, b)],
              "root_direct_theories": len(ROOT_THEORIES), "additional_tex_indirect_reads": [GENERATED[2]],
              "exact_matched_ExecSpec_paths": len(prior) - 1, "normalized_ExecSpec_paths": [MACHINE],
              "raw_generated_equal": sorted(path for path in a if a[path] == b[path]),
              "raw_root_locator_path_sensitive": GENERATED[1], "negative_controls_refused":
                  ["crossed_root_locator", "missing_declared_file"],
              "run_costs": [run["measurement"] for run in (first, second)],
              "receipt_sha256": [file_id(row)["sha256"] for row in sources],
              "proof_sessions_executed": 0, "criterion": "open"}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
