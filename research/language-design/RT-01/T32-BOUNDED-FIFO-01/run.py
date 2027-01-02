"""Check generated guarded FIFO transitions and real overlapping host calls."""

import argparse
from collections import Counter, deque
from concurrent.futures import ThreadPoolExecutor
import ctypes
from hashlib import sha256
from itertools import permutations, product
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory
from threading import Barrier, Event, Lock

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T31 = HERE.parent / "T31-FIFO-MUTEX-01/run.py"
SUPPORT = runpy.run_path(str(T31))
PRICE = SUPPORT["PRICE"]
TEMPLATE = HERE / "Channel.template.tla"
ACTORS = (1, 2)
START = ((), (0, 0), False, (), (), ())
CONFIGS = {"safety": ("SafetySpec", False, True, None, None),
           "progress": ("ProgressSpec", False, True, "EventuallyDrained", None),
           "wrong_end": ("SafetySpec", True, True, None, "Invariant Safety is violated"),
           "no_removal": ("ProgressSpec", False, False, "FullEventuallyVacant", "Temporal properties were violated")}
CLAUSES = {
    "put": ("(submitted: I64, size: I64) -> I64", "0 <= submitted <= 2 and 0 <= size <= 2",
            ("submitted < 2 or result == 2", "submitted >= 2 or size < 2 or result == 3",
             "submitted >= 2 or size >= 2 or result == 1"),
            "{ if submitted >= 2 { return 2; } if size >= 2 { return 3; } return 1; }"),
    "take": ("(size: I64, closed: I64) -> I64", "0 <= size <= 2 and 0 <= closed <= 1",
             ("size <= 0 or result == 1", "size > 0 or closed != 0 or result == 4",
              "size > 0 or closed != 1 or result == 5"),
             "{ if size > 0 { return 1; } if closed == 0 { return 4; } return 5; }"),
}


def digest(raw):
    """Identify an exact guard, trace or generated model."""
    return sha256(raw).hexdigest()


def author(client):
    """Publish genuine production scalar contracts for both reply decisions."""
    published, bindings = {}, {}
    for name, (signature, pre, post, body) in CLAUSES.items():
        package = f"t32_{name}"
        work = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
        staged = PRICE["change"](client, work, name, [PRICE["edition"]("1"), *PRICE["declaration"](
            package, "decide", signature, body, pre, post)])
        checked = client.call("verify_workspace", PRICE["scope"](staged))["report"]["report"]
        assert checked["status"] == "VERIFIED"
        ir, = (item for shapes in checked["contract_ir"].values() for item in shapes.values())
        assert ir["returns"] == "I64" and all(param["type"] == "I64" for param in ir["parameters"])
        bindings[name] = {"ids": staged["identities"], "contract_ir": ir, "status": checked["status"]}
        published[name] = client.call("commit_workspace", PRICE["scope"](staged))
    return published, bindings


def source(bindings):
    """Derive each successful-action guard from its exact production Contract IR implication."""
    projected = []
    for name, record in bindings.items():
        ir = record["contract_ir"]
        success, = [(group["args"], index) for group in ir["ensures"] if group["op"] == "or"
                    for index, clause in enumerate(group["args"]) if clause["op"] == "==" and
                    clause["args"][0].get("name") == "result" and clause["args"][1].get("value") == "1"]
        clauses, index = success
        args = ", ".join(param["name"] for param in ir["parameters"])
        inverse = r" \/ ".join(SUPPORT["translate"](clause) for i, clause in enumerate(clauses) if i != index)
        projected.append(f"{name.title()}Guard({args}) == ~({inverse})")
    return TEMPLATE.read_text().replace("@GENERATED_GUARDS@", "\n".join(projected))


def step(state, action, actor):
    """Compute one independent reply and successor from the submitted and removed sequences."""
    queue, counts, closed, posted, received, consumers = state
    if action == "Put":
        if counts[actor - 1] == 2:
            return ("Done", 0), state
        if len(queue) == 2:
            return ("Full", 0), state
        value = 2 * (actor - 1) + counts[actor - 1] + 1
        new_counts = tuple(count + int(index == actor) for index, count in enumerate(counts, 1))
        return ("Put", value), (queue + (value,), new_counts, sum(new_counts) == 4, posted + (value,), received, consumers)
    if not queue:
        return ("End" if closed else "Empty", 0), state
    return ("Item", queue[0]), (queue[1:], counts, closed, posted, received + (queue[0],), consumers + (actor,))


def graph():
    """Enumerate every successful action in the bounded independent sequence graph."""
    seen, edges = {START}, set()
    remaining = deque((START,))
    while remaining:
        state = remaining.popleft()
        for action, actor in product(("Put", "Take"), ACTORS):
            _, after = step(state, action, actor)
            if after == state:
                continue
            edges.add((state, action, after))
            if after not in seen:
                seen.add(after)
                remaining.append(after)
    return seen, edges


def decode(text):
    """Read the exact explicit TLA state including independently observed consumer identities."""
    fields = dict(re.findall(r"\b(queue|put_count|is_closed|posted|received|receivers) = (<<[^>]*>>|TRUE|FALSE)", text))
    seq = lambda name: tuple(map(int, re.findall(r"\d+", fields[name])))
    return seq("queue"), seq("put_count"), fields["is_closed"] == "TRUE", seq("posted"), seq("received"), seq("receivers")


def comparison(path, independent):
    """Compare all generated states and labeled producer and consumer edges."""
    states, edges = {}, []
    for line in path.read_text().splitlines():
        arrow = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', line)
        node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', line)
        if arrow:
            edges.append(arrow.groups())
        elif node:
            states[node[1]] = decode(json.loads(node[2]))
    exact = {(states[left], "Take" if action == "Remove" else action, states[right]) for left, right, action in edges}
    assert set(states.values()) == independent[0] and exact == independent[1], (
        len(states), len(independent[0]), len(exact), len(independent[1]), list(exact - independent[1])[:2])
    return {"states": len(states), "edges": len(exact), "edge_rows": len(edges), "by_action": Counter(row[1] for row in exact)}


def tlc(jar, work, model, case):
    """Check the selected safety or progress configuration and preserve its actual witness."""
    work.mkdir()
    spec, wrong, fairness, property_, diagnostic = CONFIGS[case]
    flags = f"WrongEnd = {str(wrong).upper()} FairRemoval = {str(fairness).upper()}"
    config = f"SPECIFICATION {spec}\nCONSTANTS {flags}\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n"
    if property_:
        config += f"PROPERTY {property_}\n"
    (work / "Channel.tla").write_text(model)
    (work / f"{case}.cfg").write_text(config)
    cmd = ["java", "-Xmx512m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
           "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case == "safety":
        cmd.extend(("-dump", "dot,actionlabels", "graph.dot"))
    cmd.append("Channel")
    run = subprocess.run(cmd, cwd=work, capture_output=True, text=True, timeout=65)
    rows = run.stdout.splitlines()
    counts = [match for row in rows if (match := SUPPORT["COUNTS"].search(row))]
    witness = []
    if diagnostic is None:
        assert run.returncode == 0 and "No error has been found" in run.stdout, run.stdout + run.stderr
    else:
        assert run.returncode != 0 and diagnostic in run.stdout, run.stdout + run.stderr
        first = next(i for i, row in enumerate(rows) if diagnostic in row)
        last = next(i for i in range(first, len(rows)) if SUPPORT["COUNTS"].search(rows[i]))
        witness = [row for row in rows[first:last] if not row.startswith("Finished checking temporal")]
    assert counts
    return {"version": rows[0], "exit": run.returncode, "distinct": int(counts[-1][2]), "witness": witness}


def host_race(native, initial, operation, first_actor=None):
    """Race both callers through actual native decisions protected by one host critical section."""
    queue, submitted, closed, sent, received, consumers = initial
    queue, submitted, sent, received, consumers = map(list, (queue, submitted, sent, received, consumers))
    lock = Lock()
    rendezvous = Barrier(2)
    selected_finished = Event()

    def execute(actor):
        """Apply the native status and update the corresponding host state."""
        nonlocal closed
        with lock:
            if operation == "Put":
                decision = native["put"](submitted[actor - 1], len(queue))
                if decision != 1:
                    return ("Done" if decision == 2 else "Full", 0)
                value = 2 * (actor - 1) + submitted[actor - 1] + 1
                submitted[actor - 1] += 1
                queue.append(value)
                sent.append(value)
                closed = len(sent) == 4
                return ("Put", value)
            response = native["take"](len(queue), int(closed))
            if response != 1:
                return ("Empty" if response == 4 else "End", 0)
            value = queue.pop(0)
            received.append(value)
            consumers.append(actor)
            return ("Item", value)

    def invoke(actor):
        """Reach both invocation intervals before racing or following an explicitly controlled order."""
        rendezvous.wait(timeout=3)
        if first_actor is not None and first_actor != actor:
            assert selected_finished.wait(3)
        reply = execute(actor)
        if actor == first_actor:
            selected_finished.set()
        return reply

    with ThreadPoolExecutor(max_workers=2) as workers:
        tasks = {actor: workers.submit(invoke, actor) for actor in ACTORS}
        replies = {actor: task.result(timeout=5) for actor, task in tasks.items()}
    final = tuple(queue), tuple(submitted), closed, tuple(sent), tuple(received), tuple(consumers)
    matches = []
    for ordering in permutations(ACTORS):
        state = initial
        serial = {}
        for actor in ordering:
            serial[actor], state = step(state, operation, actor)
        if serial == replies and state == final:
            matches.append(ordering)
    assert matches
    if first_actor is not None:
        assert matches == [(first_actor, 3 - first_actor)]
    return {"operation": operation, "scheduled_first": first_actor, "replies": replies, "final": final, "witness": matches}


def native_checks(client, published):
    """Check all scalar replies and actual joined histories without depending on physical acquisition order."""
    input_grid = {"put": tuple(product(range(3), repeat=2)), "take": tuple(product(range(3), range(2)))}
    matches = {}
    probes = []
    for optimize in (False, True):
        entries = {}
        for name, package in published.items():
            built = client.call("build_package", {"snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            function = getattr(ctypes.CDLL(built["artifact"]), f"llmlang_c_t32_{name}_decide")
            function.argtypes = (ctypes.c_int64, ctypes.c_int64)
            function.restype = ctypes.c_int64
            entries[name] = function
            actual = [function(*values) for values in input_grid[name]]
            expected = ([2 if count == 2 else 3 if size == 2 else 1 for count, size in input_grid[name]]
                        if name == "put" else [1 if size else 5 if closed else 4 for size, closed in input_grid[name]])
            assert actual == expected
            matches[name] = {"inputs": input_grid[name], "replies": actual}
        start = step(START, "Put", 1)[1]
        joined = [host_race(entries, start, kind) for kind in ("Put", "Take")]
        assert joined[0]["final"][0] in ((1, 2), (1, 3)) and joined[1]["final"][0] == ()
        joined.extend(host_race(entries, start, kind, actor) for kind, actor in product(("Put", "Take"), ACTORS))
        probes.append(joined)
    return matches, probes


def main():
    """Run source, graph, negative fairness and native finite observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("tlc", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t32-") as folder:
        work = Path(folder)
        try:
            with PRICE["server"](args.server, work / "catalog") as client:
                packages, bindings = author(client)
                guards, joined = native_checks(client, packages)
        finally:
            PRICE["shutdown_suite_daemons"]()
        model = source(bindings)
        checked = {case: tlc(args.tlc, work / case, model, case) for case in CONFIGS}
        exact = comparison(work / "safety" / "graph.dot", graph())
        loop = decode("\n".join(checked["no_removal"]["witness"]))
        assert len(loop[0]) == 2 and all(step(loop, "Put", actor)[1] == loop for actor in ACTORS)
        assert any("Stuttering" in line for line in checked["no_removal"]["witness"])
        wrong = decode("\n".join(checked["wrong_end"]["witness"]))
        assert wrong[4] + wrong[0] != wrong[3]
        if args.generated:
            args.generated.mkdir()
            (args.generated / "Channel.tla").write_text(model)
            for case in CONFIGS:
                (args.generated / f"{case}.cfg").write_bytes((work / case / f"{case}.cfg").read_bytes())
    print(json.dumps({"python": platform.python_version(), "server_sha256": digest(args.server.read_bytes()),
                      "tlc_sha256": digest(args.tlc.read_bytes()), "java": subprocess.check_output(
                          ["java", "-version"], stderr=subprocess.STDOUT, text=True).splitlines()[0],
                      "bindings": bindings, "native_guards": guards, "overlap": joined, "graph": exact,
                      "model_sha256": digest(model.encode()), "tlc": checked,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, T31, ROOT / "agent-test-tasks/examples/T32-bounded-fifo-queue.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
