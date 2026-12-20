"""Import and emit the closed one-function lifecycle source profile."""

from dataclasses import dataclass
from hashlib import sha256
from pathlib import Path
import json
import re

HERE = Path(__file__).resolve().parent
TOKEN = re.compile(
    r'\s+|//[^\n]*|/\*[\s\S]*?\*/|"[A-Za-z]+"|[a-zA-Z_][a-zA-Z_0-9]*|'
    r'[0-9]+(?:u32|u)?|>>|<<|->|&&|!=|==|[{}()\[\]#;,|&?:=]'
)
ENTRY = re.compile(r"(?:c_|rust_|export_|returned_)[a-z][a-z0-9_]*")


@dataclass(frozen=True)
class Lifecycle:
    """Record the checked alternate read mode of the fixed transaction term."""

    former_owner_mode: int


def emit(language, name, term):
    """Produce target source for a closed admitted term."""
    assert term.former_owner_mode in (1, 2)
    template = (json.loads((HERE / "lease.body.json").read_text())["canonicalBody"]
                if language == "body" else (HERE / f"lease.{language}.in").read_text())
    return (template.replace("@ENTRY@", name)
            .replace("@MODE@", str(term.former_owner_mode)).replace("@PACKAGE@", name))


def tokens(source):
    """Tokenize the full ASCII candidate and reject unsupported lexical forms."""
    if not source.isascii() or any(symbol in source for symbol in ("\\", "??=", "%:")):
        raise ValueError("unsupported-lexical-form")
    result = []
    offset = 0
    while offset < len(source):
        found = TOKEN.match(source, offset)
        if found is None:
            raise ValueError("unsupported-token")
        value = found.group()
        if value.startswith("/*") and "/*" in value[2:]:
            raise ValueError("unsupported-nested-comment")
        if not value.isspace() and not value.startswith(("//", "/*")):
            result.append((value, offset, found.end()))
        offset = found.end()
    return result


def import_source(language, source):
    """Bind one semantic term and byte-level entry provenance or refuse the source."""
    sequence = tokens(source)
    words = [entry[0] for entry in sequence]
    for mode in (1, 2):
        name = "export_reference"
        reference = [entry[0] for entry in tokens(emit(language, name, Lifecycle(mode)))]
        index = reference.index(name)
        if len(words) != len(reference) or not ENTRY.fullmatch(words[index]):
            continue
        if words[:index] == reference[:index] and words[index + 1:] == reference[index + 1:]:
            return Lifecycle(mode), {"source_sha256": sha256(source.encode()).hexdigest(),
                                     "entry": words[index], "entry_bytes": list(sequence[index][1:]),
                                     "former_owner_mode": mode}
    raise ValueError("unsupported-lifecycle-shape")


def import_llmlang(source, package, identity):
    """Reconstruct the term from the exact admitted Toolchain package body."""
    words = [value for value, _, _ in tokens(source)]
    for mode in (1, 2):
        reference = emit("body", package, Lifecycle(mode))
        if words == [value for value, _, _ in tokens(reference)]:
            return Lifecycle(mode), {"package": package, "snapshot": identity,
                                     "body_sha256": sha256(source.encode()).hexdigest(),
                                     "former_owner_mode": mode}
    raise ValueError("unsupported-llmlang-lifecycle-shape")
