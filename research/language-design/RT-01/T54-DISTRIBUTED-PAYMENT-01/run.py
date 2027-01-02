"""Verify guard bindings, enumerate the whole payment graph and replay separate durable stores."""

import argparse
from collections import Counter, deque
import ctypes as c
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import runpy
import sqlite3
import subprocess
from tempfile import TemporaryDirectory

from durable import experiments

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T31 = HERE.parent / "T31-FIFO-MUTEX-01/run.py"
SUPPORT = runpy.run_path(str(T31))
PRICE = SUPPORT["PRICE"]
TEMPLATE = HERE / "Payment.template.tla"
FIELDS = ("original_s", "original_b", "amount", "wallet", "bank", "escrow", "stage", "verdict",
          "cancel", "dispatched", "channel", "last_loss")
CONFIG = {"safety": ("SafetySpec", False, True, ""), "progress": ("ProgressSpec", False, True, ""),
          "refund": ("SafetySpec", True, True, "Invariant Safety is violated"),
          "no_reply": ("ProgressSpec", False, False, "Temporal properties were violated")}
SPECS = {"hold": ("available", "0 <= available <= 3 and 1 <= quantity <= 3",
                  "available >= quantity", "available < quantity"),
         "credit": ("baseline", "0 <= baseline <= 4 and 1 <= quantity <= 3",
                    "baseline + quantity <= 4", "baseline + quantity > 4")}


def digest(raw):
    """Identify exact artifact and tool content."""
    return sha256(raw).hexdigest()


def translate(expression):
    """Project only the boolean comparison and bounded addition fragment used in credit."""
    op = expression["op"]
    if op in ("variable", "literal"):
        return SUPPORT["translate"](expression)
    operators = {"<=": "<=", ">=": ">=", "+": "+"}
    assert op in operators
    return "(" + f" {operators[op]} ".join(map(translate, expression["args"])) + ")"


def publisher(client):
    """Publish and compile the two checked local authorization predicates."""
    typed, declarations, modes = {}, [], {"O0": {}, "O3": {}}
    for name, (argument, input_range, yes, no) in SPECS.items():
        package = "t54_" + name
        workspace = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
        body = f"{{ if {yes} {{ return 1; }} return 0; }}"
        changed = PRICE["change"](client, workspace, name, [PRICE["edition"]("1"), *PRICE["declaration"](
            package, name, f"({argument}: I64, quantity: I64) -> I64", body, input_range,
            (f"({yes}) or result == 0", f"({no}) or result == 1"))])
        report = client.call("verify_workspace", PRICE["scope"](changed))["report"]["report"]
        assert report["status"] == "VERIFIED"
        ir, = [row for contracts in report["contract_ir"].values() for row in contracts.values()]
        typed[name] = {"identities": changed["identities"], "contract_ir": ir, "status": report["status"]}
        positives = [(items["args"], i) for items in ir["ensures"] if items["op"] == "or"
                     for i, row in enumerate(items["args"]) if row["op"] == "==" and
                     any(value.get("name") == "result" for value in row["args"]) and
                     any(value.get("value") in (0, "0") for value in row["args"])]
        (terms, skip), = positives
        args = ", ".join(p["name"] for p in ir["parameters"])
        declarations.append(f"{name.title()}Guard({args}) == " + r" \/ ".join(
            translate(term) for i, term in enumerate(terms) if i != skip))
        published = client.call("commit_workspace", PRICE["scope"](changed))
        for label, mode in modes.items():
            native = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": label == "O3"})
            call = getattr(c.CDLL(native["artifact"]), f"llmlang_c_{package}_{name}")
            call.argtypes = [c.c_int64, c.c_int64]
            call.restype = c.c_int64
            for balance, quantity in product(range(4 if name == "hold" else 5), range(1, 4)):
                expected = balance >= quantity if name == "hold" else balance + quantity <= 4
                assert call(balance, quantity) == int(expected)
            mode[name] = call
    return TEMPLATE.read_text().replace("@GENERATED_GUARDS@", "\n".join(declarations)), typed, modes


def edges(state):
    """Independently model each step with explicit immutable decisions and economic quantities."""
    initial_s, initial_b, amount, wallet, bank, escrow, stage, verdict, cancel, sent, wire, lost = state
    previous = dict(zip(FIELDS, state, strict=True))

    def new(**fields):
        """Return an observed successor without mutating the original state."""
        return tuple(fields.get(key, previous[key]) for key in FIELDS)

    if stage == 0:
        if wallet < amount:
            yield "Start", new(stage=3, last_loss=False)
        else:
            yield "Start", new(wallet=wallet - amount, escrow=amount, stage=1, last_loss=False)
    if stage and not cancel:
        if stage == 1:
            yield "Cancel", new(stage=4, cancel=1, escrow=0, wallet=wallet + escrow, last_loss=False)
        else:
            yield "Cancel", new(cancel=2, last_loss=False)
    if stage == 1:
        yield "Dispatch", new(dispatched=True, stage=2, last_loss=False)
    if stage == 2 and 1 not in wire:
        yield "SendInstruction", new(channel=wire | {1}, last_loss=False)
    if 1 in wire:
        decision = verdict if verdict else (1 if bank + amount <= 4 else 2)
        value = bank + amount if verdict == 0 and decision == 1 else bank
        yield "DeliverInstruction", new(bank=value, verdict=decision, channel=wire - {1}, last_loss=False)
    if verdict and 2 not in wire:
        yield "SendReply", new(channel=wire | {2}, last_loss=False)
    if 2 in wire:
        if stage != 2:
            yield "DeliverReply", new(channel=wire - {2}, last_loss=False)
        elif verdict == 1:
            yield "DeliverReply", new(channel=wire - {2}, escrow=0, stage=5, last_loss=False)
        else:
            yield "DeliverReply", new(channel=wire - {2}, wallet=wallet + escrow, escrow=0, stage=6, last_loss=False)
    for message in wire:
        yield "Lose", new(channel=wire - {message}, last_loss=True)
    yield "Restart", state


def reference():
    """Cover every initial triple and compare concrete state-changing edges separately from stutter."""
    states = {(s, b, amount, s, b, 0, 0, 0, 0, False, frozenset(), False)
              for s, b, amount in product(range(4), range(4), range(1, 4))}
    seen, pending = set(states), deque(sorted(states, key=lambda row: row[:3]))
    transitions = set()
    while pending:
        before = pending.popleft()
        assert before[0] + before[1] == before[3] + before[4] + (0 if before[7] == 1 else before[5])
        for label, after in edges(before):
            if after != before:
                transitions.add((before, label, after))
            if after not in seen:
                pending.append(after)
                seen.add(after)
    return seen, transitions


def decode(text):
    """Decode a full concrete TLC payment observation."""
    fields = {}
    for k, v in re.findall(r"\b(\w+) = (\{[^}]*\}|TRUE|FALSE|\d+)", text):
        fields[k] = (frozenset(map(int, re.findall(r"\d+", v))) if v.startswith("{")
                     else v == "TRUE" if v in ("TRUE", "FALSE") else int(v))
    return tuple(fields[name] for name in FIELDS)


def compare(path, expected):
    """Compare all complete graph observations, ignoring only intentional restart stutters."""
    states, edges = {}, []
    for row in path.read_text().splitlines():
        move = re.match(r'^(-?\d+) -> (-?\d+) \[label="([^"]+)"', row)
        node = re.match(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")', row)
        if move:
            edges.append(move.groups())
        elif node:
            states[node[1]] = decode(json.loads(node[2]))
    moved = {(states[a], label.removesuffix("Any"), states[b]) for a, b, label in edges if a != b}
    assert set(states.values()) == expected[0] and moved == expected[1]
    return {"states": len(states), "edges": len(moved), "edge_rows": len(edges),
            "by_action": Counter(label for _, label, _ in moved)}


def tlc(jar, folder, model, case):
    """Run the selected model and preserve the exact TLC negative witness."""
    spec, refund, fair, expected = CONFIG[case]
    folder.mkdir()
    config = (f"SPECIFICATION {spec}\nCONSTANTS RefundAfterDispatch = {str(refund).upper()} "
              f"FairReply = {str(fair).upper()}\nINVARIANT Safety\nCHECK_DEADLOCK FALSE\n")
    if spec == "ProgressSpec":
        config += "PROPERTY Finality\n"
    (folder / "Payment.tla").write_text(model)
    (folder / f"{case}.cfg").write_text(config)
    command = ["java", "-Xmx512m", "-XX:+UseParallelGC", "-cp", str(jar), "tlc2.TLC",
               "-workers", "1", "-seed", "5503", "-fp", "0", "-config", f"{case}.cfg"]
    if case == "safety":
        command.extend(("-dump", "dot,actionlabels", "graph.dot"))
    proc = subprocess.run(command + ["Payment"], cwd=folder, text=True, capture_output=True, timeout=135)
    lines = proc.stdout.splitlines()
    counts = [m for line in lines if (m := SUPPORT["COUNTS"].search(line))]
    witness = []
    if expected:
        assert expected in proc.stdout and proc.returncode != 0, proc.stdout + proc.stderr
        begin = next(i for i, line in enumerate(lines) if expected in line)
        end = next(i for i, line in enumerate(lines[begin:], begin) if SUPPORT["COUNTS"].search(line))
        witness = [line for line in lines[begin:end] if not line.startswith("Finished checking temporal")]
    else:
        assert not proc.returncode and "No error has been found" in proc.stdout, proc.stdout + proc.stderr
    assert counts
    return {"version": lines[0], "states": int(counts[-1][2]), "exit": proc.returncode, "witness": witness}


def main():
    """Run local proofs, whole-graph correspondence and separate SQLite process cuts."""
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("server", "lean", "tlc"):
        parser.add_argument(label, type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    proof = HERE / "Settlement.lean"
    axioms = subprocess.check_output([str(args.lean), "-DwarningAsError=true", str(proof)],
                                     timeout=45, text=True).splitlines()
    allowed = {"propext", "Classical.choice", "Quot.sound"}
    assert len(axioms) == 8 and all(set(line.partition("[")[2].rstrip("]").split(", ")) <= allowed
                                    for line in axioms if "[" in line)
    with TemporaryDirectory(prefix="llmlang-t54-") as directory:
        folder = Path(directory)
        try:
            with PRICE["server"](args.server, folder / "catalog") as client:
                model, typed, modes = publisher(client)
        finally:
            PRICE["shutdown_suite_daemons"]()
        expected = reference()
        runs = {case: tlc(args.tlc, folder / case, model, case) for case in CONFIG}
        graph = compare(folder / "safety/graph.dot", expected)
        assert graph["states"] == runs["progress"]["states"]
        last_refund = decode("\n".join(runs["refund"]["witness"]).rsplit("State ", 1)[-1])
        s, b, amount, wallet, bank, escrow, stage, verdict, *_ = last_refund
        assert (stage, verdict, escrow) == (4, 1, 0) and wallet + bank == s + b + amount
        cycle = "\n".join(runs["no_reply"]["witness"])
        states = re.split(r"State \d+:", cycle)
        last_state = decode(states[-1])
        assert "Back to state" in cycle and last_state[6] == 2 and last_state[7] == 1 and 2 in last_state[10]
        histories = {}
        for label, guards in modes.items():
            site_dir = folder / label
            site_dir.mkdir()
            histories[label] = experiments(site_dir, guards, expected[1])
        assert histories["O0"] == histories["O3"]
        if args.generated:
            args.generated.mkdir()
            (args.generated / "Payment.tla").write_text(model)
            for case in CONFIG:
                (args.generated / f"{case}.cfg").write_bytes((folder / case / f"{case}.cfg").read_bytes())
    print(json.dumps({"graph": graph, "tlc": runs, "bindings": typed, "model_sha256": digest(model.encode()),
                      "local_proof_axioms": axioms, "native": histories, "python": platform.python_version(),
                      "sqlite": sqlite3.sqlite_version, "guard_matrix_per_build": {"hold": 12, "credit": 15},
                      "tools": {name: digest(getattr(args, name).read_bytes()) for name in ("server", "lean", "tlc")},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), HERE / "durable.py", TEMPLATE, proof, T31,
                          ROOT / "agent-test-tasks/examples/T54-distributed-payments.md")}},
                     indent=2, sort_keys=True, default=sorted))


if __name__ == "__main__":
    main()
