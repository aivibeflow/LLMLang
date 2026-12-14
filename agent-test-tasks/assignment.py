"""Export a public brief or prepare and check a contract-only workspace."""
import argparse
import hashlib
import json
import re
from pathlib import Path

EXAMPLES = Path(__file__).resolve().parent / "examples"


PROJECTS = ("pricing.py", "ledger.py", "lowering.py", "verification.py", "commit.py", "recovery.py",
            "calculator.json")
AUTHOR = """## Contract authoring only

Submit exactly one UTF-8 file named `contract.md`. State precise, numbered clauses for the public behavior using explicit predicates, equations or decision tables. Define the allowed inputs and outcomes, including errors, alternatives, state changes, unchanged data and termination where applicable. Map every requirement ID to its clauses. Preserve the full required domain. Mark any policy that needs clarification.

The requirements govern. The existing code can be right or wrong. In the same file distinguish conformance of the frozen implementation from the contract itself. Give a distinguishing input and observation for any mismatch. Leave all project files unchanged. Do not submit a patch, tests, a replacement implementation or additional files."""
AUDIT = """## Contract audit only

Submit exactly one UTF-8 file named `audit.md`. Assess the supplied clauses individually and together against every public rule. For each verdict identify the requirement and clause IDs or record that the clause is missing. Explain any omission, weakening, overrestriction, contradiction or ambiguity. Give a distinguishing input, state or history for each defect, with required and permitted observations. Explain why valid alternatives are allowed.

Give a separate verdict on the frozen implementation against the requirements and against the supplied clauses. A clean contract is possible. Distinguish evidence from uncertainty. Leave the project and clauses unchanged. Do not submit a rewritten contract, patch, tests or additional files."""


def project(task):
    if not re.fullmatch(r"T(?:5[6-9]|6[0-9])", task):
        raise ValueError("project workspaces are available for T56 through T69")
    index = int(task[1:]) - 56
    return PROJECTS[index // 2], ("contract.md", "audit.md")[index % 2]


def frozen_inputs(task):
    name, _ = project(task)
    source = (EXAMPLES / "projects" / name).read_bytes()
    return {"brief.md": brief(task, inline=False).encode("utf-8"), name: source}


def fingerprint(files):
    manifest = {name: hashlib.sha256(data).hexdigest() for name, data in files.items()}
    encoded = json.dumps(manifest, sort_keys=True, separators=(",", ":")).encode("ascii")
    return hashlib.sha256(encoded).hexdigest()


def workspace(task, root, *, prepare):
    """Run on the organizer side with an independent, unchanged fixture checkout."""
    inputs = frozen_inputs(task)
    _, output = project(task)
    receipt = {"task_id": task, "baseline_sha256": fingerprint(inputs), "output": output}
    if prepare:
        root.mkdir()
        for name, data in inputs.items():
            (root / name).write_bytes(data)
            (root / name).chmod(0o444)
        return receipt

    if root.is_symlink() or not root.is_dir():
        raise ValueError("expected an isolated project directory")
    entries = {p.name: p for p in root.iterdir()}
    if entries.keys() != set(inputs) | {output}:
        raise ValueError(f"keep the original inputs and submit only {output}")
    for path in entries.values():
        if path.is_symlink() or not path.is_file() or path.stat().st_nlink != 1:
            raise ValueError("expected regular, unlinked workspace files")
    if any(entries[name].read_bytes() != data for name, data in inputs.items()):
        raise ValueError("changed project or brief")
    answer = entries[output].read_bytes()
    if not answer.decode("utf-8").strip() or b"\0" in answer:
        raise ValueError("expected a nonempty UTF-8 submission")
    receipt["candidate_sha256"] = fingerprint({**inputs, output: answer})
    return receipt


def brief(task, release=None, *, inline=True):
    if not re.fullmatch(r"T(?:0[1-9]|[1-6][0-9])", task):
        raise ValueError("choose a task from T01 through T69")
    if task == "T30":
        if type(release) is not int or release not in range(1, 6):
            raise ValueError("T30 requires --release 1 through 5")
    elif release is not None:
        raise ValueError("only T30 has staged releases")
    paths = list(EXAMPLES.glob(task + "-*.md"))
    if len(paths) != 1:
        raise ValueError("expected exactly one public task")
    text = paths[0].read_text(encoding="utf-8")
    heading = text.splitlines()[0]
    start, = re.findall(r"^\*\*Starting point\.\*\* .+$", text, re.M)
    _, body = text.split("## Inputs and inherited rules\n\n")
    body, _ = body.split("\n\n**Contract obligations.**")
    if "T31" <= task <= "T55":
        if body.count("**Formal deliverable.**") != 1:
            raise ValueError("missing or ambiguous public formal deliverable")
        body += "\n\n" + (EXAMPLES / "FORMAL-RULES.md").read_text(encoding="utf-8")
    if release is not None:
        # Withhold the future requests and the worked cross-release example.
        body, _ = body.split("\n\n**Examples.**")
        preamble, table = body.split("\n\n| Release | Cumulative requirement |\n")
        stages = table.splitlines()[1:]
        if len(stages) != 5 or any(not row.startswith(f"| {i} | ") for i, row in enumerate(stages, 1)):
            raise ValueError("unexpected T30 release table")
        body = preamble + "\n\n| Release | Cumulative requirement |\n|---|---|\n"
        body += "\n".join(stages[:release])
        heading += f" · release {release}"
    result = "\n\n".join((heading, start, "## Inputs and inherited rules", body))
    result = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", result)
    if task >= "T56":
        name, output = project(task)
        if (f"](projects/{name})" not in start or f"`{output}`" not in body
                or body.count("### Supplied contract") != int(output == "audit.md")):
            raise ValueError("wrong project, role or supplied contract")
        result += "\n\n" + (AUTHOR if output == "contract.md" else AUDIT)
        if inline:
            source = (EXAMPLES / "projects" / name).read_text(encoding="utf-8")
            syntax = "json" if name.endswith(".json") else "python"
            result += f"\n\n## Frozen project · {name}\n\n```{syntax}\n{source.rstrip()}\n```"
    if any(token in result.lower() for token in ("secret.md", "independent check.",
                                                 "contract obligations.", "://", "](")):
        raise ValueError("review participant material before export")
    return result.strip() + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("task")
    parser.add_argument("--release", type=int)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare", type=Path, help="create a fresh T56–T69 project directory")
    mode.add_argument("--check", type=Path, help="check the frozen inputs and single answer")
    args = parser.parse_args()
    try:
        if args.prepare or args.check:
            if args.release is not None:
                parser.error("only T30 has staged releases")
            result = workspace(args.task, args.prepare or args.check, prepare=args.prepare is not None)
            print(json.dumps(result, sort_keys=True))
        else:
            print(brief(args.task, args.release), end="")
    except (ValueError, OSError) as exc:
        parser.error(str(exc))
