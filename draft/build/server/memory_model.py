"""Bounded execution witnesses for the proposed ADR-052 source memory model."""

from collections import defaultdict
from dataclasses import dataclass
from enum import StrEnum
from itertools import combinations, product


MAX_EVENTS = 12
MAX_LOCATIONS = 12
MAX_CANDIDATES = 20_000
MODEL_PROFILE = "llmlang.adr-052.bounded.v1"

Edge = tuple[str, str]


class InvalidFixture(ValueError):
    """The typed execution fixture violates an input constraint."""


class UnsupportedFixture(ValueError):
    """This finite model cannot decide the whole fixture."""


class Order(StrEnum):
    RELAXED = "relaxed"
    ACQUIRE = "acquire"
    RELEASE = "release"
    ACQ_REL = "acq_rel"
    SEQ_CST = "seq_cst"


LOAD_ORDERS = {Order.RELAXED, Order.ACQUIRE, Order.SEQ_CST}
STORE_ORDERS = {Order.RELAXED, Order.RELEASE, Order.SEQ_CST}
ACQUIRE = {Order.ACQUIRE, Order.ACQ_REL, Order.SEQ_CST}
RELEASE = {Order.RELEASE, Order.ACQ_REL, Order.SEQ_CST}
FENCE_ORDERS = ACQUIRE | RELEASE


@dataclass(frozen=True)
class Location:
    name: str
    allocation: str
    offset: int
    width: int  # bytes, little-endian bit patterns
    initial: int | None
    atomic: bool = True

    @property
    def end(self) -> int:
        return self.offset + self.width


@dataclass(frozen=True)
class Observed:
    """A value dependency followed by fixed-width addition."""
    read: str
    add: int = 0


@dataclass(frozen=True)
class Load:
    name: str
    location: str
    order: Order | None = None  # None denotes an ordinary access


@dataclass(frozen=True)
class Store:
    name: str
    location: str
    value: int | Observed
    order: Order | None = None


@dataclass(frozen=True)
class FetchAdd:
    name: str
    location: str
    value: int
    order: Order


@dataclass(frozen=True)
class CompareExchange:
    name: str
    location: str
    expected: int
    desired: int | Observed
    success: Order
    failure: Order
    weak: bool = False


@dataclass(frozen=True)
class Fence:
    name: str
    order: Order


@dataclass(frozen=True)
class Boundary:
    """An event for explicitly supplied synchronization edges."""
    name: str


Operation = Load | Store | FetchAdd | CompareExchange | Fence | Boundary


@dataclass(frozen=True)
class Guard:
    """A write in this selected path exists only under this condition."""
    read: str
    write: str
    equals: int


@dataclass(frozen=True)
class Fixture:
    locations: tuple[Location, ...]
    threads: tuple[tuple[Operation, ...], ...]
    guards: tuple[Guard, ...] = ()
    # Read-to-write dependencies from the selected control or address path.
    dependencies: tuple[Edge, ...] = ()
    synchronization: tuple[Edge, ...] = ()


@dataclass(frozen=True)
class Witness:
    mo: tuple[tuple[str, tuple[str, ...]], ...]
    rf: tuple[tuple[str, str], ...]  # (reader, source write)
    sb: frozenset[Edge]
    sw: frozenset[Edge]
    hb: frozenset[Edge]
    sc: tuple[str, ...]
    observations: tuple[tuple[str, int], ...]
    comparisons: tuple[tuple[str, bool], ...]
    races: tuple[Edge, ...]


@dataclass(frozen=True)
class _Event:
    location: Location | None = None
    order: Order | None = None
    reads: bool = False
    value: int | Observed | None = None
    fence: bool = False

    @property
    def writes(self) -> bool:
        return self.value is not None

    @property
    def rmw(self) -> bool:
        return self.reads and self.writes


def _overlap(first: Location, second: Location) -> bool:
    return first.allocation == second.allocation and max(first.offset, second.offset) < min(first.end, second.end)


def _fits(location: Location, value: int) -> bool:
    return type(value) is int and 0 <= value < 1 << (location.width * 8)


def _failure_order(success: Order, failure: Order) -> bool:
    return (failure == Order.RELAXED
            or failure == Order.ACQUIRE and success in ACQUIRE
            or failure == success == Order.SEQ_CST)


def _events(operations, locations, comparisons):
    result = {}
    for op in operations:
        if isinstance(op, Boundary):
            result[op.name] = _Event()
            continue
        if isinstance(op, Fence):
            if not isinstance(op.order, Order) or op.order not in FENCE_ORDERS:
                raise InvalidFixture(f"invalid fence order for {op.name}")
            result[op.name] = _Event(order=op.order, fence=True)
            continue
        loc = locations.get(op.location)
        if loc is None:
            raise InvalidFixture(f"unknown location {op.location} for {op.name}")
        if isinstance(op, CompareExchange):
            if not all(isinstance(order, Order) for order in (op.success, op.failure)) or not _failure_order(op.success, op.failure):
                raise InvalidFixture(f"invalid comparison order pair for {op.name}")
            if not _fits(loc, op.expected) or type(op.weak) is not bool:
                raise InvalidFixture(f"invalid comparison operands for {op.name}")
            if not isinstance(op.desired, Observed) and not _fits(loc, op.desired):
                raise InvalidFixture(f"invalid value for {op.name}")
            success = comparisons[op.name]
            event = _Event(loc, op.success if success else op.failure, True, op.desired if success else None)
        elif isinstance(op, FetchAdd):
            if not _fits(loc, op.value):
                raise InvalidFixture(f"invalid add operand for {op.name}")
            event = _Event(loc, op.order, True, Observed(op.name, op.value))
        elif isinstance(op, Load):
            event = _Event(loc, op.order, True)
        else:
            if not isinstance(op.value, Observed) and not _fits(loc, op.value):
                raise InvalidFixture(f"invalid store operand for {op.name}")
            event = _Event(loc, op.order, False, op.value)
        if (loc.atomic != isinstance(event.order, Order)
                or not loc.atomic and event.order is not None
                or loc.atomic and event.reads and not event.writes and event.order not in LOAD_ORDERS
                or loc.atomic and event.writes and not event.reads and event.order not in STORE_ORDERS):
            raise InvalidFixture(f"invalid access order for {op.name}")
        if isinstance(op, (FetchAdd, CompareExchange)) and not loc.atomic:
            raise InvalidFixture(f"read-modify-write requires an atomic location for {op.name}")
        result[op.name] = event
    return result


def _closure(nodes, edges):
    reach = {node: set() for node in nodes}
    for pred, succ in edges:
        reach[pred].add(succ)
    for middle in nodes:
        for node in nodes:
            if middle in reach[node]:
                reach[node].update(reach[middle])
    return {(node, successor) for node, successors in reach.items() for successor in successors}


def _topological(nodes, edges):
    """One deterministic total extension, or None for a cycle."""
    remaining = set(nodes)
    predecessors = defaultdict(set)
    for pred, succ in edges:
        predecessors[succ].add(pred)
    result = []
    while remaining:
        next_node = min((node for node in remaining if not predecessors[node] & remaining), default=None)
        if next_node is None:
            return None
        result.append(next_node)
        remaining.remove(next_node)
    return tuple(result)


def _write_orders(remaining, predecessors):
    if not remaining:
        yield ()
        return
    pending = set(remaining)
    for index, name in enumerate(remaining):
        if predecessors[name] & pending:
            continue
        for suffix in _write_orders(remaining[:index] + remaining[index + 1:], predecessors):
            yield (name, *suffix)


def _orders(writes, names, predecessors, index=0):
    if index == len(names):
        yield {}
        return
    name = names[index]
    init, *rest = writes[name]
    for suffix in _write_orders(rest, predecessors):
        for later in _orders(writes, names, predecessors, index + 1):
            yield {name: (init, *suffix), **later}


def _synchronization(events, sb, mo, rf, rank, supplied):
    sync = set(supplied)
    release_before = defaultdict(list)
    acquire_after = defaultdict(list)
    for prior, later in sb:
        if events[prior].fence and events[prior].order in RELEASE:
            release_before[later].append(prior)
        if events[later].fence and events[later].order in ACQUIRE:
            acquire_after[prior].append(later)
    for reader, source in rf.items():
        order = mo[events[reader].location.name]
        sinks = list(acquire_after[reader])
        if events[reader].order in ACQUIRE:
            sinks.append(reader)
        index = rank[source]
        while True:
            head = order[index]
            releases = list(release_before[head])
            if events[head].order in RELEASE:
                releases.append(head)
            sync.update(product(releases, sinks))
            if index == 0 or not events[head].rmw:
                break
            index -= 1
    return sync


def _read_sources(reader, event, order, rank, sb):
    if event.rmw:
        return (order[rank[reader] - 1],)
    # Sequenced-before implies happens-before. In modification order, a
    # load's source is at or after every write sequenced before the load,
    # and strictly before every write sequenced after the load.
    lower, upper = 0, len(order)
    for position, writer in enumerate(order):
        if (writer, reader) in sb:
            lower = position
        elif (reader, writer) in sb:
            upper = min(upper, position)
    return order[lower:upper]


def _coherent(events, hb, rank, rf):
    for first, second in hb:
        a, b = events[first], events[second]
        if a.location is None or not a.location.atomic or a.location != b.location:
            continue
        predecessors = ([rank[first]] if a.writes else []) + ([rank[rf[first]]] if a.reads else [])
        if b.writes and any(before >= rank[second] for before in predecessors):
            return False
        if b.reads and any(before > rank[rf[second]] for before in predecessors):
            return False
    return True


def _sequential_order(events, sb, sw, hb, mo, rf, rank):
    sc = {name for name, event in events.items() if event.order == Order.SEQ_CST}
    if not sc:
        return ()
    fences = {name for name in sc if events[name].fence}
    strong = set(sb)
    sc_atomics = sc - fences
    strong.update((a, b) for a, b in sw if a in sc_atomics and b in sc_atomics)
    before = defaultdict(set)
    after = defaultdict(set)
    for a, b in sb:
        before[b].add(a)
        after[a].add(b)
    for a, b in hb:
        strong.update(product(before[a], after[b]))
    constraint = {(a, b) for a, b in _closure(tuple(events), strong) if a in sc and b in sc}

    coherence = {(writer, reader) for reader, writer in rf.items()}
    for order in mo.values():
        coherence.update(combinations(order, 2))
    for reader, source in rf.items():
        order = mo[events[reader].location.name]
        coherence.update((reader, writer) for writer in order[rank[source] + 1:] if writer != reader)
    for a, b in _closure(tuple(events), coherence):
        preceding = {fence for fence in fences if (fence, a) in hb}
        following = {fence for fence in fences if (b, fence) in hb}
        if a in sc:
            preceding.add(a)
        if b in sc:
            following.add(b)
        constraint.update(product(preceding, following))
    return _topological(sc, constraint)


def _atomic_observations(events, rf, dependencies, guards):
    nodes = set()
    edges = set()
    for reader, source in rf.items():
        nodes.update(((reader, "read"), (source, "write")))
        edges.add(((source, "write"), (reader, "read")))
    for name, event in events.items():
        if event.writes and event.location.atomic:
            nodes.add((name, "write"))
            if event.reads:
                # A successful comparison's write depends on its read even
                # with a literal desired value. Failure has no write node.
                edges.add(((name, "read"), (name, "write")))
            if isinstance(event.value, Observed):
                edges.add(((event.value.read, "read"), (name, "write")))
    edges.update(((read, "read"), (writer, "write")) for read, writer in dependencies
                 if events[writer].writes and events[writer].location.atomic)
    edges.update(((guard.read, "read"), (guard.write, "write")) for guard in guards
                 if events[guard.write].writes and events[guard.write].location.atomic)

    evaluation = _topological(nodes, edges)
    if evaluation is None:
        return None
    values = {}
    for name, component in evaluation:
        if component == "read":
            values[name, component] = values[rf[name], "write"]
        else:
            event = events[name]
            value = event.value
            if isinstance(value, Observed):
                value = (values[value.read, "read"] + value.add) % (1 << (event.location.width * 8))
            values[name, component] = value
    observed = {name: values[name, "read"] for name in rf}
    if any(observed[guard.read] != guard.equals for guard in guards):
        return None
    return observed


def _ordinary(events, names, hb, observed, initial_bytes):
    accesses = [(name, events[name]) for name in names if events[name].location]
    overlaps = [(first, a, second, b) for (first, a), (second, b) in combinations(accesses, 2)
                if not (a.location.atomic and b.location.atomic) and _overlap(a.location, b.location)]
    races = tuple((first, second) for first, a, second, b in overlaps
                  if (a.writes or b.writes)
                  and (first, second) not in hb and (second, first) not in hb)
    if races:
        return races, {}
    if any(a.location.atomic or b.location.atomic for _, a, _, b in overlaps):
        raise UnsupportedFixture("exclusive transitions between atomic and ordinary views are outside this model")
    plain = {}
    ordinary = [(name, op) for name, op in accesses if not op.location.atomic]
    for reader, read in ordinary:
        if not read.reads:
            continue
        result = 0
        for position in range(read.location.offset, read.location.end):
            address = read.location.allocation, position
            visible = [(name, event) for name, event in ordinary
                       if event.writes and (name, reader) in hb
                       and event.location.allocation == address[0]
                       and event.location.offset <= position < event.location.end]
            latest = next(((name, event) for name, event in visible
                           if all((name, after) not in hb for after, _ in visible)), None)
            if latest is None:
                if address not in initial_bytes:
                    raise UnsupportedFixture("ordinary load has an uninitialized byte")
                byte = initial_bytes[address]
            else:
                _, event = latest
                value = event.value
                if isinstance(value, Observed):
                    value = observed[value.read] + value.add
                byte = (value >> (8 * (position - event.location.offset))) & 255
            result |= byte << (8 * (position - read.location.offset))
        plain[reader] = result
    return (), plain


def _validate(fixture):
    operations = tuple(op for thread in fixture.threads for op in thread)
    if len(operations) > MAX_EVENTS or len(fixture.locations) > MAX_LOCATIONS:
        raise UnsupportedFixture("execution fixture exceeds the event or location bound")
    if any(not isinstance(op, Operation) for op in operations):
        raise InvalidFixture("expected typed operations")
    if any(not isinstance(loc, Location) for loc in fixture.locations):
        raise InvalidFixture("expected typed locations")
    names = tuple(op.name for op in operations)
    if (len(set(names)) != len(names)
            or any(not isinstance(name, str) or not name or name.startswith("init:") for name in names)):
        raise InvalidFixture("event names must be distinct and cannot use the init: prefix")
    locations = {loc.name: loc for loc in fixture.locations}
    if len(locations) != len(fixture.locations):
        raise InvalidFixture("location names must be distinct")
    initial_bytes = {}
    for loc in fixture.locations:
        if (not isinstance(loc.name, str) or not loc.name
                or not isinstance(loc.allocation, str) or not loc.allocation or type(loc.atomic) is not bool
                or type(loc.offset) is not int or loc.offset < 0
                or type(loc.width) is not int or loc.width not in (1, 2, 4, 8)
                or loc.atomic and (loc.offset % loc.width or loc.initial is None)
                or loc.initial is not None and not _fits(loc, loc.initial)):
            raise InvalidFixture(f"invalid location {loc.name}")
        if loc.initial is not None:
            for index in range(loc.width):
                key = loc.allocation, loc.offset + index
                byte = (loc.initial >> (index * 8)) & 255
                if initial_bytes.setdefault(key, byte) != byte:
                    raise InvalidFixture("initial views disagree on a byte")
    for first, second in combinations(fixture.locations, 2):
        if not _overlap(first, second):
            continue
        if first.atomic and second.atomic:
            raise InvalidFixture("overlapping atomic objects or widths")
    sb = {(first.name, second.name) for thread in fixture.threads for first, second in combinations(thread, 2)}
    actual = {op.name: op for op in operations}
    compare = {op.name: True for op in operations if isinstance(op, CompareExchange)}
    events = _events(operations, locations, compare)
    for name, event in events.items():
        if isinstance(event.value, Observed) and not isinstance(actual[name], FetchAdd):
            if type(event.value.add) is not int or (event.value.read, name) not in sb:
                raise InvalidFixture("a value dependency must read an earlier operation in the same execution")
            read = events[event.value.read]
            if not (read.reads and read.location.atomic):
                raise UnsupportedFixture("computed stores require an atomic read")
    for a, b in fixture.synchronization:
        if not isinstance(actual.get(a), Boundary) or not isinstance(actual.get(b), Boundary):
            raise InvalidFixture("explicit synchronization must connect boundary events")
    for read, write in (*fixture.dependencies, *((guard.read, guard.write) for guard in fixture.guards)):
        if (read, write) not in sb or not events[read].reads or not events[write].writes:
            raise InvalidFixture("semantic dependencies must link a sequenced read and write")
        if not events[read].location.atomic or not events[write].location.atomic:
            raise UnsupportedFixture("explicit semantic dependencies require atomic events")
    for guard in fixture.guards:
        if not _fits(events[guard.read].location, guard.equals):
            raise InvalidFixture("guard value does not fit its read width")
    return operations, names, locations, initial_bytes, frozenset(sb), compare


def explore(fixture: Fixture) -> tuple[Witness, ...]:
    """Return all bounded rf/mo witnesses and one SC order for each witness."""
    operations, names, locations, initial_bytes, sb, comparisons = _validate(fixture)
    atomics = sorted(name for name, loc in locations.items() if loc.atomic)
    init = {f"init:{name}": _Event(locations[name], value=locations[name].initial) for name in atomics}
    initialization = set(product(init, names))
    # Sequenced writes to the same object already constrain modification
    # order. Avoid spending the candidate bound on impossible permutations.
    predecessors = defaultdict(set)
    for before, after in sb:
        predecessors[after].add(before)
    witnesses = []
    candidates = 0
    for outcomes in product((False, True), repeat=len(comparisons)):
        compare = dict(zip(comparisons, outcomes, strict=True))
        events = {**init, **_events(operations, locations, compare)}
        writes = {name: [f"init:{name}"] for name in atomics}
        reads = []
        for name in names:
            event = events[name]
            if event.location and event.location.atomic:
                if event.writes:
                    writes[event.location.name].append(name)
                if event.reads:
                    reads.append(name)
        for mo in _orders(writes, atomics, predecessors):
            rank = {name: index for order in mo.values() for index, name in enumerate(order)}
            choices = []
            for name in reads:
                event = events[name]
                order = mo[event.location.name]
                choices.append(_read_sources(name, event, order, rank, sb))
            for sources in product(*choices):
                candidates += 1
                if candidates > MAX_CANDIDATES:
                    raise UnsupportedFixture("execution fixture exceeds the candidate bound")
                rf = dict(zip(reads, sources, strict=True))
                sw = _synchronization(events, sb, mo, rf, rank, fixture.synchronization)
                hb = _closure(tuple(events), sb | sw | initialization)
                if any(a == b for a, b in hb) or not _coherent(events, hb, rank, rf):
                    continue
                sc = _sequential_order(events, sb, sw, hb, mo, rf, rank)
                if sc is None:
                    continue
                observed = _atomic_observations(events, rf, fixture.dependencies, fixture.guards)
                if observed is None or any(
                    compare[op.name] and observed[op.name] != op.expected
                    or not compare[op.name] and not op.weak and observed[op.name] == op.expected
                    for op in operations if isinstance(op, CompareExchange)
                ):
                    continue
                races, plain = _ordinary(events, names, hb, observed, initial_bytes)
                values = observed | plain
                witnesses.append(Witness(
                    tuple(mo.items()), tuple(rf.items()), sb, frozenset(sw), frozenset(hb), sc,
                    () if races else tuple((name, values[name]) for name in names if name in values),
                    tuple(compare.items()), races,
                ))
    return tuple(witnesses)
