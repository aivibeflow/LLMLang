"""One transfer against an immutable three-account ledger."""
from typing import NamedTuple


class Entry(NamedTuple):
    key: int
    source: int
    destination: int
    amount: int


class State(NamedTuple):
    balances: tuple[int, int, int]
    journal: tuple[Entry, ...]


def transfer(state: State, request: Entry, fail_write: bool) -> tuple[str, State]:
    balances, journal = state
    key, src, dst, amount = request
    for old in journal:
        if old.key == key:
            return ("Replayed" if old == request else "Conflict"), state
    if src == dst:
        return "SameAccount", state
    if balances[src] < amount:
        return "Insufficient", state
    if balances[dst] + amount > 10:
        return "Full", state
    if len(journal) == 3:
        return "JournalFull", state

    updated = list(balances)
    updated[src] -= amount
    updated[dst] += amount
    staged = State((updated[0], updated[1], updated[2]), journal)
    if fail_write:
        return "WriteFailed", staged if len(journal) == 2 else state
    return "Posted", State(staged.balances, journal + (request,))
