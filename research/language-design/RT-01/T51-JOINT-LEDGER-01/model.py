"""Decode the exact TLC observation graph and enumerate it independently."""

from ast import literal_eval
from collections import deque
from dataclasses import dataclass, replace
from itertools import product
import json
import re

MOVES = (-4, -3, -2, -1, 1, 2, 3, 4)
CLIENTS = ("X", "Y")
EMPTY = (0, 0, -1)


@dataclass(frozen=True)
class Snapshot:
    """Complete public state plus each client's phase and saved view."""

    initial: tuple
    commands: tuple
    a: int
    b: int
    rev: int
    phase: tuple = ("pending", "pending")
    saved: tuple = (EMPTY, EMPTY)
    ledger: tuple = ()


def decision(a, b, delta):
    """Use separate source and destination lanes to define required precedence."""
    lanes = [a, b]
    source, dest = (0, 1) if delta > 0 else (1, 0)
    amount = abs(delta)
    if lanes[source] < amount:
        return "Insufficient", a, b
    if lanes[dest] > 5 - amount:
        return "Full", a, b
    lanes[source] -= amount
    lanes[dest] += amount
    return "Posted", *lanes


def select(pair, index, value):
    """Replace one lane while preserving the other."""
    result = list(pair)
    result[index] = value
    return tuple(result)


def transition(state, client, stale=False):
    """Construct the next observation for one directed client action."""
    phase = state.phase[client]
    a, b, rev = state.a, state.b, state.rev
    if phase == "done":
        return None
    if phase == "pending":
        return "Read", replace(state, phase=select(state.phase, client, "ready"),
                               saved=select(state.saved, client, (a, b, rev)))
    sa, sb, sr = state.saved[client]
    saved = select(state.saved, client, EMPTY)
    if sr != rev and not stale:
        return "Publish", replace(state, saved=saved, phase=select(state.phase, client, "pending"))
    status, updated_a, updated_b = decision(sa, sb, state.commands[client])
    receipt = CLIENTS[client], status, updated_a, updated_b, rev + 1
    return "Publish", replace(state, a=updated_a, b=updated_b, rev=rev + 1, saved=saved,
                              phase=select(state.phase, client, "done"), ledger=state.ledger + (receipt,))


def safe(state):
    """Check all observable ledger invariants against serial execution."""
    assert state.rev == len(state.ledger) and len(state.ledger) <= 2
    assert min(state.a, state.b) >= 0 and max(state.a, state.b) <= 5 and state.a + state.b == sum(state.initial)
    a, b = state.initial
    for revision, row in enumerate(state.ledger, 1):
        client = CLIENTS.index(row[0])
        status, a, b = decision(a, b, state.commands[client])
        assert row == (row[0], status, a, b, revision)
    assert (a, b) == (state.a, state.b)


def enumerate_graph():
    """Explore the full state space with public commands and no fairness assumption."""
    initial = {Snapshot((a, b), (x, y), a, b, 0)
               for a, b, x, y in product(range(6), range(6), MOVES, MOVES)}
    pending = deque(initial)
    visited = set(initial)
    edges = set()
    while pending:
        state = pending.popleft()
        safe(state)
        for client in range(2):
            step = transition(state, client)
            if step is None:
                continue
            name, after = step
            edges.add((state, name, after))
            if after not in visited:
                visited.add(after)
                pending.append(after)
    return visited, edges


NODE = re.compile(r'^(-?\d+) \[label=("(?:[^"\\]|\\.)*")')
EDGE = re.compile(r'^(-?\d+) -> (-?\d+) \[label="(Read|Publish)"')


def record(value):
    """Decode two named lanes from TLC's record literal."""
    if value.startswith("[X |-> "):
        value = "(" + value.removeprefix("[X |-> ").removesuffix("]").replace(", Y |-> ", ", ") + ",)"
    value = value.replace("<<", "[").replace(">>", "]")
    parsed = literal_eval(value)

    def frozen(item):
        return tuple(map(frozen, item)) if isinstance(item, (list, tuple)) else item

    return frozen(parsed)


def dot_state(text):
    """Decode one concrete TLC state preserving the saved snapshots and receipts."""
    fields = {}
    for line in text.splitlines():
        name, value = line.removeprefix("/\\ ").split(" = ", 1)
        fields[name] = record(value)
    return Snapshot(**fields)


def dot_graph(path):
    """Read TLC states, deduplicate exact action edges and retain their source count."""
    states, edges = {}, []
    for line in path.read_text().splitlines():
        found = NODE.match(line)
        if found:
            identity, label = found.groups()
            states[identity] = dot_state(json.loads(label))
        else:
            found = EDGE.match(line)
            if found:
                source, target, action = found.groups()
                edges.append((source, action, target))
    return set(states.values()), {(states[source], action, states[target]) for source, action, target in edges}, len(edges)
