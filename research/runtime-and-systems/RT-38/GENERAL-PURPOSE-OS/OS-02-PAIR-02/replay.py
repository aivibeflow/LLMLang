"""Check PAIR edit subjects independently of the producer's receipt selector."""
from dataclasses import dataclass
import re


@dataclass(frozen=True)
class Event:
    line: int
    arm: int
    generation: int
    op: str
    src: int
    dst: int
    status: int
    value: int


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def expected(lines):
    # Keep every non-receipt byte in the source. Match the guest's wire grammar.
    pattern = rb"PAIR (\d+) (\d+) ([a-z]+) (\d+) (\d+) (\d+) (\d+)\r?\n"
    events = []
    for index, raw in enumerate(lines):
        if raw.lstrip().startswith(b"PAIR"):
            match = re.fullmatch(pattern, raw)
            require(match, ("bad PAIR", index + 1))
            arm, generation, op, *tail = match.groups()
            events.append(Event(index, int(arm), int(generation), op.decode(), *map(int, tail)))

    def group(arm, generation, op):
        return [e for e in events if (e.arm, e.generation, e.op) == (arm, generation, op)]

    def one(*key):
        event, = group(*key)
        return event

    def change(event, column, value):
        raw = lines[event.line]
        token = list(re.finditer(rb"\S+", raw))[column]
        require(int(token.group()) != value, ("no change", event))
        return {event.line: raw[:token.start()] + str(value).encode() + raw[token.end():]}

    # Cross-check retirement against granted leases. The completion endpoint
    # immediately follows the reserved frame range even on a partial grant.
    first, second = group(0, 2, "cancel")
    require([(e.src, e.dst) for e in (first, second)] ==
            [(e.src, e.dst) for e in group(0, 2, "address")], "cancel lineage")
    yield "omit", {first.line: b""}
    yield "duplicate", {first.line: lines[first.line] * 2}
    yield "order", {first.line: lines[second.line], second.line: lines[first.line]}
    yield "policy", change(one(1, 0, "begin"), 1, 0)

    for arm, operation in enumerate(("central", "local")):
        pending = one(arm, 2, "pending")
        denied, = [e for e in group(arm, 2, operation) if e.status]
        require((denied.src, denied.dst, denied.status, denied.value) ==
                (pending.src, pending.dst - 1, 10, 0), "pressure endpoint")
        if arm == 0:
            yield "pressure", change(denied, 6, 0)

    revoke = one(1, 2, "revoke")
    require(revoke.src == one(1, 2, "delegate").src, "revoked region")
    yield "revoke", change(revoke, 4, one(1, 1, "delegate").src)
    yield "owner", change(one(1, 3, "open"), 2, revoke.generation)
    sibling = group(1, 1, "reread")[0]
    address = group(1, 1, "address")[0]
    require((sibling.src, sibling.dst, sibling.value) ==
            (address.src, address.dst, address.value), "sibling lease")
    yield "sibling", change(sibling, 7, address.value ^ 4096)
    reuse = group(0, 0, "reuse")[0]
    base = group(0, 1, "address")[0].value
    require(reuse.value == base, "refill origin")
    yield "reuse", change(reuse, 7, base ^ 4096)
    returned = one(1, 0, "return")
    cookie = one(0, 0, "reserve").value
    require(returned.value == cookie, "reservation")
    yield "cookie", change(returned, 7, cookie ^ 1)
    summary, = [i for i, raw in enumerate(lines) if raw.startswith(b"Test suite ")]
    yield "summary", {summary: lines[summary].replace(b"passed.", b"failed.", 1)}
