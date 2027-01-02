"""Project checked scalar SPG guards into TLA+ and compare the complete FIFO graph."""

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
from threading import Barrier, Lock

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T05 = HERE.parent / "T05-T06-PROVIDER-REPLAY-01/run.py"
PRICE = runpy.run_path(str(T05))
TEMPLATE = HERE / "Mutex.template.tla"
CLIENTS = (1, 2, 3)
START = ((), 0, (0, 0, 0), (), frozenset())
COUNTS = re.compile(r"(\d+) states generated, (\d+) distinct states found, (\d+) states left on queue")
GUARDS = {
    "request": ("(busy: I64, count: I64) -> I64", "0 <= busy <= 1 and 0 <= count <= 2",
                "busy == 0 and count < 2", "busy != 0 or count >= 2",
                "{ if busy != 0 { return 0; } if count >= 2 { return 0; } return 1; }"),
    "claim": ("(free: I64, front: I64) -> I64", "0 <= free <= 1 and 0 <= front <= 1",
              "free == 1 and front == 1", "free != 1 or front != 1",
              "{ if free != 1 { return 0; } return front; }"),
    "release": ("(owner_client: I64, caller: I64, presented: I64, active: I64) -> I64",
                "0 <= owner_client <= 3 and 1 <= caller <= 3 and 0 <= presented <= 6 and 0 <= active <= 6",
                "owner_client == caller and presented == active and active > 0",
                "owner_client != caller or presented != active or active <= 0",
                "{ if owner_client != caller { return 0; } if presented != active { return 0; } if active == 0 { return 0; } return 1; }"),
}
CONFIGS = {"safety": ("SafetySpec", "FALSE", "TRUE", None),
           "progress": ("ProgressSpec", "FALSE", "TRUE", None),
           "bypass": ("SafetySpec", "TRUE", "TRUE", "Invariant Safety is violated"),
           "no_release": ("ProgressSpec", "FALSE", "FALSE", "Temporal properties were violated")}


def digest(data):
    """Identify exact contract rows, generated TLA input and observations."""
    return sha256(data).hexdigest()


def boolean_spg(client):
    """Publish each scalar guard and retain the exact production-projected contract IR."""
    result = {}
    for name, (signature, precondition, enabled, excluded, body) in GUARDS.items():
        package = f"t31_{name}"
        workspace = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
        rules = (f"({enabled}) or result == 0", f"({excluded}) or result == 1")
        staged = PRICE["change"](client, workspace, name, [PRICE["edition"]("1"), *PRICE["declaration"](
            package, name, signature, body, precondition, rules)])
        raw = client.call("verify_workspace", PRICE["scope"](staged))["report"]["report"]
        assert raw["status"] == "VERIFIED", (name, raw.get("diagnostic"))
        identities = staged["identities"]
        ir_values = [contract for contracts in raw["contract_ir"].values() for contract in contracts.values()]
        assert len(ir_values) == 1
        ir = ir_values[0]
        assert ir["returns"] == "I64" and all(arg["type"] == "I64" for arg in ir["parameters"])
        publication = client.call("commit_workspace", PRICE["scope"](staged))
        result[name] = (publication, {"package": package, "identities": identities, "contract_ir": ir, "status": raw["status"]})
    return result


def translate(expression):
    """Translate the bounded integer relational contract fragment directly from production IR."""
    kind = expression["op"]
    if kind == "variable":
        return expression["name"]
    if kind == "literal":
        assert expression["type"] == "Int"
        return str(int(expression["value"]))
    operators = {"and": "/\\", "or": r"\/", "==": "=", "!=": "/=", "<": "<", ">": ">", "<=": "<=", ">=": ">="}
    assert kind in operators, expression
    return "(" + f" {operators[kind]} ".join(map(translate, expression["args"])) + ")"


def specification(bindings):
    """Generate the guard section from exact result-zero implications and assemble the typed-model slice."""
    expressions = []
    for name, (_, record) in bindings.items():
        ir = record["contract_ir"]
        arguments = ", ".join(arg["name"] for arg in ir["parameters"])
        disabling = [(assertion["args"], index) for assertion in ir["ensures"] if assertion["op"] == "or"
                     for index, item in enumerate(assertion["args"]) if item["op"] == "==" and
                     item["args"][0].get("name") == "result" and item["args"][1].get("value") == "0"]
        (operands, disabled_index), = disabling
        clauses = list(operands)
        clauses.pop(disabled_index)
        assert clauses
        text = r" \/ ".join(map(translate, clauses))
        expressions.append(f"{name.title()}Guard({arguments}) == {text}")
    template = TEMPLATE.read_text()
    assert template.count("@GENERATED_GUARDS@") == 1
    return template.replace("@GENERATED_GUARDS@", "\n".join(expressions))


def native_guards(client, bindings):
    """Exhaust each compiled scalar guard on its complete declared input domain."""
    cases = {
        "request": [((busy, cnt), int(not busy and cnt < 2)) for busy, cnt in product(range(2), range(3))],
        "claim": [((free, front), int(free and front)) for free, front in product(range(2), repeat=2)],
        "release": [((owner, caller, given, token), int(owner == caller and token == given and token != 0))
                    for owner, caller, given, token in product(range(4), CLIENTS, range(7), range(7))],
    }
    result = {}
    compiled = {False: {}, True: {}}
    for name, (published, record) in bindings.items():
        streams = []
        for optimize in (False, True):
            built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            entry = getattr(ctypes.CDLL(built["artifact"]), f'llmlang_c_{record["package"]}_{name}')
            entry.restype = ctypes.c_int64
            entry.argtypes = (ctypes.c_int64,) * len(cases[name][0][0])
            compiled[optimize][name] = entry
            rows = [(arguments, entry(*arguments)) for arguments, _ in cases[name]]
            assert rows == cases[name]
            streams.append(rows)
        assert streams[0] == streams[1]
        result[name] = dict(inputs_per_build=len(streams[0]), outputs=streams[0])
    traces = [native_history(compiled[optimize]) for optimize in (False, True)]
    assert traces[0] == traces[1]
    return result, traces[0]


def owner_client(token):
    """Return a token's client or zero when the mutex is free."""
    return (token + 1) // 2


def independent_edges(state):
    """Enumerate legal successors using explicit outstanding-client ownership."""
    queue, owner, rounds, issued, retired = state
    busy = {owner_client(token) for token in (*queue, owner)}
    for client in CLIENTS:
        count = rounds[client - 1]
        if client not in busy and count < 2:
            token = 2 * (client - 1) + count + 1
            next_rounds = (*rounds[:client - 1], count + 1, *rounds[client:])
            yield "Request", ((*queue, token), owner, next_rounds, (*issued, token), retired)
    if owner:
        yield "Release", (queue, 0, rounds, issued, retired | {owner})
    elif queue:
        yield "Claim", (queue[1:], queue[0], rounds, issued, retired)


def graph_reference():
    """Explore the complete reachable mathematical graph, including optional nonparticipation."""
    seen, edges = {START}, set()
    work = deque((START,))
    while work:
        state = work.popleft()
        for name, after in independent_edges(state):
            edges.add((state, name, after))
            if after not in seen:
                seen.add(after)
                work.append(after)
    return seen, edges


def native_history(guards):
    """Race two host callers through native guards, then observe FIFO and stale generations."""
    queue, issued = [], []
    rounds, retired = [0, 0, 0], set()
    owner = 0
    lock = Lock()
    calls = []

    def snapshot():
        """Observe the complete logical state at an atomic host boundary."""
        return tuple(queue), owner, tuple(rounds), tuple(issued), frozenset(retired)

    def execute(action, client, presented=0):
        """Atomically update the host state only when its exact native guard permits."""
        nonlocal owner
        with lock:
            if action == "Request":
                busy = client in {owner_client(t) for t in (*queue, owner)}
                if not guards["request"](int(busy), rounds[client - 1]):
                    return ("Busy" if busy else "Exhausted", 0)
                rounds[client - 1] += 1
                token = 2 * (client - 1) + rounds[client - 1]
                queue.append(token)
                issued.append(token)
                return ("Queued", token)
            if action == "Claim":
                front = bool(queue) and owner_client(queue[0]) == client
                if not guards["claim"](int(not owner), int(front)):
                    return ("Wait", 0)
                owner = queue.pop(0)
                return ("Claimed", owner)
            if not guards["release"](owner_client(owner), client, presented, owner):
                return ("Denied", 0)
            retired.add(owner)
            owner = 0
            return ("Released", presented)

    def observe(action, client, token, expected):
        """Check exact replies and validate each visible state-changing edge against the oracle."""
        before = snapshot()
        assert execute(action, client, token) == expected
        after = snapshot()
        if expected[0] in ("Queued", "Claimed", "Released"):
            assert (action, after) in list(independent_edges(before))
        else:
            assert after == before
        calls.append({"operation": action, "client": client, "token": token, "reply": expected,
                      "queue": list(queue), "owner": owner, "rounds": list(rounds), "retired": sorted(retired)})

    observe("Request", 1, 0, ("Queued", 1))
    observe("Request", 2, 0, ("Queued", 3))
    initial = snapshot()
    rendezvous = Barrier(2)

    def race(client):
        """Make both claim intervals overlap before either enters its critical section."""
        rendezvous.wait(timeout=3)
        return execute("Claim", client)

    with ThreadPoolExecutor(max_workers=2) as workers:
        left, right = workers.submit(race, 1), workers.submit(race, 2)
        actual = {1: left.result(timeout=5), 2: right.result(timeout=5)}
    assert actual == {1: ("Claimed", 1), 2: ("Wait", 0)}
    witnesses = []
    for order in permutations((1, 2)):
        possible = initial
        answers = {}
        for client in order:
            if possible[1] == 0 and possible[0] and owner_client(possible[0][0]) == client:
                _, possible = next((name, after) for name, after in independent_edges(possible) if name == "Claim")
                answers[client] = ("Claimed", possible[1])
            else:
                answers[client] = ("Wait", 0)
        if possible == snapshot() and answers == actual:
            witnesses.append(order)
    assert len(witnesses) == 2
    observe("Release", 2, 1, ("Denied", 0))
    observe("Release", 1, 1, ("Released", 1))
    observe("Request", 1, 0, ("Queued", 2))
    observe("Claim", 1, 0, ("Wait", 0))
    observe("Claim", 2, 0, ("Claimed", 3))
    observe("Release", 2, 3, ("Released", 3))
    observe("Claim", 1, 0, ("Claimed", 2))
    observe("Release", 1, 1, ("Denied", 0))
    observe("Release", 1, 2, ("Released", 2))
    observe("Request", 1, 0, ("Exhausted", 0))
    return {"sequential": calls, "racing_claims": actual, "compatible_serial_orders": witnesses}


def parse_state(text):
    """Decode the model's numeric domains without interpreting generated action definitions."""
    values = dict(re.findall(r"\b(queue|owner|rounds|issued|retired) = (<<[^>]*>>|\{[^}]*\}|\d+)", text))
    sequence = lambda key: tuple(map(int, re.findall(r"\d+", values[key])))
    return sequence("queue"), int(values["owner"]), sequence("rounds"), sequence("issued"), frozenset(sequence("retired"))


def compare_graph(path, independent):
    """Compare every labeled TLC edge and concrete state with the independent graph."""
    states, edges = {}, []
    for line in path.read_text().splitlines():
        arrow = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', line)
        node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', line)
        if arrow:
            edges.append(arrow.groups())
        elif node:
            states[node[1]] = parse_state(json.loads(node[2]))
    actual = {(states[src], action, states[dst]) for src, dst, action in edges}
    assert set(states.values()) == independent[0] and actual == independent[1], (
        len(states), len(independent[0]), len(actual), len(independent[1]), list(actual - independent[1])[:3])
    return {"states": len(states), "edge_rows": len(edges), "edges": len(actual),
            "by_action": Counter(action for _, action, _ in actual)}


def check_tlc(jar, source, folder, case):
    """Run the selected finite safety or progress check and retain normalized witnesses."""
    spec, bypass, fair, expected = CONFIGS[case]
    folder.mkdir()
    config = f"SPECIFICATION {spec}\nCONSTANTS Bypass = {bypass} FairRelease = {fair}\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n"
    if spec == "ProgressSpec":
        config += "PROPERTY EventuallyReleased\n"
    (folder / "Mutex.tla").write_text(source)
    (folder / f"{case}.cfg").write_text(config)
    cmd = ["java", "-Xmx512m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
           "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case == "safety":
        cmd.extend(("-dump", "dot,actionlabels", "graph.dot"))
    cmd.append("Mutex")
    run = subprocess.run(cmd, cwd=folder, capture_output=True, text=True, timeout=90)
    lines = run.stdout.splitlines()
    counts = [match for line in lines if (match := COUNTS.search(line))]
    witness = []
    if expected is None:
        assert run.returncode == 0 and "No error has been found" in run.stdout, run.stdout + run.stderr
    else:
        assert run.returncode != 0 and expected in run.stdout, run.stdout + run.stderr
        start = next(index for index, line in enumerate(lines) if expected in line)
        stop = next(index for index in range(start, len(lines)) if COUNTS.search(lines[index]))
        witness = [line for line in lines[start:stop] if not line.startswith("Finished checking temporal")]
    assert counts, run.stdout
    return {"version": lines[0], "exit": run.returncode, "diagnostic": expected, "witness": witness,
            "generated": int(counts[-1][1]), "distinct": int(counts[-1][2]), "pending": int(counts[-1][3])}


def main():
    """Verify production guards, TLA transitions and fairness counterexamples independently."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("tlc", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t31-") as folder:
        work = Path(folder)
        try:
            with PRICE["server"](args.server, work / "catalog") as client:
                guards = boolean_spg(client)
                native, native_trace = native_guards(client, guards)
        finally:
            PRICE["shutdown_suite_daemons"]()
        exact = specification(guards)
        reference = graph_reference()
        outcomes = {case: check_tlc(args.tlc, exact, work / case, case) for case in CONFIGS}
        comparison = compare_graph(work / "safety" / "graph.dot", reference)
        negative = outcomes["no_release"]["witness"]
        assert any("Stuttering" in row for row in negative)
        last = parse_state("\n".join(negative))
        assert last[1] != 0 and not any(name == "Claim" for name, _ in independent_edges(last))
        bypass = parse_state("\n".join(outcomes["bypass"]["witness"]))
        outstanding = [token for token in bypass[3] if token not in bypass[4]]
        assert len(outstanding) >= 2 and bypass[1] != outstanding[0]
        if args.generated:
            args.generated.mkdir()
            (args.generated / "Mutex.tla").write_text(exact)
            for case in CONFIGS:
                (args.generated / f"{case}.cfg").write_bytes((work / case / f"{case}.cfg").read_bytes())
    print(json.dumps({"python": platform.python_version(), "server_sha256": digest(args.server.read_bytes()),
                      "tlc_sha256": digest(args.tlc.read_bytes()), "java": subprocess.check_output(
                          ["java", "-version"], stderr=subprocess.STDOUT, text=True).splitlines()[0],
                      "bindings": {name: row for name, (_, row) in guards.items()}, "model_sha256": digest(exact.encode()),
                      "reference": comparison, "native_checks": native, "native_trace": native_trace, "tlc": outcomes,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, T05, ROOT / "agent-test-tasks/examples/T31-fifo-mutex.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
