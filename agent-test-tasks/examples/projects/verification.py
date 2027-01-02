"""Read-only admission of a bound call from two proof obligations."""
from dataclasses import dataclass
from typing import Literal

Status = Literal["Proved", "Failed", "Unknown", "Unsupported", "Conditional"]


@dataclass(frozen=True)
class Goal:
    role: Literal["caller", "provider"]
    query: str
    premises: str


@dataclass(frozen=True)
class Receipt:
    goal: Goal
    status: Status
    path: str
    certified: bool
    replay_ok: bool


Decision = tuple[Status, int | None]


def resolve(goal: Goal, rows: tuple[Receipt, ...], path: str, fresh: Status) -> Decision:
    for index, row in enumerate(rows):
        if row.goal != goal or row.status != "Proved":
            continue
        usable = row.replay_ok if row.certified else row.path == path
        if usable:
            return "Proved", index
    return fresh, None


def admit(caller: Goal, provider: Goal, rows: tuple[Receipt, ...], path: str,
          caller_fresh: Status, provider_fresh: Status) -> tuple[Decision, Decision, bool]:
    left = resolve(caller, rows, path, caller_fresh)
    right = resolve(provider, rows, path, provider_fresh)
    return left, right, left[0] == right[0] == "Proved"
