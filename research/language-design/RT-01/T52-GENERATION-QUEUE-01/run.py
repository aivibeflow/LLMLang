"""Verify typed generation guards and compare every TLA+ queue state with a logical FIFO."""

import argparse
from collections import Counter, deque
from concurrent.futures import ThreadPoolExecutor
import ctypes as c
from hashlib import sha256
from itertools import product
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
TEMPLATE = HERE / "Queue.template.tla"
EMPTY = (0, 3, 0)
PRODUCERS = (1, 2, 3)
CONSUMERS = (1, 2)
FIELDS = ("outcomes", "head", "next", "slots", "tokens", "phase", "issued", "delivered", "consumers", "stale")
CONFIGS = {"safety": ("SafetySpec", False, True, ""),
           "progress": ("ProgressSpec", False, True, ""),
           "slot_only": ("SafetySpec", True, True, "Invariant Safety is violated"),
           "no_resolution": ("ProgressSpec", False, False, "Temporal properties were violated")}
SPECS = {
    "token": ("(owner: I64, generation: I64, state: I64, producer: I64, token: I64) -> I64",
              "0 <= owner <= 3 and 0 <= generation <= 3 and 0 <= state <= 3 and 1 <= producer <= 3 and 0 <= token <= 2",
              "owner == producer and generation == token and state == 1",
              "owner != producer or generation != token or state != 1",
              "{ if owner != producer { return 0; } if generation != token { return 0; } if state != 1 { return 0; } return 1; }"),
    "take": ("(state: I64) -> I64", "0 <= state <= 3", "state == 2", "state != 2",
             "{ if state == 2 { return 1; } return 0; }"),
    "trim": ("(state: I64) -> I64", "0 <= state <= 3", "state == 3", "state != 3",
             "{ if state == 3 { return 1; } return 0; }"),
}


def digest(raw):
    """Pin exact source, module, proof and tool bytes."""
    return sha256(raw).hexdigest()


def publish(client):
    """Verify production scalar guards and project their exact Contract IR into TLA+."""
    compiled = {False: {}, True: {}}
    receipts, declarations = {}, []
    for name, (signature, premise, accepts, refuses, body) in SPECS.items():
        package = "t52_" + name
        working = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
        staged = PRICE["change"](client, working, name, [PRICE["edition"]("1"), *PRICE["declaration"](
            package, name, signature, body, premise, (f"({accepts}) or result == 0", f"({refuses}) or result == 1"))])
        report = client.call("verify_workspace", PRICE["scope"](staged))["report"]["report"]
        assert report["status"] == "VERIFIED"
        ir, = [contract for contracts in report["contract_ir"].values() for contract in contracts.values()]
        receipts[name] = {"identity": staged["identities"], "contract_ir": ir, "status": report["status"]}
        guards = [(items["args"], i) for items in ir["ensures"] if items["op"] == "or"
                  for i, clause in enumerate(items["args"]) if clause["op"] == "==" and
                  any(operand.get("name") == "result" for operand in clause["args"]) and
                  any(operand.get("value") in (0, "0") for operand in clause["args"])]
        assert len(guards) == 1, (name, ir)
        (relevant, index), = guards
        expression = r" \/ ".join(SUPPORT["translate"](item) for i, item in enumerate(relevant) if i != index)
        args = ", ".join(row["name"] for row in ir["parameters"])
        declarations.append(f"{name.title()}Guard({args}) == {expression}")
        published = client.call("commit_workspace", PRICE["scope"](staged))
        for optimize in compiled:
            native = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            method = getattr(c.CDLL(native["artifact"]), f"llmlang_c_{package}_{name}")
            method.restype = c.c_int64
            method.argtypes = [c.c_int64] * len(ir["parameters"])
            compiled[optimize][name] = method
    return TEMPLATE.read_text().replace("@GENERATED_GUARDS@", "\n".join(declarations)), receipts, compiled


def trim(queue, phases):
    """Remove only the oldest contiguous cancelled prefix in the logical model."""
    index = 0
    while index < len(queue) and queue[index][2] == 3:
        phases[queue[index][0] - 1] = 5
        index += 1
    return queue[index:]


def successors(state):
    """Enumerate distinct successors using ordered logical reservations instead of physical slots."""
    outcomes, queue, phases, issued, log = state
    if len(queue) < 2:
        for producer, phase in enumerate(phases, 1):
            if not phase:
                following = list(phases)
                following[producer - 1] = 1
                yield "Reserve", (outcomes, (*queue, (producer, len(issued), 1)), tuple(following),
                                  (*issued, producer), log)
    for i, (producer, sequence, step) in enumerate(queue):
        if step == 1:
            next_phases = list(phases)
            phase = 2 if outcomes[producer - 1] else 3
            next_phases[producer - 1] = phase
            after = trim((*queue[:i], (producer, sequence, phase), *queue[i + 1:]), next_phases)
            yield "Resolve", (outcomes, after, tuple(next_phases), issued, log)
    if queue and queue[0][2] == 2:
        next_phases = list(phases)
        producer = queue[0][0]
        next_phases[producer - 1] = 4
        after = trim(queue[1:], next_phases)
        for consumer in CONSUMERS:
            yield "Take", (outcomes, after, tuple(next_phases), issued, (*log, (consumer, producer)))


def physical(state):
    """Recover the observed physical map without reading the TLA+ transition implementation."""
    outcomes, queue, phases, issued, log = state
    slots = [EMPTY, EMPTY]
    for row in queue:
        slots[row[1] % 2] = row
    tokens = tuple(issued.index(p) if p in issued else 3 for p in PRODUCERS)
    return (outcomes, len(issued) - len(queue), len(issued), tuple(slots), tokens, phases, issued,
            tuple(p for _, p in log), tuple(c_ for c_, _ in log), 0)


def reference():
    """Explore all eight input choices and retain the exact labeled projected graph."""
    known = {(choices, (), (0, 0, 0), (), ()) for choices in product(range(2), repeat=3)}
    work, edges = deque(sorted(known)), set()
    while work:
        before = work.popleft()
        for label, after in successors(before):
            edges.add((physical(before), label, physical(after)))
            if after not in known:
                known.add(after)
                work.append(after)
    projected = {physical(state) for state in known}
    assert len(projected) == len(known)
    return projected, edges


def decode_state(text):
    """Decode TLC's state fields, including its nested physical slot tuples."""
    def tupled(value):
        """Convert JSON arrays to hashable tuples of precise integer fields."""
        return tuple(map(tupled, value)) if isinstance(value, list) else value

    items = {key: tupled(json.loads(value.replace("<<", "[").replace(">>", "]")))
             for key, value in re.findall(r"\b(\w+) = ([^\n]+)", text)}
    return tuple(items[field] for field in FIELDS)


def compare(path):
    """Check every concrete state and successor, including both possible winning consumers."""
    states, rows = {}, []
    for line in path.read_text().splitlines():
        edge = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', line)
        node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', line)
        if edge:
            rows.append(edge.groups())
        elif node:
            states[node[1]] = decode_state(json.loads(node[2]))
    edges = {(states[a], label, states[b]) for a, b, label in rows}
    expected = reference()
    assert set(states.values()) == expected[0] and edges == expected[1], (len(states), len(edges), len(expected[0]), len(expected[1]))
    return {"states": len(states), "edges": len(edges), "rows": len(rows),
            "actions": Counter(label for _, label, _ in edges)}


def tlc(jar, folder, model, case):
    """Invoke TLC and preserve the full negative trace when a control fails."""
    specification, slot_only, fair, expected = CONFIGS[case]
    folder.mkdir()
    config = (f"SPECIFICATION {specification}\nCONSTANTS SlotOnly = {str(slot_only).upper()} "
              f"FairResolution = {str(fair).upper()}\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n")
    if specification == "ProgressSpec":
        config += "PROPERTY Drain\n"
    (folder / "Queue.tla").write_text(model)
    (folder / f"{case}.cfg").write_text(config)
    cmd = ["java", "-Xmx512m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC",
           "-workers", "1", "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case == "safety":
        cmd.extend(("-dump", "dot,actionlabels", "graph.dot"))
    proc = subprocess.run(cmd + ["Queue"], cwd=folder, capture_output=True, text=True, timeout=120)
    lines = proc.stdout.splitlines()
    counts = [found for line in lines if (found := SUPPORT["COUNTS"].search(line))]
    witness = []
    if expected:
        assert proc.returncode and expected in proc.stdout, proc.stdout + proc.stderr
        start = next(i for i, line in enumerate(lines) if expected in line)
        end = next(i for i, line in enumerate(lines[start:], start) if SUPPORT["COUNTS"].search(line))
        witness = [line for line in lines[start:end] if not line.startswith("Finished checking temporal")]
    else:
        assert proc.returncode == 0 and "No error has been found" in proc.stdout, proc.stdout + proc.stderr
    assert counts
    return {"version": lines[0], "exit": proc.returncode, "states": int(counts[-1][2]), "witness": witness}


class PhysicalQueue:
    """Run a two-slot queue with compiled guards and a single atomic host transition."""

    def __init__(self, choices, guards):
        self.choices = choices
        self.guards = guards
        self.lock = Lock()
        self.head, self.next = 0, 0
        self.slots = [EMPTY, EMPTY]
        self.phase, self.tokens = [0] * 3, [3] * 3
        self.log, self.issued = [], []

    def snapshot(self):
        """Return physical and logical observation boundaries in comparable order."""
        return (self.choices, self.head, self.next, tuple(self.slots), tuple(self.tokens), tuple(self.phase),
                tuple(self.issued), tuple(p for _, p in self.log), tuple(w for w, _ in self.log), 0)

    def remove_cancelled(self):
        """Trim the leading cancelled markers only, including after a successful take."""
        while self.head < self.next:
            owner, generation, phase = self.slots[self.head % 2]
            assert generation == self.head
            if not self.guards["trim"](phase):
                break
            self.slots[self.head % 2] = EMPTY
            self.phase[owner - 1] = 5
            self.head += 1

    def action(self, kind, actor, sequence=0):
        """Apply one public action and return its exact before and after observations."""
        with self.lock:
            before = self.snapshot()
            if kind == "Reserve":
                if self.phase[actor - 1]:
                    result = "AlreadyReserved", self.tokens[actor - 1]
                elif self.next - self.head == 2:
                    result = "Full", 0
                else:
                    number = self.next
                    self.next += 1
                    self.tokens[actor - 1] = number
                    self.phase[actor - 1] = 1
                    self.slots[number % 2] = (actor, number, 1)
                    self.issued.append(actor)
                    result = "Reserved", number
            elif kind == "Resolve":
                owner, generation, phase = self.slots[sequence % 2]
                if not self.guards["token"](owner, generation, phase, actor, sequence):
                    result = "Stale", 0
                else:
                    outcome = 2 if self.choices[actor - 1] else 3
                    self.phase[actor - 1] = outcome
                    self.slots[sequence % 2] = (owner, generation, outcome)
                    self.remove_cancelled()
                    result = ("Published" if outcome == 2 else "Cancelled"), sequence
            else:
                owner, generation, phase = self.slots[self.head % 2]
                if self.head == self.next:
                    result = "Empty", 0
                elif not self.guards["take"](phase):
                    result = "Waiting", generation
                else:
                    self.slots[self.head % 2] = EMPTY
                    self.phase[owner - 1] = 4
                    self.log.append((actor, owner))
                    self.head += 1
                    self.remove_cancelled()
                    result = "Taken", owner
            return kind, actor, sequence, result, before, self.snapshot()


def native_histories(guards, permitted):
    """Replay stale tokens, tail cancellation and overlapping takes through physical slots."""
    matrix = Counter()
    for owner, generation, state, producer, token in product(range(4), range(4), range(4), PRODUCERS, range(3)):
        assert guards["token"](owner, generation, state, producer, token) == int(
            (owner, generation, state) == (producer, token, 1))
        matrix["token"] += 1
    for phase in range(4):
        assert guards["take"](phase) == int(phase == 2) and guards["trim"](phase) == int(phase == 3)
        matrix.update(take=1, trim=1)

    def validate(record, status):
        """Check both success-edge inclusion and rejection stuttering against the full oracle."""
        kind, _, _, result, before, after = record
        assert result[0] == status, (record, status)
        if status in ("Reserved", "Published", "Cancelled", "Taken"):
            assert (before, kind, after) in permitted
        else:
            assert before == after
        return record

    tail = PhysicalQueue((0, 0, 1), guards)
    ordered = [validate(tail.action("Reserve", 1), "Reserved"), validate(tail.action("Reserve", 2), "Reserved"),
               validate(tail.action("Resolve", 2, 1), "Cancelled"), validate(tail.action("Reserve", 3), "Full"),
               validate(tail.action("Resolve", 1, 0), "Cancelled"), validate(tail.action("Take", 2), "Empty"),
               validate(tail.action("Reserve", 3), "Reserved"), validate(tail.action("Resolve", 1, 0), "Stale"),
               validate(tail.action("Resolve", 3, 2), "Published"), validate(tail.action("Take", 1), "Taken")]
    assert ordered[2][-1][1] == 0 and ordered[4][-1][1] == 2

    histories, free_winner = {}, None
    for control in (1, 2, None):
        queue = PhysicalQueue((0, 1, 1), guards)
        directed = [validate(queue.action("Reserve", 1), "Reserved"), validate(queue.action("Reserve", 2), "Reserved"),
                    validate(queue.action("Resolve", 2, 1), "Published"), validate(queue.action("Take", 1), "Waiting"),
                    validate(queue.action("Resolve", 1, 0), "Cancelled"), validate(queue.action("Reserve", 3), "Reserved"),
                    validate(queue.action("Resolve", 1, 0), "Stale")]
        rendezvous, committed = Barrier(2), Event()

        def race(actor):
            """Start overlapping attempts, with an optional explicit winning order."""
            rendezvous.wait(timeout=4)
            if control and actor != control:
                assert committed.wait(timeout=4)
            observed = queue.action("Take", actor)
            if actor == control:
                committed.set()
            return observed

        with ThreadPoolExecutor(max_workers=2) as pool:
            raw = list(pool.map(race, CONSUMERS, timeout=10))
        winner, = [row for row in raw if row[3][0] == "Taken"]
        runner_up, = [row for row in raw if row[3][0] == "Waiting"]
        validate(winner, "Taken")
        validate(runner_up, "Waiting")
        assert winner[3] == ("Taken", 2) and runner_up[4] == winner[5]
        chosen = winner[1]
        finish = [validate(queue.action("Resolve", 3, 2), "Published"), validate(queue.action("Take", 2), "Taken")]
        assert finish[-1][-1][7] == (2, 3)
        if control:
            assert chosen == control
            histories[str(control)] = {"directed": directed, "take": (winner, runner_up), "finish": finish}
        else:
            free_winner = {"winner": chosen, "states": (winner, runner_up)}
    return {"compiled_domain": matrix, "tail": ordered, "forced": histories, "free_verified": True}, free_winner


def main():
    """Check Lean, exact compiled guards, both TLC properties and actual host races."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "tlc", "lean"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    parser.add_argument("--overlap", type=Path)
    args = parser.parse_args()
    proof = HERE / "Slot.lean"
    axioms = subprocess.check_output([str(args.lean), "-DwarningAsError=true", str(proof)],
                                     text=True, timeout=40).splitlines()
    allowed = {"propext", "Classical.choice", "Quot.sound"}
    assert len(axioms) == 6 and all(set(row.partition("[")[2].rstrip("]").split(", ")) <= allowed
                                    for row in axioms if "[" in row)
    with TemporaryDirectory(prefix="llmlang-t52-") as directory:
        folder = Path(directory)
        try:
            with PRICE["server"](args.server, folder / "catalog") as client:
                model, binding, compiled = publish(client)
        finally:
            PRICE["shutdown_suite_daemons"]()
        runs = {case: tlc(args.tlc, folder / case, model, case) for case in CONFIGS}
        graph = compare(folder / "safety" / "graph.dot")
        assert graph["states"] == runs["safety"]["states"] == runs["progress"]["states"]
        assert "stale = 1" in "\n".join(runs["slot_only"]["witness"])
        unfair = "\n".join(runs["no_resolution"]["witness"])
        assert "Stuttering" in unfair
        last = re.split(r"State \d+:", unfair)[-2]
        _, head, tail, slots, *_ = decode_state(last)
        assert head < tail and slots[head % 2][2] == 1
        possible = reference()[1]
        observations, free = {}, {}
        for flag, name in ((False, "O0"), (True, "O3")):
            observations[name], free[name] = native_histories(compiled[flag], possible)
        assert observations["O0"] == observations["O3"]
        if args.generated:
            args.generated.mkdir()
            (args.generated / "Queue.tla").write_text(model)
            for case in CONFIGS:
                (args.generated / f"{case}.cfg").write_bytes((folder / case / f"{case}.cfg").read_bytes())
        if args.overlap:
            args.overlap.write_text(json.dumps(free, sort_keys=True, indent=2) + "\n")
    print(json.dumps({"axioms": axioms, "bindings": binding, "model_sha256": digest(model.encode()),
                      "graph": graph, "tlc": runs, "native": observations, "python": platform.python_version(),
                      "tools": {name: digest(getattr(args, name).read_bytes()) for name in ("server", "tlc", "lean")},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, proof, T31, ROOT / "agent-test-tasks/examples/T52-concurrent-queue.md")}},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
