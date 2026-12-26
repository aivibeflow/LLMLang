"""Independently reconstruct hierarchical charges from reservations and first-use events."""

from collections import Counter, deque
from itertools import product
from typing import NamedTuple

CAPS = ((4, 3, 2), (5, 3, 3))
JOBS = (0, 1)
KINDS = (0, 1, 2)


class State(NamedTuple):
    caps: tuple
    use_amount: tuple
    outcome: tuple
    group: tuple
    left: tuple
    status: tuple = (0, 0)
    events: tuple = ()
    replies: tuple = (0, 0, 0, 0, 0, 0)


def patch(row, index, value):
    """Update one named slot without mutating an earlier observation."""
    return (*row[:index], value, *row[index + 1:])


def split(state):
    """Project materialized charges independently from immutable original spending sites."""
    spent = tuple(sum(cost for _, site, cost in state.events if site == group) for group in (1, 2))
    reserved = tuple(sum(reservation for reservation, assigned, closed in
                         zip(state.left, state.group, state.status, strict=True) if assigned == group and not closed)
                     for group in (1, 2))
    children = tuple(a + b for a, b in zip(spent, reserved, strict=True))
    charges = (sum(children), *children)
    origins = tuple(next((site for job, site, _ in state.events if job == i), 0) for i in JOBS)
    return charges, spent, origins


def apply(state, job, command):
    """Process one command by appending immutable spending or changing only live reservations."""
    slot = 3 * job + command
    if state.replies[slot]:
        return state, state.replies[slot], True
    assigned = state.group[job]
    remaining = state.left[job]
    outcome = state
    if state.status[job]:
        reply = 1
    elif command == 0:
        destination = 3 - assigned
        charges, _, _ = split(state)
        if charges[destination] + remaining > state.caps[destination]:
            reply = 4
        else:
            outcome = state._replace(group=patch(state.group, job, destination))
            reply = 3
    elif command == 1:
        quantity = state.use_amount[job]
        if remaining < quantity:
            reply = 2
        else:
            origin = (job, assigned, quantity)
            outcome = state._replace(left=patch(state.left, job, remaining - quantity),
                                     events=tuple(sorted((*state.events, origin))))
            reply = 5
    else:
        outcome = state._replace(left=patch(state.left, job, 0), status=patch(state.status, job, state.outcome[job]))
        reply = 6
    return outcome._replace(replies=patch(state.replies, slot, reply)), reply, False


def valid_initial():
    """Enumerate both caps, every admitted allocation, both fixed cost and settlement choices."""
    for caps, group, left in product(CAPS, product((1, 2), repeat=2), product(range(1, 4), repeat=2)):
        reservations = (sum(left), *(sum(value for value, assigned in zip(left, group, strict=True) if assigned == site)
                                      for site in (1, 2)))
        if any(value > cap for value, cap in zip(reservations, caps, strict=True)):
            continue
        for use, outcomes in product(product(range(1, 4), repeat=2), product((1, 2), repeat=2)):
            yield State(caps, use, outcomes, group, left)


def projected(state):
    """Produce the exact TLA-visible record for a logical job and immutable spending ledger."""
    charged, spent, origins = split(state)
    return (state.caps, state.use_amount, state.outcome, state.group, state.left, state.status,
            charged, spent, origins, state.replies)


def traverse(initial, retain_edges=False):
    """Reconstruct all reachable states and distinguish first transitions from replays."""
    pending = deque(initial)
    seen = set(pending)
    counts = Counter(initial=len(seen))
    edges = set()
    while pending:
        before = pending.popleft()
        charge, _, _ = split(before)
        assert charge[0] == charge[1] + charge[2] and all(0 <= v <= cap for v, cap in zip(charge, before.caps, strict=True))
        for job, command in product(JOBS, KINDS):
            after, reply, replay = apply(before, job, command)
            if replay:
                assert after == before and reply == before.replies[3 * job + command]
                counts["replay"] += 1
            else:
                counts["first"] += 1
                counts[f"reply_{reply}"] += 1
                if retain_edges:
                    edges.add((projected(before), projected(after)))
                if after not in seen:
                    seen.add(after)
                    pending.append(after)
    return seen, counts, edges


SAMPLE = State((4, 3, 2), (2, 1), (2, 1), (1, 2), (3, 1))
