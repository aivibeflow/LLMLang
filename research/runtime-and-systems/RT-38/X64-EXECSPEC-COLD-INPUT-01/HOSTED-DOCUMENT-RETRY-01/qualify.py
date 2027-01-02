"""Check document-only retry derivation against the exact Isabelle release inputs."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
STUDY = HERE.parent
RT = STUDY.parent
ROOT_OPTIONS = runpy.run_path(str(STUDY / "option-audit.py"))
CENSUS = runpy.run_path(str(RT / "X64-PROOF-ADMISSION-CENSUS-01/check.py"))
RELEASE_FILES = {
    "etc/options": "options", "src/Pure/Build/sessions.scala": "sessions.scala",
    "src/Pure/Build/build_job.scala": "build_job.scala",
    "src/Pure/System/options.scala": "options.scala",
    "src/Pure/General/properties.scala": "src_Pure_General_properties.scala",
    "src/Pure/library.scala": "library.scala",
    "src/Pure/Thy/document_build.scala": "document_build.scala",
}


def read_sources(directory):
    provenance = json.loads((HERE / "upstream-sources.json").read_bytes())
    sources = {}
    for path, name in RELEASE_FILES.items():
        data = (directory / name).read_bytes()
        assert sha256(data).hexdigest() == provenance["files"][path]["sha256"], path
        sources[name] = data.decode()
    return sources


def syntax_evidence(sources):
    """Require every part of the source option-to-engine path."""
    excerpts = {
        "option_is_a_string": ('options', 'option document_variants : string = "document"'),
        "cli_accepts_equals": ('options.scala', 'case Properties.Eq(a, b) => eq(a, b)'),
        "suffix_may_be_empty": ('src_Pure_General_properties.scala', 'str.substring(i + 1)'),
        "root_overrides_cli": ('sessions.scala', 'val session_options0 = options ++ entry.options'),
        "variants_are_split": ('sessions.scala', 'space_explode(\':\', options.string("document_variants"))'),
        "empty_iterator": ('library.scala', 'if (source.nonEmpty) { start = 0; stop = end(0) }'),
        "iterator_becomes_list": ('library.scala', 'separated_chunks(sep, str).toList'),
        "variants_control_documents": ('sessions.scala', 'if (!document_enabled || document_files.isEmpty) Nil else variants'),
        "documents_gate_is_after_proofs": ('build_job.scala', 'Exn.is_res(build_errors) && result0.ok && info.documents.nonEmpty'),
        "actual_pdf_engine": ('document_build.scala', 'class LuaLaTeX_Engine extends Bash_Engine("lualatex")'),
    }
    evidence = {}
    for claim, (file, excerpt) in excerpts.items():
        evidence[claim] = {"file": file, "line": sources[file][:sources[file].index(excerpt)].count("\n") + 1}
    return evidence


def presentation_options(tokens):
    block = []
    for index, token in enumerate(tokens[:-1]):
        if token.kind == "word" and token.value == "options" and tokens[index + 1].value == "[":
            end = next(i for i in range(index + 2, len(tokens)) if tokens[i].value == "]")
            block = tokens[index + 2:end]
            break
    options = {"document": "false", "document_variants": ""}
    for index, token in enumerate(block):
        if token.value not in options:
            continue
        if index + 1 < len(block) and block[index + 1].value == "=":
            options[token.value] = block[index + 2].value
        else:
            options[token.value] = "true"
    assert options["document"] in {"", "false", "pdf", "true"}
    return {"effective_document": options["document"], "effective_variants": options["document_variants"],
            "would_build_pdf": options["document"] in {"pdf", "true"} and bool(options["document_variants"])}


def rows(directory, l4v):
    prior = json.loads((STUDY / "HOSTED-RECEIPT-01/verified.json").read_bytes())
    expected = prior["proof"]["listed_sessions"]
    local = json.loads((STUDY / "local-root-options.json").read_bytes())["session_root_options"]
    external = {}
    for line in (HERE / "isabelle-root-sources.sha256").read_text().splitlines():
        digest, relative = line.split("  ", 1)
        data = (directory / "tree" / relative).read_bytes()
        assert sha256(data).hexdigest() == digest
        external[relative] = list(CENSUS["scan"](data.decode()))
    result = {}
    for session in expected:
        if session in local:
            root = local[session]["root"]
            tokens = list(CENSUS["scan"]((l4v / root).read_text()))
        else:
            root, = [file for file, rows in external.items() if any(
                token.kind == "word" and token.value == "session" and rows[index + 1].value == session
                for index, token in enumerate(rows[:-1]))]
            tokens = external[root]
        block = ROOT_OPTIONS["root_block"](tokens, session)
        result[session] = dict(presentation_options(block), root=root)
    assert not any(row["would_build_pdf"] for row in result.values())
    assert result["Word_Lib"]["effective_document"] == "pdf"
    assert result["HOL-Analysis"]["effective_document"] == "false"
    assert result["HOL-Analysis"]["effective_variants"]
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("isabelle_source_projection", type=Path)
    parser.add_argument("l4v", type=Path)
    args = parser.parse_args()
    evidence = syntax_evidence(read_sources(args.isabelle_source_projection))
    report = rows(args.isabelle_source_projection, args.l4v)
    print(json.dumps({"source_evidence_lines": evidence, "first_run_listed_sessions": report,
                      "static_predicted_pdf_sessions": 0, "retry_sessions_executed_here": 0},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
