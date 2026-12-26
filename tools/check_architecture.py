"""Check decision indexes and selected native format contracts against the checkout."""
import argparse
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
BEGIN = "<!-- begin ADR list -->"
END = "<!-- end ADR list -->"

# Supporting designs for ADR-073/074/075 live beside the numbered decisions.
# A broad filename prefix would also hide misspelled or misfiled ADRs.
IMPLEMENTATION_NOTES = {
    "implementation-073-075-ast.md",
    "implementation-073-075-float-equivalence-oracle.md",
    "implementation-073-075-migration-algorithm.md",
    "implementation-073-075-migration-inventory.md",
    "implementation-073-075-sequences-loop-family.md",
    "implementation-073-075-unified-profile.md",
}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def decisions(directory):
    records = {}
    for path in sorted(directory.glob("*.md")):
        if path.name == "README.md":
            continue
        header = path.read_text(encoding="utf-8").split("\n## ", 1)[0]
        # The review packet records independent choices under ADR-059.
        # Only the numbered ADRs belong to the decision indexes.
        if path.name == "proposal-059-linux-application-roles.md":
            require(header.startswith("# Review proposal for twelve Linux application calls under ADR-059\n")
                    and not re.search(r"^- \*\*Status:?\*\*|^# ADR-", path.read_text(encoding="utf-8"), re.M),
                    f"{path}: expected the Linux application review packet, not a decision")
            continue
        if path.name in IMPLEMENTATION_NOTES:
            require(header.startswith(("# ADR-073/074/075 implementation design — ",
                                       "# Implementation design: the float equivalence oracle (ADR-073/074/075)"))
                    and not re.search(r"^- \*\*Status:?\*\*", header, re.M),
                    f"{path}: expected an implementation note, not a decision")
            continue
        title = re.match(r"# (ADR-(\d{3,})(?: — |: ).+)", header)
        require(title and path.name.startswith(title[2] + "-"), f"{path}: title/file ID mismatch")
        number = title[2]
        require(number not in records, f"{path}: duplicate ADR-{number}")
        statuses = re.findall(r"^- \*\*Status:?\*\* (?:— )?(.+)$", header, re.M)
        require(len(statuses) == 1, f"{path}: expected one Status line")
        status = statuses[0].rstrip(".")
        require(re.match(r"^(Accepted|Proposed|Rejected|Superseded|Deprecated|Withdrawn|Draft)\b", status),
                f"{path}: unrecognized status {status}")
        accepted = re.search(r"^- \*\*Accepted:?\*\* (?:— )?(\d{4}-\d\d-\d\d)$", header, re.M)
        if accepted and status.startswith("Accepted") and not status.startswith("Accepted on "):
            status = f"Accepted on {accepted[1]}" + status[len("Accepted"):]
        records[number] = f"- [{title[1]}](adr/{path.name}) — {status}."
    require(records, "no architecture decisions found")
    return [records[n] for n in sorted(records, key=int)]


def render_list(text, records, rfc):
    require(text.count(BEGIN) == text.count(END) == 1, "expected one marked ADR list")
    before, rest = text.split(BEGIN)
    _, after = rest.split(END)
    outside = before + after
    if rfc:
        require(before.count("\n## Sources\n") == 1, "ADR list must be in RFC Sources")
        body, sources = outside.split("\n## Sources\n", 1)
        sources, _, tail = sources.partition("\n## ")
        for target in re.findall(r"\]\((?:\./)?adr/([^\n)]*)", sources):
            require(target.partition("#")[0] in IMPLEMENTATION_NOTES, "ADR link outside generated list")
        outside = body + tail
    require(not re.search(r"\]\((?:\./)?adr/", outside), "ADR link outside generated list")
    return before + BEGIN + "\n" + "\n".join(records) + "\n" + END + after


def profile_matrix(doc, source, versions):
    """Match the historical wire names and keep the edition-keyed profile unnamed."""
    arms = re.search(r'impl WireProfile\s*\{.*?fn name\(self\)[^{]+\{\s*match self\s*\{([^}]+)\}', source, re.S)
    require(arms, "missing WireProfile::name")
    mappings = re.findall(r'^\s*Self::(\w+)\s*=>\s*"([^"]*)"', arms[1], re.M)
    names = []
    for variant, name in mappings:
        if variant == "Unified":
            require(name == "", "WireProfile::Unified must have no fixed wire name")
            require(re.search(r"if profile == language_version\s*\{\s*return Ok\(Self::Unified\)", source)
                    and "`profile` equals its `language_version`" in doc,
                    "WireProfile::Unified must select by language edition")
        else:
            require(re.fullmatch(r"V\d+", variant) and name == f"llmlang.spg.tables.{variant.lower()}",
                    f"WireProfile::{variant} has an unexpected wire name")
            names.append(name)
    variants = re.search(r'enum WireProfile\s*\{([^}]+)\}', source)
    require(variants and sorted(re.findall(r"\b(\w+)\s*,", variants[1])) == sorted(v for v, _ in mappings),
            "WireProfile::name must cover every wire profile")
    rows = re.findall(r"^\| `(llmlang\.spg\.tables\.v\d+)` \| (.*?) \| (.+) \|$", doc, re.M)
    require(names and sorted(names) == sorted(row[0] for row in rows),
            "repository profiles differ from WireProfile::name")
    editions = dict(re.findall(r'pub const (\w+_LANGUAGE_VERSION): &str = "([0-9.]+)"', versions))
    exact = editions["EXACT_LAYOUTS_LANGUAGE_VERSION"]
    callback = editions["CALLABLE_EFFECTS_LANGUAGE_VERSION"]
    expected = {"v15": f"Supported editions except `{exact}`", "v16": f"`{exact}`",
                "v17": f"`{callback}`"}
    for name, eligibility, _ in rows:
        require(eligibility == expected.get(name.rsplit(".", 1)[1]),
                f"{name}: check edition mapping and update the matrix checker")
    return rows


def runtime_contract(doc, source):
    inputs = re.search(r"let runtime\s*=\s*hash\(&\[(.*?)\]\)", source, re.S)
    require(inputs, "missing primitive runtime digest input list")
    names = re.findall(r'include_str!\("([^"]+)"\)', inputs[1])
    domain = re.search(r'"(llmlang-primitive-runtime/v\d+)"', inputs[1])
    require(domain and names and f"The first element is `{domain[1]}`" in doc,
            "runtime digest domain missing or out of date")
    manifest = "\n".join(f"{i}. `{name}`" for i, name in enumerate(names, 1))
    require("\n" + manifest + "\n\n" in doc, "runtime digest inputs or ordering changed")
    fields = re.search(r"struct FloatingProviderContract\s*\{([^}]+)\}", source)
    require(fields, "missing typed floating provider entry")
    keys = re.findall(r"^\s*(\w+)\s*:", fields[1], re.M)
    order = ", ".join(f"`{key}`" for key in keys)
    require(keys and "declaration order " + order + "." in " ".join(doc.split()),
            "guarded provider field order differs from Rust")


def changed_together(paths):
    if any(p.startswith("draft/adr/") and p.endswith(".md") for p in paths):
        require("draft/RFC.md" in paths, "an ADR change requires an accompanying RFC update")


def check(root, write=False):
    draft = root / "draft"
    records = decisions(draft / "adr")
    for filename in ("ARCHITECTURE-DECISIONS.md", "RFC.md"):
        path = draft / filename
        text = path.read_text(encoding="utf-8")
        generated = render_list(text, records, filename == "RFC.md")
        if generated != text:
            require(write, f"{filename}: stale ADR list, run python3 tools/check_architecture.py --write")
            path.write_text(generated, encoding="utf-8")

    def read(path):
        return (draft / path).read_text(encoding="utf-8")

    rfc = read("RFC.md")
    codecs = read("src/library/record.rs")
    versions = read("src/library/language_version.rs")
    matrix = profile_matrix(read("adr/030-per-table-package-dumps.md"), codecs, versions)
    require(profile_matrix(rfc, codecs, versions) == matrix, "RFC and ADR-030 profile matrices differ")
    primitives = read("src/server/primitive_contracts.rs")
    for doc in (read("adr/040-native-primitive-contracts.md"), rfc):
        runtime_contract(doc, primitives)
    print(f"Checked {len(records)} ADRs, {len(matrix)} named repository profiles and runtime digest inputs.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="refresh only the two marked ADR lists")
    parser.add_argument("--base", help="PR base commit to compare with the checked-out merge result")
    args = parser.parse_args()
    try:
        if args.base:
            require(re.fullmatch(r"[a-f0-9]{40}|[a-f0-9]{64}", args.base), "expected a full base SHA")
            paths = subprocess.check_output(
                ["git", "diff", "--name-only", "--no-renames", "-z", args.base, "HEAD", "--", "draft/"],
                cwd=ROOT,
            ).decode("utf-8", "surrogateescape").split("\0")
            changed_together(paths)
        check(ROOT, args.write)
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        print(f"Architecture consistency check failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
