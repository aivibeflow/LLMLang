"""Audit the tracked X64 l4v input projection and syntactic proof markers."""

import argparse
from collections import Counter, defaultdict
from dataclasses import dataclass
from hashlib import sha1, sha256
import json
import os
import platform
from pathlib import Path, PurePosixPath
from posixpath import normpath
import re
import runpy
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REVISION = "12c300e75bb0ca0c82f76496fafacd7e614c0aba"
PRIOR = HERE.parent / "SEL4-X64-PROOF-INPUT-READY-01/evidence.json"
OUTER = {"sorry", "oops", "axiomatization", "oracle", "cheat"}
ML = {"Skip_Proof", "Thm.add_oracle", "quick_and_dirty", "skip_proofs"}
ML_FILES = {"ML_file", "ML_file_debug", "ML_file_no_debug", "SML_file"}
ML_SETUP = {
    "ML", "ML_prf", "ML_val", "ML_command", "setup", "local_setup",
    "declaration", "syntax_declaration", "attribute_setup", "method_setup", "simproc_setup",
}
OTHER_ARCHES = {"ARM", "ARM_HYP", "AARCH64", "RISCV64"}
EXTERNAL_ROOTS = {"Pure", "Main", "Complex_Main"}


@dataclass(frozen=True)
class Token:
    kind: str
    value: str
    line: int


OPEN = (r"\<open>", "‹")
CLOSE = (r"\<close>", "›")
ATOM = re.compile(r"[A-Za-z_][A-Za-z0-9_.'-]*")
COMMENT = re.compile(r"\(\*|\*\)")


def scan(text, first=1):
    """Tokenize comments, names, quotes and nested cartouches with line provenance."""
    offset, line = 0, first
    while offset < len(text):
        start = offset
        current = text[offset]
        opener = next((marker for marker in OPEN if text.startswith(marker, offset)), None)
        if text.startswith("(*", offset):
            depth = 1
            offset += 2
            while depth:
                match = COMMENT.search(text, offset)
                assert match, f"unclosed comment at {line}"
                depth += 1 if match[0] == "(*" else -1
                offset = match.end()
        elif opener:
            depth = 1
            offset += len(opener)
            content = offset
            while depth and offset < len(text):
                marker = next((marker for marker in OPEN + CLOSE if text.startswith(marker, offset)), None)
                if marker:
                    depth += 1 if marker in OPEN else -1
                    if depth == 0:
                        yield Token("cartouche", text[content:offset], line)
                    offset += len(marker)
                else:
                    offset += 1
            assert depth == 0, f"unclosed cartouche at {line}"
        elif current == '"':
            offset += 1
            while offset < len(text) and text[offset] != '"':
                offset += 2 if text[offset] == "\\" and offset + 1 < len(text) else 1
            assert offset < len(text), f"unclosed quote at {line}"
            yield Token("quote", text[start + 1:offset], line)
            offset += 1
        elif (atom := ATOM.match(text, offset)):
            offset = atom.end()
            yield Token("word", atom[0], line)
        else:
            offset += 1
            if not current.isspace():
                yield Token("symbol", current, line)
        line += text.count("\n", start, offset)


def as_name(token):
    assert token.kind in {"word", "quote"}, token
    return token.value


def path_at(base, entry):
    return normpath(str(PurePosixPath(base) / entry.replace("$L4V_ARCH", "X64")))


def eligible(path):
    return set(PurePosixPath(path).parts).isdisjoint(OTHER_ARCHES | {"skel", "m-skel"})


def from_archive(filename, tree_file):
    metadata = json.loads(tree_file.read_bytes())
    entries = {entry["path"]: entry for entry in metadata["tree"] if entry["type"] == "blob"}
    assert not metadata["truncated"] and metadata["sha"] == REVISION
    content = {}
    with tarfile.open(filename, "r|gz") as archive:
        for member in archive:
            root, _, relative = member.name.partition("/")
            assert root == f"l4v-{REVISION}", root
            if relative not in entries:
                continue
            if PurePosixPath(relative).name != "ROOT" and not relative.endswith((".thy", ".ML", ".sml")):
                continue
            if member.issym():
                continue
            assert member.isfile()
            data = archive.extractfile(member).read()
            assert sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == entries[relative]["sha"], relative
            content[relative] = data.decode("utf-8")
    return content, entries


def session_input(text, root_path, session):
    tokens = list(scan(text))
    starts = [index for index, token in enumerate(tokens) if token == Token("word", "session", token.line)]
    selected, = [index for index in starts if as_name(tokens[index + 1]) == session]
    end = next((index for index in starts if index > selected), len(tokens))
    base = str(PurePosixPath(root_path).parent)
    header_index = selected + 2
    while tokens[header_index].value not in {"in", "="}:
        header_index += 1
    if tokens[header_index].value == "in":
        base = path_at(base, as_name(tokens[header_index + 1]))
        header_index += 2
    assert tokens[header_index].value == "="
    lines = defaultdict(list)
    for token in tokens[header_index + 3:end]:
        lines[token.line].append(token)
    mode, condition = "", None
    directories, theories = {base}, []
    for _, line in sorted(lines.items()):
        if line[0].kind == "word" and line[0].value in {
            "theories", "directories", "options", "description", "sessions", "document_files",
            "export_files", "export_classpath", "chapter", "chapter_definition",
        }:
            mode = line[0].value
            condition = None
            if mode == "theories":
                data = [token.value for token in line]
                if "condition" in data:
                    condition = data[data.index("condition") + 2]
            continue
        if mode == "directories":
            directories.update(path_at(base, as_name(token)) for token in line)
        if mode == "theories":
            for token in line:
                assert token.kind in {"word", "quote"}, (session, token)
                if token.value != "global":
                    theories.append((token.value, condition))
    return {"base": base, "directories": sorted(directories), "theories": theories}


def dependency_closure(session, rows):
    pending, reached = [session], set()
    while pending:
        item = pending.pop()
        if item in reached:
            continue
        reached.add(item)
        if item in rows:
            pending.extend([rows[item]["parent"], *rows[item]["imports"]])
    return reached


def generate(archive, tree, previous):
    """Rebuild the existing narrow translator projection and keep only verified X64 bytes."""
    helper = runpy.run_path(str(PRIOR.with_name("check.py")))
    env = {"PATH": os.environ["PATH"], "LC_ALL": "C", "PYTHONDONTWRITEBYTECODE": "1"}
    with TemporaryDirectory(prefix="rt38-admission-design-") as scratch:
        work = Path(scratch)
        helper["upstream_inputs"](archive, tree, work)
        observed = helper["generate"](work, env)
        assert observed == previous["generated_theories"]
        output = work / "output/X64"
        folders = {"common": "spec/design", "arch": "spec/design/X64", "machine": "spec/machine/X64"}
        return {f"{prefix}/{file.name}": file.read_text()
                for projection, prefix in folders.items() for file in (output / projection).glob("*.thy")}


def header(text):
    tokens = list(scan(text))
    theory = next(index for index, token in enumerate(tokens) if token.kind == "word" and token.value == "theory")
    begin = next(index for index in range(theory + 2, len(tokens))
                 if tokens[index].kind == "word" and tokens[index].value == "begin")
    imports, keys = [], False
    for token in tokens[theory + 2:begin]:
        if token.kind == "word" and token.value in {"imports", "keywords", "abbrevs"}:
            keys = token.value == "imports"
        elif keys:
            imports.append(token)
    return tokens[theory + 1].value, imports, tokens[begin + 1:]


def entry_name(path):
    return path if path.endswith(".thy") else path + ".thy"


def pick(candidates, available):
    return sorted({path for path in candidates if eligible(path) and path in available})


def resolve(name, parent, session, layout, closure, available):
    if name in EXTERNAL_ROOTS:
        return "external", [name]
    token = name.replace("$L4V_ARCH", "X64")
    if "/" in token:
        explicit = {path_at(parent, entry_name(token)), path_at(layout[session]["base"], entry_name(token))}
        matches = pick(explicit, available)
        return ("tracked" if len(matches) == 1 else "ambiguous" if matches else "unresolved"), matches

    qualifier, separator, bare = token.partition(".")
    if separator and qualifier not in layout:
        return "external-qualifier", [qualifier]
    if separator and qualifier not in closure[session]:
        return "outside-session-closure", [qualifier]
    filename = entry_name(bare if separator else token)
    if not separator and (nearby := pick([path_at(parent, filename)], available)):
        return "tracked", nearby
    candidates = closure[session] & layout.keys() if not separator else {qualifier}
    for scope in ({session} & candidates, candidates - {session}):
        matches = pick(
            (path_at(directory, filename) for owner in scope for directory in layout[owner]["directories"]),
            available,
        )
        if matches:
            return ("tracked" if len(matches) == 1 else "ambiguous"), matches
    return "unresolved", []


def ml_hits(tokens, mode):
    rows = []
    for token in tokens:
        if token.kind != "word":
            continue
        marker = token.value.split(".", 1)[0] if token.value.startswith("Skip_Proof.") else token.value
        if marker == "Goal.skip_proofs_enabled":
            marker = "skip_proofs"
        if marker in ML:
            rows.append({"line": token.line, "kind": marker, "expression": token.value, "syntax": mode})
    return rows


def relevant_body(tokens):
    """Read selected outer markers and the ML blocks associated with known outer commands."""
    markers, ml_files = [], []
    for index, token in enumerate(tokens):
        if token.kind != "word":
            continue
        if token.value in OUTER:
            markers.append({"line": token.line, "kind": token.value, "syntax": "outer"})
        if token.value in ML_FILES and index + 1 < len(tokens):
            argument = tokens[index + 1]
            assert argument.kind in {"quote", "cartouche"}, argument
            ml_files.append(argument)
        if token.value in ML_SETUP:
            upcoming = tokens[index + 1:index + 10]
            block = next((arg for arg in upcoming if arg.kind == "cartouche"), None)
            quoted = next((arg for arg in upcoming if arg.kind == "quote"), None)
            if block and (not quoted or block.line <= quoted.line):
                markers.extend(ml_hits(scan(block.value, block.line), f"{token.value}-cartouche"))
            elif quoted and token.value in {"ML", "ML_prf", "ML_val", "ML_command"}:
                markers.extend(ml_hits(scan(quoted.value, quoted.line), f"{token.value}-string"))
    unique = {(row["line"], row["kind"], row.get("expression"), row["syntax"]): row for row in markers}
    return sorted(unique.values(), key=lambda row: (row["line"], row["kind"], row["syntax"])), ml_files


def controls():
    text = r'''(* sorry (* oracle *) *)
theory Example imports Main begin
  text \<open>sorry and @{thm foo}\<close>
  lemma "oops (* appears inside the quoted term *)" sorry
  ML \<open> (* Skip_Proof.ignore *) val _ = Skip_Proof.cheat_tac ctxt
      val _ = "Thm.add_oracle" \<close>
end'''
    _, _, tokens = header(text)
    found, _ = relevant_body(tokens)
    assert [(row["line"], row["kind"]) for row in found] == [(4, "sorry"), (5, "Skip_Proof")]
    layout = {"Demo": {"base": "spec", "directories": ["spec/X64", "spec/other"]}}
    closure = {"Demo": {"Demo"}}
    paths = {"spec/ARM/Arch.thy", "spec/X64/Arch.thy", "spec/other/Arch.thy"}
    assert resolve("ARM/Arch", "spec", "Demo", layout, closure, paths) == ("unresolved", [])
    assert resolve("X64/Arch", "spec", "Demo", layout, closure, paths) == ("tracked", ["spec/X64/Arch.thy"])
    assert resolve("Arch", "spec", "Demo", layout, closure, paths) == (
        "ambiguous", ["spec/X64/Arch.thy", "spec/other/Arch.thy"])
    assert resolve("Missing", "spec", "Demo", layout, closure, paths) == ("unresolved", [])
    return ["nested-comment", "quoted-term-and-document-cartouche", "ML-cartouche",
            "wrong-architecture", "ambiguous-import", "unavailable-import"]


def analyze(content, entries, previous, generated):
    declaration = previous["declared_sessions"]
    sessions = declaration["local"]
    layout = {
        name: session_input(content[row["source"]], row["source"], name)
        for name, row in sorted(sessions.items())
    }
    closure = {name: dependency_closure(name, sessions) for name in sessions}
    pool = {path for path in content.keys() | generated.keys() if path.endswith(".thy")}

    roots, pending, direct = [], [], set()
    for name, row in layout.items():
        for theory, condition in row["theories"]:
            relation = {"session": name, "entry": theory, "condition": condition or ""}
            if condition:
                relation["resolution"] = "inactive-environment-condition"
                roots.append(relation)
                continue
            kind, matches = resolve(theory, row["base"], name, layout, closure, pool)
            if kind == "tracked":
                path = matches[0]
                kind = "generated" if path in generated else "tracked"
                direct.add(path)
                pending.append((path, name))
            relation.update(resolution=kind, paths=matches)
            roots.append(relation)

    edges, ml_edges = [], []
    seen, tracked_ml = set(), set()
    cache, markers = {}, {}
    parsed_files = set()
    while pending:
        path, owner = pending.pop()
        key = path, owner
        if key in seen:
            continue
        seen.add(key)
        if path not in cache:
            try:
                source = generated[path] if path in generated else content[path]
                declared, imports, body = header(source)
                assert declared == PurePosixPath(path).stem
                marks, files = relevant_body(body)
                cache[path] = declared, imports, files
                parsed_files.add(path)
                if marks:
                    markers[path] = marks
            except (AssertionError, StopIteration) as error:
                cache[path] = None
                edges.append({"from": path, "session": owner, "resolution": "syntax-unavailable",
                              "reason": str(error)})
        if cache[path] is None:
            continue
        _, imports, files = cache[path]
        for token in imports:
            kind, matches = resolve(token.value, str(PurePosixPath(path).parent), owner, layout, closure, pool)
            if kind == "tracked":
                target = matches[0]
                kind = "generated" if target in generated else "tracked"
                pending.append((target, owner))
            edges.append({"from": path, "session": owner, "line": token.line, "name": token.value,
                          "resolution": kind, "paths": matches})
        for token in files:
            dependency = path_at(str(PurePosixPath(path).parent), token.value)
            exists = dependency in content and eligible(dependency)
            ml_edges.append({"from": path, "line": token.line, "name": token.value,
                             "resolution": "tracked" if exists else "unresolved", "path": dependency})
            if exists and dependency not in tracked_ml:
                tracked_ml.add(dependency)
                marks = ml_hits(scan(content[dependency]), "ML-file")
                if marks:
                    markers[dependency] = marks

    # Stable controls deliberately outside the strict selected import graph.
    nearby = ("tools/autocorres/experiments/alloc-proof/Alloc_Simp.thy",
              "proof/crefine/X64/Init_C.thy", "proof/refine/KernelInit_R.thy",
              "lib/Eisbach_Tools/Apply_Trace.thy", "tools/autocorres/Auto_Separation_Algebra.thy")
    nearby_files = {}
    for path in nearby:
        _, _, body = header(content[path])
        nearby_files[path] = {"reached": path in parsed_files, "git_blob": entries[path]["sha"],
                          "markers": relevant_body(body)[0]}

    strata = {}
    for path in sorted(parsed_files | tracked_ml):
        origin = "generated" if path in generated else "tracked"
        placement = "ML-file" if path in tracked_ml else "ROOT-direct" if path in direct else "import-only"
        rows = markers.get(path, [])
        identifier = sha256(generated[path].encode()).hexdigest() if origin == "generated" else entries[path]["sha"]
        strata[path] = {"origin": origin, "placement": placement, "digest": identifier, "markers": rows}

    order = lambda row: (row["from"], row.get("session", ""), row.get("line", 0), row.get("name", ""))
    edges.sort(key=order)
    distinct_ml = {json.dumps(row, sort_keys=True): row for row in ml_edges}
    ml_edges = sorted(distinct_ml.values(), key=order)
    summary = {
        "root_declarations": len(layout),
        "external_session_names": declaration["external"],
        "active_root_entry_resolutions": dict(Counter(r["resolution"] for r in roots if not r["condition"])),
        "inactive_root_entries": sum(bool(row["condition"]) for row in roots),
        "theory_edge_resolutions_by_session_context": dict(Counter(row["resolution"] for row in edges)),
        "distinct_ml_edge_resolutions": dict(Counter(row["resolution"] for row in ml_edges)),
        "distinct_scanned_files": dict(Counter(f"{row['origin']}/{row['placement']}" for row in strata.values())),
        "markers": dict(Counter(marker["kind"] for row in strata.values() for marker in row["markers"])),
        "marker_placement": dict(Counter(f"{row['placement']}/{marker['kind']}"
                                       for row in strata.values() for marker in row["markers"])),
        "proof_sessions_executed": 0,
    }
    graph = defaultdict(list)
    for row in edges:
        without_context = {key: value for key, value in row.items() if key != "session"}
        graph[json.dumps(without_context, sort_keys=True)].append(row["session"])
    source_edges = [
        dict(json.loads(key), contexts=sorted(set(contexts)))
        for key, contexts in graph.items()
    ]
    source_edges.sort(key=order)
    summary["distinct_theory_source_edges"] = dict(Counter(row["resolution"] for row in source_edges))
    summary["unvisited_generated_x64_files"] = sorted(generated.keys() - strata.keys())
    return roots, source_edges, ml_edges, strata, nearby_files, summary


def records(path, rows):
    with path.open("w") as output:
        for row in rows:
            output.write(json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n")
    return sha256(path.read_bytes()).hexdigest()


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("archive", type=Path)
    cli.add_argument("tree", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    previous = json.loads(PRIOR.read_bytes())
    assert previous["l4v"] == REVISION
    controls_result = controls()
    content, entries = from_archive(args.archive, args.tree)
    generated = generate(args.archive, args.tree, previous)
    roots, edges, ml_edges, files, nearby, summary = analyze(content, entries, previous, generated)
    args.output.mkdir(parents=True, exist_ok=True)
    payloads = {
        "root-entries.jsonl": roots,
        "theory-edges.jsonl": edges,
        "ml-edges.jsonl": ml_edges,
        "files.jsonl": (dict(row, path=path) for path, row in files.items()),
    }
    digests = {name: records(args.output / name, rows) for name, rows in payloads.items()}
    report = {
        "raw_receipts_sha256": digests, "summary": summary, "nearby_source_controls": nearby,
        "inputs": {
            "l4v": REVISION, "archive_sha256": sha256(args.archive.read_bytes()).hexdigest(),
            "git_tree_sha256": sha256(args.tree.read_bytes()).hexdigest(),
            "prior_receipt_sha256": sha256(PRIOR.read_bytes()).hexdigest(), "python": platform.python_version(),
            "generated_x64_inputs": len(generated), "controls": controls_result,
        },
    }
    encoded = json.dumps(report, sort_keys=True, indent=2) + "\n"
    (args.output / "evidence.json").write_text(encoded)


if __name__ == "__main__":
    main()
