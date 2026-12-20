"""Project typed bank decisions, compare the full finite model and native host histories."""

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
TEMPLATE = HERE / "Bank.template.tla"
ACCOUNTS = IDS = (1, 2, 3)
PAYLOADS = [None] + [(source, target, amount) for source, target, amount in product(ACCOUNTS, ACCOUNTS, (1, 2))
                      if source != target]
GUARDS = {
    "submit": ("(phase: I64) -> I64", "0 <= phase <= 3", "phase == 0", "phase != 0",
               "{ if phase == 0 { return 1; } return 0; }"),
    "settle": ("(phase: I64) -> I64", "0 <= phase <= 3", "phase == 1", "phase != 1",
               "{ if phase == 1 { return 1; } return 0; }"),
    "covered": ("(available: I64, quantity: I64) -> I64", "0 <= available <= 3 and 1 <= quantity <= 2",
                "available >= quantity", "available < quantity", "{ if available >= quantity { return 1; } return 0; }"),
}
VARIANTS = {"safety": ("SafetySpec", False, False, True, None),
            "progress": ("ProgressSpec", False, False, True, None),
            "double_debit": ("SafetySpec", True, False, True, "Invariant Safety is violated"),
            "split_publish": ("SafetySpec", False, True, True, "Invariant Safety is violated"),
            "no_fair_first": ("ProgressSpec", False, False, False, "Temporal properties were violated")}


def digest(raw):
    """Identify exact source, typed contracts and generated inputs."""
    return sha256(raw).hexdigest()


def author(client):
    """Verify the exact scalar source contracts and extract their production proof inputs."""
    authored = {}
    for operation, (signature, pre, yes, no, body) in GUARDS.items():
        name = f"t35_{operation}"
        work = client.call("create_package", {"name": name, "language_version": PRICE["VERSION"]})
        edit = PRICE["change"](client, work, name, [PRICE["edition"]("1"), *PRICE["declaration"](
            name, "guard", signature, body, pre, (f"({yes}) or result == 0", f"({no}) or result == 1"))])
        report = client.call("verify_workspace", PRICE["scope"](edit))["report"]["report"]
        assert report["status"] == "VERIFIED"
        ir, = (contract for procedures in report["contract_ir"].values() for contract in procedures.values())
        assert ir["returns"] == "I64" and all(cell["type"] == "I64" for cell in ir["parameters"])
        published = client.call("commit_workspace", PRICE["scope"](edit))
        authored[operation] = (published, {"name": name, "ids": edit["identities"], "ir": ir})
    return authored


def contract_model(observed):
    """Generate TLA eligibility predicates from exact result-zero implications."""
    lines = []
    for name, (_, record) in observed.items():
        ir = record["ir"]
        clauses, index = next((predicate["args"], index) for predicate in ir["ensures"] if predicate["op"] == "or"
                              for index, node in enumerate(predicate["args"]) if node["op"] == "==" and
                              node["args"][0].get("name") == "result" and node["args"][1].get("value") == "0")
        args = ", ".join(arg["name"] for arg in ir["parameters"])
        guard = r" \/ ".join(SUPPORT["translate"](clause) for i, clause in enumerate(clauses) if i != index)
        lines.append(f"{name.title()}Guard({args}) == {guard}")
    return TEMPLATE.read_text().replace("@GENERATED_GUARDS@", "\n".join(lines))


def initial(home):
    """Initialize a bank with frozen origin balances and empty records."""
    return home, home, (0, 0, 0), (0, 0, 0), ()


def replace(row, position, value):
    """Update one one-based account or request position in a finite tuple."""
    return (*row[:position - 1], value, *row[position:])


def reference(state, action, identifier, payload=0):
    """Compute one independent public operation using the current legal settlement prefix."""
    home, balances, binding, phases, journal = state
    existing, phase = binding[identifier - 1], phases[identifier - 1]
    if action == "Submit":
        if existing:
            return ("Conflict" if existing != payload else ("Missing", "Pending", "Paid", "Declined")[phase]), state
        return "Pending", (home, balances, replace(binding, identifier, payload), replace(phases, identifier, 1), journal)
    if phase != 1:
        return ("Missing", "Pending", "Paid", "Declined")[phase], state
    source, target, quantity = PAYLOADS[existing]
    enough = balances[source - 1] >= quantity
    if enough:
        balances = replace(replace(balances, source, balances[source - 1] - quantity),
                           target, balances[target - 1] + quantity)
    reply, decided = ("Paid", 2) if enough else ("Declined", 3)
    return reply, (home, balances, binding, replace(phases, identifier, decided), (*journal, identifier))


def ref_graph():
    """Enumerate all valid starting triples and quotient worker-equivalent state transitions."""
    seen = {initial(home) for home in product(range(3), repeat=3) if sum(home) == 3}
    work = deque(sorted(seen))
    edges = set()
    while work:
        before = work.popleft()
        _, _, binding, phase, _ = before
        for identifier in IDS:
            if not binding[identifier - 1]:
                moves = (("Submit", payload) for payload in range(1, 13))
            elif phase[identifier - 1] == 1:
                moves = (("Settle", 0),)
            else:
                moves = ()
            for cmd, payload in moves:
                _, after = reference(before, cmd, identifier, payload)
                edges.add((before, cmd, after))
                if after not in seen:
                    seen.add(after)
                    work.append(after)
    return seen, edges


def state_from(text):
    """Decode exact observed TLC state arrays without interpreting the action model."""
    fields = dict(re.findall(r"\b(home|balances|bindings|stages|journal) = (<<[^>]*>>)", text))
    return tuple(tuple(map(int, re.findall(r"\d+", fields[name]))) for name in ("home", "balances", "bindings", "stages", "journal"))


def compare(path, expected):
    """Compare every reachable state and every distinct TLC transition as recorded by TLC."""
    states, records = {}, []
    with path.open() as review:
        for line in review:
            edge = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', line)
            node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', line)
            if edge:
                records.append(edge.groups())
            elif node:
                states[node[1]] = state_from(json.loads(node[2]))
    all_edges = {(states[src], "Settle" if name == "Resolve" else name, states[dst]) for src, dst, name in records}
    assert len(states) == len(expected[0]) and set(states.values()) == expected[0]
    assert all_edges == expected[1], (len(all_edges), len(expected[1]), list(all_edges - expected[1])[:2])
    return {"states": len(states), "unique_edges": len(all_edges), "edge_rows": len(records),
            "by_operation": Counter(name for _, name, _ in all_edges)}


def tlc(jar, directory, model, case):
    """Run the explicit safety, progress or fault configuration and retain its actual witness."""
    directory.mkdir()
    spec, twice, split, fair, expected = VARIANTS[case]
    flags = f"DoubleDebit = {str(twice).upper()} SplitPublish = {str(split).upper()} FairFirst = {str(fair).upper()}"
    config = f"SPECIFICATION {spec}\nCONSTANTS {flags}\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n"
    if spec == "ProgressSpec":
        config += "PROPERTY EventuallySettled\n"
    (directory / "Bank.tla").write_text(model)
    (directory / f"{case}.cfg").write_text(config)
    cmd = ["java", "-Xmx1024m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC", "-workers", "1",
           "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case == "safety":
        cmd.extend(("-dump", "dot,actionlabels", "graph.dot"))
    cmd.append("Bank")
    proc = subprocess.run(cmd, cwd=directory, capture_output=True, text=True, timeout=300)
    lines = proc.stdout.splitlines()
    counts = [match for line in lines if (match := SUPPORT["COUNTS"].search(line))]
    witness = []
    if expected:
        assert proc.returncode != 0 and expected in proc.stdout, proc.stdout + proc.stderr
        first = next(i for i, line in enumerate(lines) if expected in line)
        last = next(i for i in range(first, len(lines)) if SUPPORT["COUNTS"].search(lines[i]))
        witness = [line for line in lines[first:last] if not line.startswith("Finished checking temporal")]
    else:
        assert proc.returncode == 0 and "No error has been found" in proc.stdout, proc.stdout + proc.stderr
    assert counts
    return {"version": lines[0], "exit": proc.returncode, "generated": int(counts[-1][1]),
            "distinct": int(counts[-1][2]), "pending": int(counts[-1][3]), "witness": witness}


def host_step(state, guards, command):
    """Check exact native decisions and update all observable host fields once."""
    home, balances, binding, phases, journal = state
    action, identifier, payload = command
    phase = phases[identifier - 1]
    if action == "Submit":
        if not guards["submit"](phase):
            return ("Conflict" if binding[identifier - 1] != payload else ("Missing", "Pending", "Paid", "Declined")[phase]), state
        return "Pending", (home, balances, replace(binding, identifier, payload), replace(phases, identifier, 1), journal)
    if not guards["settle"](phase):
        return ("Missing", "Pending", "Paid", "Declined")[phase], state
    source, target, quantity = PAYLOADS[binding[identifier - 1]]
    paid = guards["covered"](balances[source - 1], quantity)
    changed = list(balances)
    if paid:
        changed[source - 1] -= quantity
        changed[target - 1] += quantity
    return ("Paid" if paid else "Declined"), (home, tuple(changed), binding, replace(phases, identifier, 3 - paid), (*journal, identifier))


def race(baseline, guards, commands, first):
    """Overlap invocations and exercise both real host serialization orders intentionally."""
    state = baseline
    gate, lock, ready = Barrier(2), Lock(), Event()

    def attempt(index):
        """Pause both workers at invocation and apply the chosen arbitration order."""
        nonlocal state
        gate.wait(timeout=4)
        if index != first:
            assert ready.wait(4)
        with lock:
            reply, state = host_step(state, guards, commands[index])
        if index == first:
            ready.set()
        return reply

    with ThreadPoolExecutor(max_workers=2) as pool:
        jobs = [pool.submit(attempt, i) for i in range(2)]
        replies = tuple(job.result(timeout=6) for job in jobs)
    possible, witnesses = {}, []
    for order in permutations((0, 1)):
        expected = baseline
        for index in order:
            possible[index], expected = reference(expected, *commands[index])
        if expected == state and replies == (possible[0], possible[1]):
            witnesses.append(order)
    observed_order = (first, 1 - first)
    assert observed_order in witnesses
    return {"commands": commands, "replies": replies, "serial": observed_order, "witnesses": witnesses, "state": state}


def native_tests(client, authored):
    """Exhaust scalar guards and check observable transfers in concrete overlapping histories."""
    suites = {"submit": (tuple(product(range(4))), lambda state: state == 0),
              "settle": (tuple(product(range(4))), lambda state: state == 1),
              "covered": (tuple(product(range(4), (1, 2))), lambda balance, qty: balance >= qty)}
    a = PAYLOADS.index((1, 2, 2))
    b = PAYLOADS.index((1, 3, 1))
    opposing = PAYLOADS.index((2, 1, 1))
    entries = ((initial((2, 1, 0)), (("Submit", 1, a), ("Submit", 1, b))),
               (initial((2, 1, 0)), (("Submit", 1, a), ("Submit", 2, opposing))),
               (reference(initial((2, 1, 0)), "Submit", 1, a)[1], (("Settle", 1, 0), ("Settle", 1, 0))),
               (reference(reference(initial((2, 1, 0)), "Submit", 1, a)[1], "Submit", 2, b)[1],
                (("Settle", 1, 0), ("Settle", 2, 0))),
               (reference(reference(initial((2, 1, 0)), "Submit", 1, a)[1], "Submit", 2, opposing)[1],
                (("Settle", 1, 0), ("Settle", 2, 0))))
    catalogs, result = [], {}
    for optimize in (False, True):
        functions = {}
        for name, (publication, row) in authored.items():
            built = client.call("build_package", {"snapshot_id": publication["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            entry = getattr(ctypes.CDLL(built["artifact"]), f'llmlang_c_{row["name"]}_guard')
            cases, expected = suites[name]
            entry.argtypes = (ctypes.c_int64,) * len(cases[0])
            entry.restype = ctypes.c_int64
            values = [entry(*case) for case in cases]
            assert values == [int(expected(*case)) for case in cases]
            result[name] = {"inputs": cases, "values": values}
            functions[name] = entry
        catalogs.append([race(start, functions, actions, order) for (start, actions), order in product(entries, (0, 1))])
    assert catalogs[0] == catalogs[1]
    return result, catalogs[0]


def main():
    """Check full finite source guard projection and scoped concurrent host execution."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("tlc", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t35-") as folder:
        work = Path(folder)
        try:
            with PRICE["server"](args.server, work / "catalog") as client:
                guards = author(client)
                native, histories = native_tests(client, guards)
        finally:
            PRICE["shutdown_suite_daemons"]()
        generated = contract_model(guards)
        outcomes = {case: tlc(args.tlc, work / case, generated, case) for case in VARIANTS}
        matches = compare(work / "safety" / "graph.dot", ref_graph())
        loop = "\n".join(outcomes["no_fair_first"]["witness"])
        assert "Stuttering" in loop
        stalled = state_from(loop)
        assert stalled[3][0] == 1 and not (set(stalled[3][1:]) & {1})
        if args.generated:
            args.generated.mkdir()
            (args.generated / "Bank.tla").write_text(generated)
            for case in VARIANTS:
                (args.generated / f"{case}.cfg").write_bytes((work / case / f"{case}.cfg").read_bytes())
    print(json.dumps({"python": platform.python_version(), "server_sha256": digest(args.server.read_bytes()),
                      "tlc_sha256": digest(args.tlc.read_bytes()), "java": subprocess.check_output(
                          ["java", "-version"], stderr=subprocess.STDOUT, text=True).splitlines()[0],
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, T31, ROOT / "agent-test-tasks/examples/T35-concurrent-bank-transfers.md")},
                      "guards": {name: row for name, (_, row) in guards.items()}, "native": native, "races": histories,
                      "generated_sha256": digest(generated.encode()), "graph": matches, "tlc": outcomes},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
