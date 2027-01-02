"""Immutable publication log and recovery view for a single package."""
from typing import NamedTuple


class Request(NamedTuple):
    key: str
    base: int
    payload: str


class Reply(NamedTuple):
    status: str
    revision: int


Log = tuple[Request, ...]


def recover(log: Log) -> tuple[int, str]:
    return len(log), log[-1].payload if log else "root"


def publish(log: Log, request: Request,
            stop: str = "none") -> tuple[Reply | None, Log]:
    if stop == "before":
        return None, log
    for revision, previous in enumerate(log, 1):
        if request.key == previous.key:
            if previous == request:
                reply = Reply("Published", revision)
            else:
                reply = Reply("KeyConflict", len(log))
            break
    else:
        if request.base != len(log):
            reply = Reply("Conflict", len(log))
        else:
            log = log + (request,)
            reply = Reply("Published", len(log))
    return (None if stop == "after" else reply), log
