"""Compare four visible-material review arms on both pinned requirement corpora."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
ARMS = tuple(PROTOCOL["design"]["methods"])
LANG = Path("research/language-design/RT-02")
ORDER = LANG / "RECONSTRUCTION-ROUNDTRIP-01"
REVIEW = LANG / "CONTROLLED-REVIEW-01"
WITHDRAWAL = LANG / "WITHDRAWAL-ROUNDTRIP-01"
SOURCE = Path("research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/cases/CF-006-bank-withdrawal.md")
EVENT_TIMES = (None, *range(10))
ORDER_DOMAIN = tuple(product(("retail", "wholesale"), ("failed", "succeeded"), EVENT_TIMES, EVENT_TIMES))
WITHDRAWAL_DOMAIN = tuple(product(range(-2, 7), range(-2, 7), (False, True), range(-10, 11)))


def encode(value):
    """Preserve packet bytes for a repeated exact timed input."""
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def safe_packet(identifiers, excerpt, refs):
    """Attach only published reference names and their exact excerpts."""
    return {name: [[ref, excerpt.get(ref)] for ref in values]
            for name, values in zip(identifiers, refs, strict=True)}


def order_cases(repo):
    """Prepare cases from the earlier exact controlled-language and typed fixture."""
    source = runpy.run_path(str(repo / ORDER / "run.py"))
    original = json.loads((repo / ORDER / "evidence.json").read_bytes())["results"]
    corpus = json.loads((repo / ORDER / "corpus.json").read_bytes())
    panel = runpy.run_path(str(repo / REVIEW / "study.py"))["SCENARIOS"]
    excerpts = corpus["source_fragments"]
    policy = {key: excerpts[key] for key in ("intent", "operator", "clock", "exception")}
    for name, contents, label, _ in source["cases"](corpus["clauses"]):
        archive = original[name]
        assert archive["status"] == label
        lines = archive.get("observed_lines", archive["rendered"].get("lines"))
        complete = name != "incomplete-trace"
        model = {row["id"]: row for row in source["semantic_payload"](contents)}
        scenarios = [[list(row), source["allows"](model, row)] for row in panel] if lines is not None else []
        references = safe_packet([row["id"] for row in contents], excerpts, [row["refs"] for row in contents])
        yield name, label, {"policy": policy, "prose": lines, "complete": complete}, scenarios, references


def withdrawal_cases(repo):
    """Use the exact printed withdrawal variants and separate reference faults."""
    source = runpy.run_path(str(repo / WITHDRAWAL / "check.py"))
    archived = json.loads((repo / WITHDRAWAL / "evidence.json").read_bytes())["cases"]
    source_line = next(line[2:] for line in (repo / SOURCE).read_text().splitlines() if line.startswith("> An operation"))
    sentences = re.split(r"(?<=\.) ", source_line)
    assert len(sentences) == 3
    excerpts = dict(zip(("1", "2", "3"), sentences, strict=True))
    excerpts["unapproved"] = "Unapproved alternative: require the amount to be less than the old balance."
    panel = PROTOCOL["design"]["withdrawalPanelScaledIntegers"]
    for name, item in archived.items():
        count = item["rendered_against_source"]
        label = "DIFFERENT" if count["newly_admitted"] or count["newly_forbidden"] else "ELIGIBLE"
        model = source["ITEMS"][name]
        assert encode(model) == encode(item["input"])
        scenarios = [[row, source["admits"](model, *row)] for row in panel]
        refs = [[str(ref)] if ref is not None else [] for ref in item["source_sentence_by_clause"]]
        references = safe_packet([str(index) for index in range(len(refs))], excerpts, refs)
        base = {"policy": dict(zip(("1", "2", "3"), sentences, strict=True)),
                "prose": item["rendered"], "complete": True}
        yield name, label, base, scenarios, references
        if name == "baseline":
            for variant, altered in (("missing-reference", []), ("dangling-reference", ["ghost"]),
                                     ("conflicting-reference", ["1", "unapproved"])):
                changed = dict(references) | safe_packet(["0"], excerpts, [altered])
                yield variant, "UNKNOWN", base, scenarios, changed
            malformed = dict(base) | {"prose": ["The operation succeeds regularly.", *base["prose"][1:]]}
            yield "malformed-prose", "UNKNOWN", malformed, scenarios, references


def order_expected(row):
    """Evaluate the fixed source policy over complete admitted traces."""
    group, status, confirmation, _ = row
    return group == "wholesale" or (confirmation is None if status == "failed" else confirmation in range(6))


def order_admits(clauses, row):
    """Interpret decoded rows from action timing without accessing the typed fixture."""
    group, status, confirmation, notification = row
    for clause in clauses:
        if clause["condition"] != status or clause["scope"] not in (group, "all"):
            continue
        instant = confirmation if clause["action"] == "confirmation" else notification
        start = 2 * (clause["origin"] == "reservation observation")
        last = 9 if clause["deadline"] is None else start + clause["deadline"]
        within = instant is not None and start <= instant <= last
        if (clause["mode"] == "require") != within:
            return False
    return True


def withdrawal_expected(row):
    """Compute the frozen imperative withdrawal result without the typed evaluator."""
    old, amount, success, new = row
    permitted = 0 < amount <= old
    return (success, new) == (permitted, old - amount if permitted else old)


def withdrawal_admits(clauses, row):
    """Interpret small decoded clauses over scaled exact integers."""
    old, amount, success, new = row
    for clause in clauses:
        match clause:
            case ("success", relation, lower, upper):
                lower_ok = amount > 0 or (lower == "inclusive" and amount == 0)
                upper_ok = amount < old or (upper == "inclusive" and amount == old)
                condition = lower_ok and upper_ok
                if condition != success and (
                    relation == "iff" or (relation == "necessary" and success)
                    or (relation == "sufficient" and condition)
                ):
                    return False
            case ("post", when, operation):
                if success == when and new != {"subtract": old - amount, "amount": amount, "preserve": old}[operation]:
                    return False
            case ("nonnegative",):
                if old < 0:
                    return False
            case _:
                raise AssertionError(clause)
    return True


def reference_status(packet, family, original, clauses):
    """Check mapped source fragments only if the view actually contains them."""
    if "references" not in packet:
        return "not-supplied"
    observed = packet["references"]
    if family == "timed-order":
        required = {"deadline": ({"intent"}, {"operator"}, {"clock", "clock-copy"}),
                    "exception": ({"operator"}, {"exception"})}
        names = tuple(clauses)
        approved = frozenset(original["authorized_fragments"])
        exact = original["source_fragments"]
    else:
        ids = {("success",): "1", ("post", True): "2", ("post", False): "3"}
        names = tuple(map(str, range(len(clauses))))
        required = {key: ({ids.get(clause[:2] if clause[0] == "post" else clause[:1])},)
                    for key, clause in zip(names, clauses, strict=True)}
        approved = frozenset(packet["policy"])
        exact = packet["policy"]
    if set(observed) != set(names):
        return "unmapped-clauses"
    for name in names:
        references = observed[name]
        labels = {key for key, _ in references}
        if len(labels) != len(references) or not all(key in approved and exact.get(key) == excerpt
                                                    for key, excerpt in references):
            return "invalid-reference"
        if name not in required or any(not labels & group for group in required[name]):
            return "missing-reference"
    return "complete"


def judge(packet_bytes, family, parsers, order_source):
    """Review the identical common material plus whichever panels were supplied."""
    packet = json.loads(packet_bytes)
    if not packet["complete"]:
        return {"decision": "CLARIFY", "reason": "incomplete-observation"}
    prose = packet["prose"]
    if not prose:
        return {"decision": "CLARIFY", "reason": "unavailable-prose"}
    try:
        if family == "timed-order":
            mapping = parsers[0](prose)
            if not mapping:
                return {"decision": "CLARIFY", "reason": "unparsed-prose"}
            clauses = tuple(mapping.values())
            names = mapping
            domain, expected, admits = ORDER_DOMAIN, order_expected, order_admits
        else:
            clauses = tuple(map(parsers[1], prose))
            names = clauses
            domain, expected, admits = WITHDRAWAL_DOMAIN, withdrawal_expected, withdrawal_admits
    except ValueError:
        return {"decision": "CLARIFY", "reason": "unparsed-prose"}

    scenario_source = None
    scenario_rendering = None
    for row, reported in packet.get("scenarios", ()):
        if scenario_source is None and reported != expected(row):
            scenario_source = row
        if scenario_rendering is None and reported != admits(clauses, row):
            scenario_rendering = row
    prose_witness = next((row for row in domain if expected(row) != admits(clauses, row)), None)
    references = reference_status(packet, family, order_source, names)
    facts = {"scenario_source": scenario_source, "scenario_rendering": scenario_rendering,
             "prose_witness": prose_witness, "references": references}
    if scenario_rendering is not None and scenario_source is None:
        return facts | {"decision": "REJECT", "reason": "prose-model-disagreement"}
    if scenario_source is not None or prose_witness is not None:
        return facts | {"decision": "REJECT", "reason": "source-disagreement"}
    if references not in ("complete", "not-supplied"):
        return facts | {"decision": "CLARIFY", "reason": references}
    return facts | {"decision": "ACCEPT", "reason": "matched-visible-material"}


def pins(repo):
    """Verify all source bytes used by the fixture producers and the oracle."""
    paths = [REVIEW / name for name in ("study.py", "protocol.json", "dry-run.json")]
    paths += [ORDER / name for name in ("run.py", "corpus.json", "evidence.json", "render.py")]
    paths += [WITHDRAWAL / name for name in ("check.py", "render.py", "evidence.json")]
    paths.append(SOURCE)
    identities = {}
    for path in paths:
        raw = subprocess.check_output(["git", "-C", repo, "show", f"{PROTOCOL['baseline']}:{path}"])
        assert raw == (repo / path).read_bytes(), path
        identities[str(path)] = sha256(raw).hexdigest()
    return identities


def prepares(repo):
    """Match exact views and keep the ground-truth dispositions outside the packets."""
    work = []
    for family, cases in (("timed-order", order_cases(repo)), ("withdrawal", withdrawal_cases(repo))):
        for name, answer, base, panel, links in cases:
            for arm in ARMS:
                packet = dict(base)
                if "scenarios" in arm:
                    packet["scenarios"] = panel
                if "provenance" in arm:
                    packet["references"] = links
                assert {k: packet[k] for k in base} == base and set(base) == {"prose", "policy", "complete"}
                work.append((family, name, answer, arm, encode(packet)))
    assert len(work) == (19 + 14) * 4
    return work


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repo", type=Path)
    parser.add_argument("--timing", type=Path, required=True)
    args = parser.parse_args()
    repo = args.repo.resolve()
    source_digests = pins(repo)
    order_source = json.loads((repo / ORDER / "corpus.json").read_bytes())
    order_decoder = runpy.run_path(str(repo / ORDER / "run.py"))["decode"]
    withdrawal_decoder = runpy.run_path(str(repo / WITHDRAWAL / "check.py"))["parse"]
    parsers = order_decoder, withdrawal_decoder
    work = prepares(repo)
    held = []
    for family, name, answer, arm, packet in work:
        result = judge(packet, family, parsers, order_source)
        held.append({"family": family, "case": name, "answer": answer, "arm": arm,
                     "packet": json.loads(packet), "packet_sha256": sha256(packet).hexdigest(), **result})
    samples = [[] for _ in held]
    for iteration in range(17):
        # Rotate across arms and cases, reversing direction on alternating passes.
        start = (iteration * 19) % len(work)
        index_order = [((start + (-1 if iteration % 2 else 1) * index) % len(work))
                       for index in range(len(work))]
        for index in index_order:
            family, _, _, _, packet = work[index]
            start_ns = perf_counter_ns()
            result = judge(packet, family, parsers, order_source)
            samples[index].append(perf_counter_ns() - start_ns)
            assert all(held[index][key] == value for key, value in result.items())
    args.timing.write_bytes(encode({"clock": "perf_counter_ns", "rounds": 17, "samples": samples,
                                    "system": platform.system(), "machine": platform.machine(),
                                    "python": platform.python_version()}) + b"\n")
    print(json.dumps({"baseline": PROTOCOL["baseline"], "source_digests": source_digests,
                      "protocol_sha256": sha256((HERE / "protocol.json").read_bytes()).hexdigest(),
                      "cells": held}, sort_keys=True, ensure_ascii=False, separators=(",", ":")))


if __name__ == "__main__":
    main()
