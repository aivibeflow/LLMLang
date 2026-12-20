"""Check the verification decision crosswalk in the checkout against its reviewed inputs."""

from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RECOMMENDATIONS = HERE / "ARCHITECTURE-RECOMMENDATIONS.md"
EARLIER = "aaab501bb20ff93c700e1e08a3060ff61a486558"
HISTORICAL_DECISIONS = (
    "draft/adr/014-git-semantic-merge.md", "draft/adr/015-toolchain-server-semantic-api.md",
    "draft/adr/018-formal-verification-backends.md", "draft/adr/020-immutable-objects-and-implhash-calls.md",
    "draft/adr/024-package-directory-and-protobuf-dumps.md", "draft/adr/030-per-table-package-dumps.md",
    "draft/adr/039-unified-compilation-and-contract-verification.md", "draft/adr/061-exact-package-dependency-versions.md",
    "draft/adr/076-target-profile-capability-bitset.md",
)


def git(*args):
    """Read published architecture inputs from the main branch history."""
    return subprocess.check_output(["git", "-C", ROOT, *args], text=True, timeout=30)


REVIEW = "6cde2554e638bd9cd9027eb991c2488b218580ee"
DECISIONS = {
    "018": ("018-formal-verification-backends.md", "Accepted"),
    "037": ("037-scalar-contract-language.md", "Accepted"),
    "040": ("040-native-primitive-contracts.md", "Accepted"),
    "082": ("082-native-verification-ir-and-vcg.md", "Accepted"),
    "083": ("083-self-hosted-sat-smt-and-certified-proof-checking.md", "Accepted"),
    "084": ("084-sel4-x64-end-to-end-verification.md", "Proposed"),
}


def require(condition, message):
    """Stop on missing or ambiguous authority, including under optimized Python."""
    if not condition:
        raise ValueError(message)


VER_RANGES = (
    "2906–2914", "2906–2914, 2916–2921", "2916–2921", "2910–2914, 2920–2921",
    "2906–2910", "2923–2931", "2923–2929, 2933–2942", "2940–2942",
    "2918–2921, 2923–2931", "2933–2939", "2923–2931", "2916–2918, 2959–2967",
)


def review_ranges(report, rfc, decision):
    """Bind each reviewed VER requirement to the recorded spans in the pinned RFC."""
    ids = re.findall(r"^\| (VER-ARCH-\d+) \|", decision, re.M)
    require(ids == [f"VER-ARCH-{i:03}" for i in range(1, 13)], "VER roster changed")
    rows = re.findall(r"^\| (VER-ARCH-\d+) \| ([^|]+) \| \S", report, re.M)
    require(rows == list(zip(ids, VER_RANGES)), "VER crosswalk mismatch")
    lines = rfc.splitlines()
    for _, ranges in rows:
        for span in ranges.split(", "):
            start, end = map(int, span.split("–"))
            require(1 <= start <= end <= len(lines) and lines[start - 1] and lines[end - 1],
                    f"empty or invalid RFC span {span}")


def review(plan, recommendations, rfc, decisions):
    """Check status, amendment direction, exact solver requirements and question links."""
    questions = re.findall(r"^#### [\d.]+ (LL-\d+) ", plan, re.M)
    rows = re.findall(r"^\| \*\*(LL-\d+)\*\*(.*)$", recommendations, re.M)
    require(len(set(questions)) == 29 and sorted(questions) == sorted(dict(rows))
            and len(rows) == 29, "LL question coverage changed")
    for number, (name, status) in DECISIONS.items():
        statuses = re.findall(r"^- \*\*Status\*\* — (.+)$", decisions[number], re.M)
        require(statuses == [status], f"ADR-{number} status changed")
        citations = [line for line in rfc.splitlines() if line.startswith(f"- [ADR-{number} ")]
        require(len(citations) == 1 and f"](adr/{name}) — {status}" in citations[0],
                f"RFC source for ADR-{number}")
        require(f"](../../../draft/adr/{name})" in recommendations, f"missing ADR-{number}")
    require("**Amends** — [ADR-018](018-formal-verification-backends.md)" in decisions["082"]
            and "[ADR-082](082-native-verification-ir-and-vcg.md) supersedes the Boogie-first"
            in decisions["018"], "generator amendment")
    for key in ("037", "040"):
        require("[ADR-082](082-native-verification-ir-and-vcg.md)" in decisions[key],
                f"missing ADR-082 migration reference in ADR-{key}")
    citations_by_row = {
        "LL-019": ("040",), "LL-028": ("018", "037", "082", "083"), "LL-030": ("083",),
    }
    for question, numbers in citations_by_row.items():
        for number in numbers:
            require(f"](../../../draft/adr/{DECISIONS[number][0]})" in dict(rows)[question],
                    f"{question} missing ADR-{number}")
    for phrase in ("The target scalar proof route uses the native VCG and direct SMT adapters.",
                   "The native VCG must preserve that trust boundary",
                   "LLMLang owns the versioned typed Verification IR",
                   "The current Boogie/Z3 scalar route and required CI remain a legacy",
                   "The proposed RT-38 extension"):
        require(phrase in rfc, f"review RFC passage: {phrase}")
    pattern = r"^\| SMT-ARCH-(\d+) \| (.*)$"
    rules = re.findall(pattern, decisions["083"], re.M)
    require([key for key, _ in rules] == [f"{i:03}" for i in range(1, 17)]
            and rules == re.findall(pattern, rfc, re.M), "SMT requirement mismatch")


def main():
    """Compare the working recommendations and plan to immutable decision and RFC blobs."""
    paths = ["draft/RFC.md", *(f"draft/adr/{name}" for name, _ in DECISIONS.values())]
    require(git("rev-parse", f"{EARLIER}:draft/RFC.md").strip()
            == "4a207c36c2676fa2657f0e86caa4bc2d1dd93374", "earlier RFC changed")
    for path in HISTORICAL_DECISIONS:
        decision = git("show", f"{EARLIER}:{path}")
        require(re.search(r"^[-*]?[ \t]*\*\*Status:?\*\*[ \t]*(?:[:—][ \t]*)?Accepted",
                          decision, flags=re.MULTILINE), f"earlier status changed for {path}")
    changed = git("diff", "--name-only", EARLIER, REVIEW, "--", "draft/adr")
    require(sorted(changed.splitlines()) == sorted(paths[1:]), "changed decision inventory")
    docs = {path: (ROOT / path).read_bytes() for path in paths}
    for path, data in docs.items():
        require(data == git("show", f"{REVIEW}:{path}").encode(), f"renew review for {path}")
    decisions = {key: docs[f"draft/adr/{name}"].decode() for key, (name, _) in DECISIONS.items()}
    report = HERE / "PLAN-RECONCILIATION.md"
    review_ranges(report.read_text(), docs["draft/RFC.md"].decode(), decisions["082"])
    review((ROOT / "PLAN.md").read_text(), RECOMMENDATIONS.read_text(),
           docs["draft/RFC.md"].decode(), decisions)
    print(f"{REVIEW}: 29 LL rows, 5 accepted decisions, 1 proposal, 12 VER mappings, 16 matching SMT rows")


if __name__ == "__main__":
    main()
