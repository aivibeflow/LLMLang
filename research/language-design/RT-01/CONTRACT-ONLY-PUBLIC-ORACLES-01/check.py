"""Calibrate all seven public author/audit pairs without creating a participant submission."""

from collections import Counter
from functools import cache
from hashlib import sha256
from itertools import accumulate, permutations, product
import json
from pathlib import Path
import platform
import runpy

from calculator import calculator

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROJECTS = ROOT / "agent-test-tasks/examples/projects"


@cache
def project(name):
    """Load the unchanged public Python fixture only in the organizer runner."""
    return runpy.run_path(str(PROJECTS / f"{name}.py"))


def obligation_record(inputs, expected, observed):
    """Serialize a representative obligation with the independent expected observation."""
    return {"input": inputs, "expected": expected, "observed": observed}


def pricing():
    """Check direct helper calls, admitted checkout calls and both legal tie alternatives."""
    code = project("pricing")

    def allowed(subtotal, member):
        """Build all winning labels from the independent public offer table."""
        offers = {"Store": 100 * int(subtotal >= 1000),
                  "Member": min(250, subtotal // 12) if member else 0}
        amount = max(offers.values())
        return {(amount, label) for label in offers if amount and offers[label] == amount} or {(0, "None")}

    direct, quotes, tie_direct, tie_quotes = 0, 0, 0, 0
    for gross, member in product(range(40001), (False, True)):
        expected = allowed(gross, member)
        assert code["rebate"](gross, member) in expected
        direct += 1
        tie_direct += len(expected) == 2
    for unit, count, member in product(range(2001), range(1, 21), (False, True)):
        gross = unit * count
        expected = {(gross - amount, label) for amount, label in allowed(gross, member)}
        assert code["quote"](unit, count, member) in expected
        quotes += 1
        tie_quotes += len(expected) == 2
    assert allowed(1200, True) == {(100, "Store"), (100, "Member")}
    assert (100, "Member") not in allowed(1100, True)
    assert code["rebate"](40000, True) == (250, "Member")
    assert not any(39999 % count == 0 and 39999 // count <= 2000 for count in range(1, 21))
    assert code["rebate"](39999, True) == (250, "Member")
    return {"direct": direct, "quotes": quotes, "direct_positive_ties": tie_direct, "quote_positive_ties": tie_quotes,
            "direct_only_witness": obligation_record((39999, True), (250, "Member"), (250, "Member")),
            "strict_win_control": obligation_record((1100, True), (100, "Store"), (100, "Member")),
            "supplied_clauses": {"C1": "aligned", "C2": "aligned", "C3": "aligned", "C4": "aligned"}}


def ledger():
    """Compare every frozen ledger result with a full-state decision table and isolate clause faults."""
    code = project("ledger")
    entry, state = code["Entry"], code["State"]
    populations = (
        (), (entry(0, 0, 1, 2),), (entry(0, 0, 1, 2), entry(1, 1, 2, 3)),
        (entry(0, 0, 1, 2), entry(1, 1, 2, 3), entry(3, 2, 0, 1)),
    )

    def expected(model, request, fail):
        """Resolve a complete ordered-key decision before applying any frame-preserving effect."""
        key, source, destination, quantity = request
        balance, journal = model
        previous = {row.key: row for row in journal}.get(key)
        if previous is not None:
            return ("Replayed" if previous == request else "Conflict"), model
        ordered = ((source == destination, "SameAccount"), (balance[source] < quantity, "Insufficient"),
                   (balance[destination] + quantity > 10, "Full"), (len(journal) == 3, "JournalFull"),
                   (fail, "WriteFailed"))
        for test, outcome in ordered:
            if test:
                return outcome, model
        new = tuple(value + quantity * (int(i == destination) - int(i == source))
                    for i, value in enumerate(balance))
        return "Posted", state(new, (*journal, request))

    counts, examples = Counter(), {}
    for balances, entries, key, source, destination, quantity, flag in product(
            product((0, 1, 4, 8, 10), repeat=3), populations, range(6), range(3), range(3), range(1, 11),
            (False, True)):
        model = state(balances, entries)
        request = entry(key, source, destination, quantity)
        target = expected(model, request, flag)
        got = code["transfer"](model, request, flag)
        assert target[0] == got[0]
        counts[target[0]] += 1
        if got != target:
            assert target[0] == "WriteFailed" and len(entries) == 2
            assert got[1].journal == entries and sum(got[1].balances) == sum(balances)
            counts["frozen_frame_failures"] += 1
            examples.setdefault("frozen_frame", obligation_record((model, request, flag), target, got))
    # These outputs satisfy the narrowed clauses while contradicting the public rule.
    old = state((4, 2, 9), populations[1])
    examples["C1_same_account"] = obligation_record((old, entry(5, 1, 1, 1), False),
                                                   ("SameAccount", old), "outside supplied domain")
    examples["C2_changed_amount"] = obligation_record((old, entry(0, 0, 1, 3), False),
                                                       ("Conflict", old), ("Replayed", old))
    collision = state((0, 10, 0), ())
    examples["C3_priority"] = obligation_record((collision, entry(5, 0, 1, 1), False),
                                                ("Insufficient", collision), ("Full", collision))
    valid = entry(5, 0, 1, 1)
    examples["C5_uninvolved_balance"] = obligation_record(
        (old, valid, False), expected(old, valid, False), ("Posted", state((3, 3, 10), (*old.journal, valid))))
    examples["C5_journal_prefix"] = obligation_record(
        (old, valid, False), expected(old, valid, False), ("Posted", state((3, 3, 9), (entry(0, 0, 1, 9), valid))))
    return {"observations": sum(counts[key] for key in ("Replayed", "Conflict", "SameAccount", "Insufficient",
                                                        "Full", "JournalFull", "WriteFailed", "Posted")),
            "counts": counts, "witnesses": examples,
            "supplied_clauses": {"C1": "restricts same account", "C2": "omits amount", "C3": "reverses priority",
                                 "C4": "weak frame", "C5": "weak outside balance and journal prefix"}}


def lowering():
    """Compare the frozen lowering using a new signed-byte trace interpreter."""
    code = project("lowering")

    def execute(words, opened):
        """Evaluate signed mathematical additions and collect ordered observations through first failure."""
        state = opened
        log = ()
        for kind, arg in words:
            if kind == "emit":
                log += ((arg, state),)
                continue
            new = state + arg
            if not -128 <= new <= 127:
                return "Overflow", None, log
            state = new
        return "Ok", state, log

    alphabet = (("emit", 0), ("emit", 1), *(("add", delta) for delta in (-128, -127, -1, 0, 1, 126, 127)))
    counts, examples = Counter(), {}
    for length in range(5):
        for program in product(alphabet, repeat=length):
            candidate = code["lower"](program)
            assert candidate == code["lower"](program) and len(candidate) <= len(program)
            assert all(kind == "add" and -128 <= value <= 127 and value != 0 or kind == "emit" and value in (0, 1)
                       for kind, value in candidate)
            counts["programs"] += 1
            for start in range(-128, 128):
                original, altered = execute(program, start), execute(candidate, start)
                counts["observations"] += 1
                if original != altered:
                    assert original[0] == "Overflow"
                    counts["frozen_differences"] += 1
                    examples.setdefault("frozen_changed_failure", obligation_record((program, start), original, altered))
    examples["C1_minus_128"] = obligation_record((("add", -128),), "admitted", "excluded")
    bad = (("add", 1), ("add", -1))
    examples["C3_erased_failure"] = obligation_record((bad, 127), execute(bad, 127), execute((), 127))
    original, reordered = (("emit", 0), ("emit", 1)), (("emit", 1), ("emit", 0))
    examples["C4_same_multiset"] = obligation_record((original, 7), execute(original, 7), execute(reordered, 7))
    retained = (("add", 1), ("add", 2))
    assert all(execute(retained, b) == execute((("add", 3),), b) for b in range(-128, 128))
    examples["C5_legal_unfused"] = obligation_record(retained, "either pass allowed", "unfused forbidden")
    return {"counts": counts, "witnesses": examples,
            "supplied_clauses": {"C1": "omits negative extreme", "C2": "aligned on admitted domain",
                                 "C3": "omits failures", "C4": "loses order and failure prefix",
                                 "C5": "requires unnecessary fusion"}}


def verification():
    """Evaluate exact role, query, premise and checker-path decisions independently."""
    source = project("verification")
    goal, receipt = source["Goal"], source["Receipt"]
    statuses = ("Proved", "Failed", "Unknown", "Unsupported", "Conditional")
    caller = goal("caller", "query-0", "premise-0")
    provider = goal("provider", "query-0", "premise-0")

    def eligible(asked, row, path):
        """Evaluate the two certificate routes with all premise coordinates pinned."""
        same = (asked.role, asked.query, asked.premises) == (row.goal.role, row.goal.query, row.goal.premises)
        return same and row.status == "Proved" and (row.replay_ok if row.certified else path == row.path)

    def expected(asked, rows, path, fresh):
        """Choose the exact first admissible index."""
        available = [index for index, row in enumerate(rows) if eligible(asked, row, path)]
        return ("Proved", min(available)) if available else (fresh, None)

    rows = tuple(receipt(goal(role, query, premises), status, path, cert, replay)
                 for role, query, premises, status, path, cert, replay in product(
                 ("caller", "provider"), ("query-0", "query-1"), ("premise-0", "premise-1"),
                 statuses, ("a", "b"), (False, True), (False, True)))
    cases = Counter()
    for asked, history, fresh in product((caller, provider), product(rows, repeat=2), ("Conditional", "Proved")):
        assert source["resolve"](asked, history, "a", fresh) == expected(asked, history, "a", fresh)
        cases["two_row_resolutions"] += 1
    selected = ((), *((row,) for row in rows))
    for history, c, p in product(selected, statuses, statuses):
        left, right = (expected(which, history, "a", fresh) for which, fresh in ((caller, c), (provider, p)))
        assert source["admit"](caller, provider, history, "a", c, p) == (left, right, left[0] == right[0] == "Proved")
        cases["admissions"] += 1
    witnesses = {
        "omitted_premise": receipt(goal("caller", "query-0", "premise-1"), "Proved", "a", False, False),
        "cross_path_certificate": receipt(caller, "Proved", "b", True, True),
        "failed_replay_at_current_path": receipt(caller, "Proved", "a", True, False),
    }
    last_row = (witnesses["omitted_premise"],) * 7 + (witnesses["cross_path_certificate"],)
    assert source["resolve"](caller, last_row, "a", "Unknown") == expected(caller, last_row, "a", "Unknown")
    cases["qualifying_eighth"] = expected(caller, last_row, "a", "Unknown")[1]
    assert cases["qualifying_eighth"] == 7
    sample = {name: {"row": [vars(row.goal), row.status, row.path, row.certified, row.replay_ok],
                     "policy": expected(caller, (row,), "a", "Unknown"),
                     "supplied_eligible": row.goal.role == caller.role and row.goal.query == caller.query and row.path == "a"}
              for name, row in witnesses.items()}
    assert [sample[name]["policy"][0] for name in witnesses] == ["Unknown", "Proved", "Unknown"]
    return {"counts": cases, "witnesses": sample | {"unknown_provider": {"supplied_admission": True, "policy": False}},
            "supplied_clauses": {"C1": "aligned", "C2": "wrong premise and certificate routes",
                                 "C3": "wrong eligible set inherited", "C4": "nonproved provider admitted"}}


def commit():
    """Independently validate receipt priority, complete SPG subject identities and preserved pins."""
    code = project("commit")
    pin, edit, server, receipt = (code[name] for name in ("Pin", "Edit", "Server", "Receipt"))
    states = [server(history, pin("V", "provider-current"), (edit(1, "candidate-A"), edit(2, "new")))
              for history in (("old",), ("old", "new"), ("old", "old"))]
    counts, examples = Counter(), {}
    for baseline, workspace, fresh in product(states, (0, 1), (False, True)):
        active = baseline.history[-1]
        expected_base = active if fresh else "other"
        selected = baseline.edits[workspace]
        received = [None]
        for different, verdict in product(product((False, True), repeat=6), ("Pass", "Fail", "Unknown")):
            w, b, r, cand, v, s = different
            received.append(receipt(1 - workspace if w else workspace, "absent" if b else expected_base,
                                    edit(selected.revision + int(r), "wrong" if cand else selected.candidate),
                                    pin("W" if v else "V", "provider-old" if s else "provider-current"), verdict))
        for evidence in received:
            subject = (workspace, expected_base, selected, baseline.provider, "Pass")
            if not fresh:
                reply = "Conflict"
            elif evidence is None or evidence.verdict != "Pass":
                reply = "Unverified"
            elif tuple(evidence) != subject:
                reply = "Stale"
            else:
                reply = "Published"
            result = baseline._replace(history=(*baseline.history, selected.candidate)) if reply == "Published" else baseline
            observed = code["commit"](baseline, workspace, expected_base, evidence)
            counts[reply] += 1
            if observed != (reply, result):
                assert reply == "Stale" and observed[0] == "Published"
                assert evidence._replace(provider=baseline.provider) == subject
                counts["frozen_provider_snapshot_differences"] += 1
                examples.setdefault("provider_snapshot", obligation_record((baseline, workspace, expected_base, evidence),
                                                                            (reply, result), observed))
    baseline = states[1]
    valid = receipt(1, "new", baseline.edits[1], baseline.provider, "Pass")
    old_edit = valid._replace(edit=edit(1, valid.edit.candidate))
    raw = code["commit"](baseline, 1, "new", old_edit)
    assert raw == ("Stale", baseline)
    examples["C1_absent"] = obligation_record((baseline, 1, "new", None), ("Unverified", baseline),
                                               "outside supplied domain")
    examples["C3_revision_omitted"] = obligation_record((baseline, 1, "new", old_edit), raw,
        ("Published", baseline._replace(history=(*baseline.history, valid.edit.candidate))))
    published = code["commit"](baseline, 1, "new", valid)
    assert published[0] == "Published" and published[1].history == ("old", "new", "new")
    examples["C5_provider_frame"] = obligation_record((baseline, 1, "new", valid), published,
        ("Published", published[1]._replace(provider=pin("new-binding", "new-snapshot"))))
    return {"counts": counts, "witnesses": examples,
            "supplied_clauses": {"C1": "absent receipt excluded", "C2": "aligned on admitted calls",
                                 "C3": "revision and provider snapshot omitted", "C4": "aligned",
                                 "C5": "provider frame omitted", "C6": "aligned"}}


def recovery():
    """Enumerate atomic publication histories and check a split-witness quantifier fault."""
    body = project("recovery")
    request = body["Request"]

    def publish(log, incoming, stop):
        """Use a key lookup and reconstruct the exact durable prefix and response."""
        if stop == "before":
            return None, log
        old = {item.key: i for i, item in enumerate(log, 1)}.get(incoming.key)
        if old:
            decision = ("Published", old) if log[old - 1] == incoming else ("KeyConflict", len(log))
            saved = log
        elif incoming.base == len(log):
            saved = (*log, incoming)
            decision = ("Published", len(saved))
        else:
            saved, decision = log, ("Conflict", len(log))
        return (None if stop == "after" else decision), saved

    first, second = request("a", 0, "one"), request("b", 0, "two")
    variants = (first, second, request("a", 1, "changed"), request("b", 1, "two"),
                request("a", 0, "two"), request("c", 2, "three"))
    operations = tuple(product(variants, ("none", "before", "after")))
    counts = Counter()
    for uses in product(operations, repeat=3):
        log = ()
        for proposed, stop in uses:
            result, saved = publish(log, proposed, stop)
            assert (result, saved) == body["publish"](log, proposed, stop)
            assert body["recover"](saved) == (len(saved), saved[-1].payload if saved else "root")
            counts["checked_commands"] += 1
            counts["calls_without_reply"] += result is None
            counts["durable_appends"] += len(saved) > len(log)
            log = saved
    log = (first, request("b", 1, "two"))
    replay = publish(log, first, "none")
    assert replay == (("Published", 1), log)
    results = []
    for order in permutations((first, second)):
        log = ()
        per_call = {}
        for item in order:
            response, log = publish(log, item, "none")
            per_call[item.key] = response
        results.append({"order": [item.key for item in order], "replies": per_call, "final": log})
    observations = {"a": ("Published", 1), "b": ("Published", 1)}
    assert all(any(row["replies"][key] == reply for row in results) for key, reply in observations.items())
    assert not any(row["replies"] == observations for row in results)
    return {"counts": counts, "replay_revision": replay, "local_but_no_joint_order": {
        "both_claim": observations, "all_linearizations": results},
        "supplied_clauses": {"C1": "aligned", "C2": "replay revision weakened", "C3": "aligned", "C4": "aligned",
                             "C5": "separate existential witnesses replace a single joint witness"}}


def main():
    """Save exact public source identities, finite counts and independent clause witnesses."""
    results = {"pricing": pricing(), "ledger": ledger(), "lowering": lowering(), "verification": verification(),
               "commit": commit(), "recovery": recovery(), "calculator": calculator(PROJECTS / "calculator.json")}
    sources = [Path(__file__), HERE / "calculator.py", ROOT / "agent-test-tasks/CONTRACT-ONLY.md"]
    sources.extend(PROJECTS / (name + (".json" if name == "calculator" else ".py")) for name in results)
    for number in range(56, 70):
        candidate, = PROJECTS.parent.glob(f"T{number}-*.md")
        sources.append(candidate)
    print(json.dumps({"python": platform.python_version(), "cohorts": results,
                      "sources_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest()
                                         for path in sources}},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
