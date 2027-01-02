#!/usr/bin/env python3
"""Read the release ROOT parent and import graph independently of the launcher."""
import argparse
import hashlib
import json
import re
from pathlib import Path

TARGETS = ("ASpec", "ExecSpec", "Refine", "CRefine")
LOCAL = set("""AInvs ASpec AsmRefine AutoCorres BaseRefine Basics CBaseRefine
CKernel CLib CParser CRefine CSpec CorresK Eisbach_Tools ExecSpec Lib ML_Utils
Monads Refine Simpl-VCG Word_Lib""".split())
EXTERNAL = {"HOL", "HOL-Eisbach", "HOL-Library", "HOL-Statespace"}
TOKEN = r'"[^"\n]+"|[A-Za-z0-9_][A-Za-z0-9_-]*'
HEADER = re.compile(r'^session\s+(?P<name>' + TOKEN + r')[^=\n]*=\s*(?P<parent>' + TOKEN + r')\s*\+', re.M)
FIELD = re.compile(r'^\s{2}(?:description|options|directories|sessions|theories|document_files|export_files|export_classpath)\b', re.M)
COMMENT_DELIMITER = re.compile(r'"[^"\n]*"|\(\*|\*\)')

def without_comments(source):
    depth = 0
    chunks = []
    cursor = 0
    for match in COMMENT_DELIMITER.finditer(source):
        text = source[cursor:match.start()]
        chunks.append(re.sub(r"[^\n]", " ", text) if depth else text)
        token = match.group()
        if token == "(*":
            depth += 1
        if token == "*)":
            depth -= 1
            if depth < 0:
                raise ValueError("unexpected closing comment")
        chunks.append(" " * len(token) if depth or token == "*)" else token)
        cursor = match.end()
    if depth:
        raise ValueError("unterminated comment")
    chunks.append(source[cursor:])
    return "".join(chunks)

def load_roots(checkout):
    pending = [Path(".")]
    visited = set()
    sessions = {}
    roots = {}
    while pending:
        relative = pending.pop()
        if relative in visited:
            continue
        visited.add(relative)
        locator = checkout / relative / "ROOTS"
        if locator.is_file():
            pending.extend(relative / name.strip('"') for name in
                           without_comments(locator.read_text()).split())
        path = checkout / relative / "ROOT"
        if not path.is_file():
            continue
        source = path.read_bytes()
        name = (relative / "ROOT").as_posix()
        roots[name] = hashlib.sha256(source).hexdigest()
        text = without_comments(source.decode())
        headers = list(HEADER.finditer(text))
        for index, header in enumerate(headers):
            stop = headers[index + 1].start() if index + 1 < len(headers) else len(text)
            body = text[header.end():stop]
            fields = list(FIELD.finditer(body))
            imports = []
            for offset, field in enumerate(fields):
                if field.group().strip() == "sessions":
                    end = fields[offset + 1].start() if offset + 1 < len(fields) else len(body)
                    imports.extend(token.strip('"') for token in re.findall(TOKEN, body[field.end():end]))
            session = header["name"].strip('"')
            if session in sessions:
                raise ValueError(f"duplicate declaration {session}")
            sessions[session] = {"root": name, "line": text.count("\n", 0, header.start()) + 1,
                                 "parent": header["parent"].strip('"'), "imports": imports}
    return sessions, roots

def selected_closure(sessions):
    pending = list(TARGETS)
    local, external = set(), set()
    while pending:
        name = pending.pop()
        if name in local:
            continue
        if name not in sessions:
            external.add(name)
            continue
        local.add(name)
        row = sessions[name]
        pending.extend([row["parent"], *row["imports"]])
    if local != LOCAL or external != EXTERNAL:
        raise ValueError(f"roster mismatch: local {local ^ LOCAL}; external {external ^ EXTERNAL}")
    return {name: sessions[name] for name in sorted(local)}, sorted(external)

parser = argparse.ArgumentParser()
parser.add_argument("l4v", type=Path)
args = parser.parse_args()
sessions, roots = load_roots(args.l4v)
local, external = selected_closure(sessions)
print(json.dumps({"local": local, "external": external, "root_sha256": roots}, indent=2, sort_keys=True))
