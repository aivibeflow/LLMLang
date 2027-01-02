"""Check the archived cleanup-loop projection with a bounded state visitor."""
from argparse import ArgumentParser
from dataclasses import asdict, dataclass
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
DIRECTION = Path("research/language-design/RT-03")
OWNED = DIRECTION / "PARSED-OWNERSHIP-CLEANUP-01"
PROCESS = DIRECTION / "PARSED-CLEANUP-PROCESS-BUDGET-01"


class UncoveredSyntax(ValueError):
    """The selected source is outside the checked projection."""


def read_pinned(repo, path):
    old = subprocess.check_output(["git", "-C", repo, "show", f"{PROTOCOL['baseline']}:{path}"])
    assert old == (repo / path).read_bytes(), path
    return old


def canonical(raw):
    return json.loads(raw)["canonicalBody"]


def projection(pattern, source):
    match = re.fullmatch(pattern, re.sub(r"\s+", "", source))
    if match is None:
        raise UncoveredSyntax(source)
    return [int(item) for item in match.groups()]


E = r"owned_paths::event\("
I = r"(\d+)i32"
BUDGET = (
    r"\{letmutfuel=" + I + r";letmuttodo=" + I + r";whiletodo>0i32\{iffuel==0i32\{" + E + I +
    r"\);returnfalse;\}fuel=fuel-1i32;todo=todo-1i32;" + E + I + r"\);\}" + E + I + r"\);true\}"
)
DISPOSE = (
    r"\{" + E + r"self.tag\+" + I + r"\);ifself.tag==" + I + r"\{while" + E + I +
    r"\)==0i32\{\}\}" + E + r"self.tag\+" + I + r"\);\}"
)


@dataclass(frozen=True)
class Result:
    """One stated scope, analyzer budget counter and observed progress prefix."""

    status: str
    inspected: int
    events: tuple[int, ...]
    detail: str


def checked_work(params, cap):
    fuel, todo, exhausted, progress, complete = params
    events = []
    for inspected in range(1, cap + 1):
        if todo == 0:
            return Result("FINITE", inspected, (*events, complete), "work_completed")
        if fuel == 0:
            return Result("FINITE", inspected, (*events, exhausted), "work_limit_reached")
        fuel -= 1
        todo -= 1
        events.append(progress)
    return Result("UNKNOWN", cap, tuple(events), "analyzer_limit_reached")


def checked_dispose(params, tag, cap, observer):
    enter, guarded, poll, leave = params
    if cap < 1:
        return Result("UNKNOWN", 0, (), "analyzer_limit_reached")
    prefix = (tag + enter,)
    if tag != guarded:
        return Result("FINITE", 1, (*prefix, tag + leave), "guard_false")
    if observer is None:
        return Result("UNKNOWN", 1, prefix, "observer_premise_unavailable")
    if observer == "constant_zero":
        if cap < 3:
            return Result("UNKNOWN", cap, prefix, "analyzer_limit_reached")
        return Result("CONDITIONAL_LASSO", 3, prefix, f"repeat_call_{poll}_returns_zero")
    for inspected, outcome in enumerate(observer, 2):
        if inspected > cap:
            return Result("UNKNOWN", cap, prefix, "analyzer_limit_reached")
        if outcome != 0:
            return Result("FINITE", inspected, (*prefix, tag + leave), "observer_released")
    return Result("UNKNOWN", min(cap, len(observer) + 1), prefix, "observer_prefix_exhausted")


def occurrences(trace, part):
    return sum(trace[i:i + len(part)] == list(part) for i in range(len(trace)))


def stdout(value):
    return [int(line) for line in bytes.fromhex(value).splitlines()]


def digest(text):
    return sha256(text.encode()).hexdigest()


def check(repo):
    files = {name: read_pinned(repo, OWNED / f"{name}.body.json") for name in (
        "budget", "dispose", "main", "worker", "cancel", "run_case", "outer", "inner",
        "outer_error", "inner_error", "event",
    )}
    bodies = {name: canonical(raw) for name, raw in files.items()}
    wrapper = canonical(read_pinned(repo, PROCESS / "entry.body.json"))
    observer = read_pinned(repo, PROCESS / "observer.c").decode()
    assert re.search(r"case 4:\s+return 0;\s+case 5:", observer)
    assert re.search(r"case 5:\s+return INT32_MAX;", observer)
    assert re.sub(r"\s+", "", bodies["event"]) == "{owned_paths::event_c(operation)}"
    assert re.findall(r"owned_paths::event\((30[123])i32\);", wrapper) == ["301", "302", "303"]
    assert wrapper.count("owned_paths::legacy_entry()") == 4
    assert "owned_paths::outer(owner, mode)" in bodies["run_case"]
    assert "owned_paths::inner(owner, mode)" in bodies["outer"]
    assert "return owned_paths::outer_error(owner) == -5i32;" in bodies["run_case"]
    assert "owned_paths::inner_error(owner)" in bodies["outer_error"]
    assert "owned_paths::event(5i32) + 1i32" in bodies["inner"]
    assert "owned_paths::run_case(6i32)" in bodies["main"]
    assert "builtin::task_cancel_checkpoint().await;" in bodies["worker"]
    assert "builtin::task_cancel_movable_child_i64(&child)" in bodies["cancel"]

    caps = PROTOCOL["analyzer_steps"]
    dispose = projection(DISPOSE, bodies["dispose"])
    seeds = {}
    for seed in (37, 91):
        archive_raw = read_pinned(repo, OWNED / f"raw-{seed}.json")
        archive = json.loads(archive_raw)
        process_raw = read_pinned(repo, PROCESS / f"replay-{seed}.json.gz")
        process = json.loads(gzip.decompress(process_raw))
        borrowed = archive["revised_budget"]["canonical_body"]
        for name, source in bodies.items():
            assert digest(source) == archive["stored_bodies"][name]["template_sha256"], name
        for name in ("budget", "dispose", "main", "cancel", "event"):
            assert digest(bodies[name]) == archive["stored_bodies"][name]["stored_body_sha256"], name
        revisions = ((2, bodies["budget"], "initial"), (3, borrowed, "revised"))
        findings = {}
        for fuel, source, archived in revisions:
            params = projection(BUDGET, source)
            assert params[0] == fuel
            full = checked_work(params, max(caps))
            expected = (params[3],) * min(params[0], params[1])
            assert full.events == (*expected, params[4] if params[0] >= params[1] else params[2])
            matrix = process["matrix"]
            finite = matrix[f"{fuel}-{fuel}"]
            receipts = {item["case"]["id"]: item for item in finite["process_cases"]}
            assert receipts["cleanup-mode-2"]["status"] == "PASSED"
            observed_work = stdout(receipts["cleanup-mode-2"]["observed"]["stdout"])
            assert occurrences(observed_work, full.events) == 1
            assert observed_work == archive[archived]["observations"]["2"]["events"]
            unwind = stdout(receipts["cleanup-mode-7"]["observed"]["stdout"])
            assert unwind == archive[archived]["observations"]["7"]["events"]
            assert occurrences(unwind, [70, 71, 102, 202, 72]) == 1
            assert occurrences(unwind, [61, 101, 201, 109, 209]) == 1
            assert occurrences(observed_work, [10, 20, 109, 209, 1001]) == 1
            owner_tag = 4
            conditional = checked_dispose(dispose, owner_tag, max(caps), "constant_zero")
            timed = matrix[f"{fuel}-timeout"]
            row, = timed["process_cases"]
            assert timed["status"] == "REJECTED"
            assert row["observed"] == {"status": "TIMEOUT"}
            prefixes = [stdout(image["prefix"]["stdout"]) for image in timed["images"].values()]
            assert len(prefixes) == 2
            for prefix in prefixes:
                assert occurrences(prefix, full.events) == 1
                assert prefix[-1:] == list(conditional.events) and owner_tag + dispose[-1] not in prefix
                assert occurrences(prefix, [70, 71, 102, 202, 72]) == 1
            assert prefixes[0] == prefixes[1]
            old_row = timed["source"]["budget"]
            assert old_row["canonical_sha256"] == digest(bodies["budget"])
            selected = timed["source"]["budget" if fuel == 2 else "budget_v2"]
            assert selected["implementation"] == (
                old_row["implementation"] if fuel == 2 else archive["revised_budget"]["implementation"]
            )
            if fuel == 3:
                assert selected["canonical_sha256"] == digest(borrowed)
            findings[str(fuel)] = {
                "parsed_work": params, "selected_work": selected, "work_native_trace": observed_work,
                "unwind_native_trace": unwind, "divergent_native_prefix": prefixes[0],
                "native_process_result": row["observed"],
                "work_budget_sweep": [asdict(checked_work(params, cap)) for cap in caps],
                "cleanup_budget_sweep": [asdict(checked_dispose(dispose, owner_tag, cap, "constant_zero")) for cap in caps],
            }
        assert findings["2"]["selected_work"] != findings["3"]["selected_work"]
        seeds[str(seed)] = {"ordinary_ownership_sha256": sha256(archive_raw).hexdigest(),
                            "ordinary_process_sha256": sha256(process_raw).hexdigest(), "revisions": findings}

    assert seeds["37"]["revisions"] == seeds["91"]["revisions"]
    try:
        projection(BUDGET, bodies["budget"].replace("todo - 1i32", "todo - 0i32"))
    except UncoveredSyntax:
        outside_projection = True
    else:
        raise AssertionError("the changed progress statement was admitted")
    return {
        "baseline": PROTOCOL["baseline"], "observer_sha256": digest(observer),
        "canonical_source_sha256": {name: digest(value) for name, value in bodies.items()} | {"wrapper": digest(wrapper)},
        "budget_limits": caps, "parsed_dispose": dispose, "seeds": seeds,
        "controls": {
            "changed_progress": outside_projection,
            "missing_observer": asdict(checked_dispose(dispose, 4, max(caps), None)),
            "released_after_two_tests": asdict(checked_dispose(dispose, 4, max(caps), (0, 1))),
            "plain_tag": asdict(checked_dispose(dispose, 1, max(caps), None)),
            "stale_fuel_two_rejected_against_fuel_three": (
                seeds["37"]["revisions"]["2"]["selected_work"] != seeds["37"]["revisions"]["3"]["selected_work"]
            ),
        },
    }


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("repo", type=Path)
    print(json.dumps(check(parser.parse_args().repo), indent=2, sort_keys=True))
