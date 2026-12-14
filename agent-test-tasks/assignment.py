"""Write a participant brief to stdout from a reviewed public task file."""
import argparse
import re
from pathlib import Path

EXAMPLES = Path(__file__).resolve().parent / "examples"


def brief(task, release=None):
    if not re.fullmatch(r"T(?:0[1-9]|[1-4][0-9]|5[0-5])", task):
        raise ValueError("choose a task from T01 through T55")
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
    if task > "T30":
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
    if any(token in result.lower() for token in ("secret.md", "independent check.",
                                                 "contract obligations.", "://", "](")):
        raise ValueError("review participant material before export")
    return result.strip() + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("task")
    parser.add_argument("--release", type=int)
    args = parser.parse_args()
    try:
        print(brief(args.task, args.release), end="")
    except (ValueError, OSError) as exc:
        parser.error(str(exc))
