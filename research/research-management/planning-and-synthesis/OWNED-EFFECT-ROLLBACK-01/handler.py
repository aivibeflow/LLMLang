"""Local scoped handler for one checked-write request and its settlement."""

from collections.abc import Generator
from dataclasses import dataclass, field
from enum import Enum, auto


class Effect(Enum):
    """Identify requests that cross the explicit handler boundary."""

    ACQUIRE = auto()
    REFUSE_RANGE = auto()
    WRITE = auto()
    RESTORE = auto()
    RELEASE = auto()


@dataclass(frozen=True)
class Request:
    """Carry the command and its optional proposed byte."""

    effect: Effect
    proposed: int | None = None


@dataclass(frozen=True)
class Result:
    """Return the primary cause and cleanup dispositions, independent of the handler state."""

    cause: str | None
    cleanup: tuple[str, ...]
    value: int | None


@dataclass
class Handler:
    """Retain local state, owner and public ordered effects for one invocation."""

    current: int
    permits: dict[Effect, bool]
    events: list[str] = field(default_factory=list)
    owned: bool = False
    undo: int | None = None

    def execute(self, request: Request, mutation: str | None) -> bool:
        """Resume with the provider disposition after executing the modeled local effect."""
        effect = request.effect
        if effect is Effect.ACQUIRE:
            assert not self.owned and self.undo is None
            self.owned = permitted = self.permits[effect]
            self.events.append("acquired" if permitted else "acquire_denied")
            return permitted

        assert self.owned
        if effect is Effect.REFUSE_RANGE:
            self.events.append("range")
            return False
        permitted = self.permits[effect]
        if effect is Effect.WRITE:
            assert request.proposed is not None and self.undo is None
            previous, self.current = self.current, request.proposed
            self.undo = None if permitted else previous
            self.events.append("committed" if permitted else "write_partial")
        elif effect is Effect.RESTORE:
            assert self.undo is not None
            if permitted:
                self.current = self.undo
            self.undo = None
            self.events.append("rolled_back" if permitted else "rollback_failed")
        else:
            assert effect is Effect.RELEASE and self.undo is None
            if permitted or mutation == "discard_failed_owner":
                self.owned = False
            if mutation != "omit_release_event":
                self.events.append("released" if permitted else "release_failed")
        return permitted


def checked_write(initial: int, delta: int, maximum: int) -> Generator[Request, bool, Result]:
    """Describe the sequential operation with explicit typed requests and one resumption per request."""
    if not (yield Request(Effect.ACQUIRE)):
        return Result("acquire", (), None)
    proposed = initial + delta
    cleanup = []
    cause = None
    value = None
    if not 0 <= proposed <= maximum:
        yield Request(Effect.REFUSE_RANGE)
        cause = "range"
    elif (yield Request(Effect.WRITE, proposed)):
        value = proposed
    else:
        cause = "write"
        if not (yield Request(Effect.RESTORE)):
            cleanup.append("rollback")
    if not (yield Request(Effect.RELEASE)):
        cleanup.append("release")
    return Result(cause, tuple(cleanup), value)


def observe(case: tuple[int, ...], contract: dict, mutation: str | None = None) -> tuple[int, ...]:
    """Drive one handler and retain the independent terminal and ordered projections."""
    initial, delta, acquire, write, restore, release = case
    provider = Handler(initial, {Effect.ACQUIRE: bool(acquire), Effect.WRITE: bool(write),
                                 Effect.RESTORE: bool(restore), Effect.RELEASE: bool(release)})
    program = checked_write(initial, delta, contract["maximum"])
    request = next(program)
    while True:
        reply = provider.execute(request, mutation)
        try:
            request = program.send(reply)
        except StopIteration as completed:
            result = completed.value
            break
    cause = 0 if result.cause is None else contract["primary"][result.cause]
    cleanup = sum(contract["cleanup"][error] for error in result.cleanup)
    value = -1 if result.value is None else result.value
    return (cause, cleanup, value, provider.current, int(provider.owned),
            *(contract["events"][event] for event in provider.events))
