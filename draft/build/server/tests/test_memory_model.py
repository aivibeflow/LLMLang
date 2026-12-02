"""Compare the bounded ADR-052 model with independent execution evidence."""

import argparse
from dataclasses import asdict, replace
import importlib.util
from io import StringIO
from itertools import product
import json
from pathlib import Path
import sys
import unittest

from draft.build.server.memory_model import (
    Boundary,
    CompareExchange,
    Fence,
    FetchAdd,
    Fixture,
    Guard,
    InvalidFixture,
    Load,
    Location,
    MODEL_PROFILE,
    Observed,
    Order,
    Store,
    UnsupportedFixture,
    explore,
)


ROOT = Path(__file__).resolve().parents[4]
REFERENCE = ROOT / "research/language-design/RT-04/atomic-rmw-fences"
LEDGER = Path(__file__).with_name("fixtures") / "adr_052_witnesses.jsonl"
R = Order.RELAXED
SC = Order.SEQ_CST


def atomic(name, value=0, width=1):
    return Location(name, name, 0, width, value)


def values(witnesses, readers):
    return {tuple(dict(w.observations)[name] for name in readers)
            for w in witnesses if not w.races}


def reference_fixtures():
    spec = importlib.util.spec_from_file_location("rt04_atomic_rmw_cases", REFERENCE / "cases.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    evidence = json.loads((REFERENCE / "results.json").read_text())
    for case in module.cases():
        if not case.adjacent_rmw:
            continue  # The intentionally broken predecessor control is not an allowed profile.
        locations = tuple(atomic(loc) for loc in sorted({
            event.location for thread in case.threads for event in thread if event.location
        }))

        def operation(event):
            order = Order(event.order)
            if event.kind == "load":
                return Load(event.name, event.location, order)
            if event.kind == "store":
                return Store(event.name, event.location, event.value, order)
            if event.kind == "add":
                return FetchAdd(event.name, event.location, event.value, order)
            return Fence(event.name, order)

        threads = tuple(tuple(map(operation, thread)) for thread in case.threads)
        record = next(entry for entry in evidence["tested"] if entry["name"] == case.name)
        graph = evidence["graphs"][record["graph"]]
        yield case.name, Fixture(locations, threads), graph, record


def sc_interleavings(fixture):
    """Execute all interleavings directly using the most recent write per location."""
    memory = {loc.name: (f"init:{loc.name}", loc.initial) for loc in fixture.locations}
    orders = {name: (origin,) for name, (origin, _) in memory.items()}
    modulus = {loc.name: 1 << (8 * loc.width) for loc in fixture.locations}
    readers = [op.name for thread in fixture.threads for op in thread
               if isinstance(op, (Load, FetchAdd))]

    def execute(positions, memory, mo, rf, observed):
        finished = True
        for thread_id, thread in enumerate(fixture.threads):
            index = positions[thread_id]
            if index == len(thread):
                continue
            finished = False
            event = thread[index]
            next_positions = positions.copy()
            next_positions[thread_id] += 1
            next_memory, next_mo, next_rf, next_observed = memory, mo, rf, observed
            location = event.location
            origin, old = memory[location]
            if isinstance(event, (Load, FetchAdd)):
                next_rf = {**rf, event.name: origin}
                next_observed = {**observed, event.name: old}
            if isinstance(event, (Store, FetchAdd)):
                written = (old + event.value) % modulus[location] if isinstance(event, FetchAdd) else event.value
                next_memory = {**memory, location: (event.name, written)}
                next_mo = {**mo, location: (*mo[location], event.name)}
            yield from execute(next_positions, next_memory, next_mo, next_rf, next_observed)
        if finished:
            yield (tuple(sorted(mo.items())), tuple((name, rf[name]) for name in readers),
                   tuple((name, observed[name]) for name in readers))

    return set(execute([0] * len(fixture.threads), memory, orders, {}, {}))


def store_buffering(first, second, fences=False):
    a = (Fence("fa", SC),) if fences else ()
    b = (Fence("fb", SC),) if fences else ()
    return Fixture((atomic("x"), atomic("y")), (
        (Store("wx", "x", 1, first), *a, Load("ry", "y", first)),
        (Store("wy", "y", 1, second), *b, Load("rx", "x", second)),
    ))


def dependency_control():
    return Fixture((atomic("x"), atomic("y")), (
        (Load("ry", "y", R), Store("wx", "x", 1, R)),
        (Load("rx", "x", R), Store("wy", "y", 1, R)),
    ))


def publication(order, atomic_data=False):
    return Fixture((atomic("flag"), replace(atomic("data"), atomic=atomic_data)), (
        (Store("data_write", "data", 42, R if atomic_data else None), Store("publish", "flag", 1, order)),
        (Load("flag_read", "flag", Order.ACQUIRE), Load("read", "data", R if atomic_data else None)),
    ))


def weak_comparison():
    return Fixture((atomic("flag", 9),), ((
        CompareExchange("cas", "flag", 9, 10, Order.ACQ_REL, Order.ACQUIRE, weak=True),
        Load("after", "flag", R),
    ),))


def compare_publication(order):
    source = publication(Order.RELEASE)
    return replace(source, threads=(source.threads[0], (
        CompareExchange("cas", "flag", 2, 3, Order.ACQ_REL, order),
        source.threads[1][1],
    )))


def interrupted_relay():
    fixture = publication(Order.RELEASE, atomic_data=True)
    return replace(fixture, threads=(
        *fixture.threads, (Store("break", "flag", 1, R),), (FetchAdd("relay", "flag", 1, R),),
    ))


class MemoryModelTest(unittest.TestCase):
    def test_published_witnesses_match_model(self):
        output = StringIO()
        write_evidence(output)
        self.assertEqual(output.getvalue(), LEDGER.read_text())

    def test_reference_outcome_sets_and_exact_sources(self):
        for name, fixture, graph, record in reference_fixtures():
            with self.subTest(case=name):
                witnesses = explore(fixture)
                readers = tuple(graph["domains"])
                self.assertEqual(values(witnesses, readers), {tuple(row) for row in graph["accepted_outcomes"]})
                selected = [w for w in witnesses if dict(w.observations) == record["outcome"]]

                def initial(name):
                    return "init:" + name.removeprefix("initial_") if name.startswith("initial_") else name

                expected = {
                    (frozenset(tuple(map(initial, order)) for order in item["mo"]),
                     frozenset((read, initial(source)) for read, source in item["rf"].items()),
                     frozenset(tuple(edge) for edge in item["sw"]))
                    for item in record["witnesses"]
                }
                actual = {(frozenset(order for _, order in w.mo), frozenset(w.rf), w.sw)
                          for w in selected}
                self.assertEqual(actual, expected)

    def test_store_buffering_and_mixed_sc_fences(self):
        def outcomes(fixture):
            return values(explore(fixture), ("ry", "rx"))

        both = {(0, 0), (0, 1), (1, 0), (1, 1)}
        self.assertEqual(outcomes(store_buffering(R, R)), both)
        self.assertEqual(outcomes(store_buffering(SC, SC)), both - {(0, 0)})
        self.assertEqual(outcomes(store_buffering(SC, R)), both)
        mixed = store_buffering(R, R, fences=True)
        self.assertEqual(outcomes(mixed), both - {(0, 0)})
        one_fence = replace(mixed, threads=(mixed.threads[0], (mixed.threads[1][0], mixed.threads[1][2])))
        self.assertEqual(outcomes(one_fence), both)
        self.assertTrue(all(set(w.sc) == {"fa", "fb"} for w in explore(mixed)))

    def test_sc_witnesses_match_exhaustive_interleavings(self):
        locations = (atomic("x"), atomic("y"))
        instructions = tuple(product((Load, Store, FetchAdd), ("x", "y")))
        for layout in product(instructions, repeat=4):
            ops = tuple(kind(f"e{index}", loc, SC)
                        if kind is Load else kind(f"e{index}", loc, index + 1, SC)
                        for index, (kind, loc) in enumerate(layout))
            fixture = Fixture(locations, (ops[:2], ops[2:]))
            actual = {(w.mo, w.rf, w.observations) for w in explore(fixture)}
            self.assertEqual(actual, sc_interleavings(fixture), fixture)

    def test_read_source_search_respects_thread_order_before_the_candidate_bound(self):
        x = (atomic("x"),)
        writes = tuple(Store(f"write{index}", "x", 1, R) for index in range(3))
        groups = [tuple(Load(f"read{group}_{index}", "x", R) for index in range(2))
                  for group in range(4)]
        thread = (*groups[0], writes[0], *groups[1], writes[1], *groups[2], writes[2], *groups[3])
        fixture = Fixture(x, (thread,))
        witness, = explore(fixture)
        expected = tuple((read.name, source) for readers, source in
                         zip(groups, ("init:x", *(write.name for write in writes)), strict=True)
                         for read in readers)
        self.assertEqual(witness.rf, expected)

    def test_four_coherence_constraints_and_equal_values(self):
        x = (atomic("x"),)
        first = Store("first", "x", 1, R)
        second = Store("second", "x", 2, R)
        read = Load("read", "x", R)
        other = Load("other", "x", R)
        ww = explore(Fixture(x, ((first, second),)))
        self.assertEqual({dict(w.mo)["x"] for w in ww}, {("init:x", "first", "second")})
        self.assertEqual(values(explore(Fixture(x, ((first, read),))), ("read",)), {(1,)})
        self.assertEqual(values(explore(Fixture(x, ((read, first),))), ("read",)), {(0,)})
        self.assertEqual(values(explore(Fixture(x, ((first, second), (read, other)))), ("read", "other")),
                         {(a, b) for a in range(3) for b in range(a, 3)})
        equal = explore(Fixture(x, ((first, replace(second, value=1)), (read,))))
        self.assertEqual({dict(w.rf)["read"] for w in equal if dict(w.observations)["read"] == 1},
                         {"first", "second"})

    def test_write_order_search_respects_thread_order_before_the_candidate_bound(self):
        location = (atomic("x"),)
        writes = tuple(Store(f"write{index}", "x", 1, R) for index in range(10))
        sequential = explore(Fixture(location, (writes,)))
        self.assertEqual([dict(witness.mo)["x"] for witness in sequential],
                         [("init:x", *(write.name for write in writes))])

        # With writes only to one object, every thread-respecting
        # interleaving supplies a modification order, even for equal values.
        concurrent_fixture = Fixture(location, (writes[:5], writes[5:]))
        concurrent = explore(concurrent_fixture)
        self.assertEqual({(w.mo, w.rf, w.observations) for w in concurrent},
                         sc_interleavings(concurrent_fixture))
        self.assertEqual(len(concurrent), 252)

    def test_same_value_plain_store_breaks_release_sequence(self):
        witnesses = explore(interrupted_relay())
        clean, broken = set(), set()
        for w in witnesses:
            sources = dict(w.rf)
            if sources["flag_read"] == "relay" and sources["relay"] in ("publish", "break"):
                if sources["relay"] == "publish":
                    clean.add(dict(w.observations)["read"])
                else:
                    broken.add(dict(w.observations)["read"])
        self.assertEqual(clean, {42})
        self.assertEqual(broken, {0, 42})

    def test_ordinary_races_and_partial_byte_projection(self):
        relaxed = explore(publication(R))
        self.assertTrue(any(("data_write", "read") in w.races
                            and dict(w.rf)["flag_read"] == "publish" and not w.observations for w in relaxed))
        release = explore(publication(Order.RELEASE))
        self.assertEqual(values(release, ("flag_read", "read")), {(1, 42)})
        overlap = Fixture((
            Location("word", "a", 0, 2, 0x1234, False),
            Location("high", "a", 1, 1, None, False),
        ), (
            (Store("write", "high", 0xAB), Boundary("send")),
            (Boundary("receive"), Load("read", "word")),
        ), synchronization=(("send", "receive"),))
        self.assertEqual(values(explore(overlap), ("read",)), {(0xAB34,)})
        self.assertEqual(explore(replace(overlap, synchronization=()))[0].races, (("write", "read"),))

    def test_overlap_alignment_and_operation_orders(self):
        wide = Location("wide", "buffer", 0, 4, 0)
        overlap = Location("small", "buffer", 0, 2, 0)
        with self.assertRaisesRegex(InvalidFixture, "overlapping atomic"):
            explore(Fixture((wide, overlap), ()))
        ordinary = replace(overlap, atomic=False)
        mixed = Fixture((wide, ordinary), ((Store("write", "wide", 1, R),), (Load("read", "small"),)))
        self.assertEqual(explore(mixed)[0].races, (("write", "read"),))
        with self.assertRaisesRegex(UnsupportedFixture, "exclusive transitions"):
            explore(replace(mixed, threads=(mixed.threads[0] + mixed.threads[1],)))
        with self.assertRaisesRegex(InvalidFixture, "invalid location"):
            explore(Fixture((replace(wide, offset=2),), ()))
        for operation in (Store("write", "wide", 1, Order.ACQUIRE), Load("read", "wide", Order.RELEASE),
                          Fence("f", R), CompareExchange("cas", "wide", 0, 1, Order.RELEASE, Order.ACQUIRE)):
            with self.subTest(operation=operation), self.assertRaisesRegex(InvalidFixture, "order"):
                explore(Fixture((wide,), ((operation,),)))

    def test_weak_failure_reads_without_modifying(self):
        fixture = weak_comparison()
        witnesses = explore(fixture)
        self.assertEqual(values(witnesses, ("cas", "after")), {(9, 9), (9, 10)})
        for witness in witnesses:
            succeeded = dict(witness.comparisons)["cas"]
            self.assertEqual("cas" in dict(witness.mo)["flag"], succeeded)
            self.assertEqual(dict(witness.rf)["after"], "cas" if succeeded else "init:flag")
        cas, load = fixture.threads[0]
        self.assertEqual(values(explore(replace(fixture, threads=((replace(cas, weak=False), load),))),
                                ("cas", "after")), {(9, 10)})
        self.assertEqual(values(explore(replace(fixture, threads=((replace(cas, expected=8), load),))),
                                ("cas", "after")), {(9, 9)})

    def test_comparison_failure_order_is_used_for_publication(self):
        strong = explore(compare_publication(Order.ACQUIRE))
        released = next(w for w in strong if dict(w.rf)["cas"] == "publish")
        self.assertEqual(dict(released.comparisons), {"cas": False})
        self.assertIn(("publish", "cas"), released.sw)
        self.assertEqual(dict(released.observations)["read"], 42)
        relaxed = explore(compare_publication(Order.RELAXED))
        race = next(w for w in relaxed if dict(w.rf)["cas"] == "publish")
        self.assertEqual(race.races, (("data_write", "read"),))

    def test_successful_comparison_requires_an_independent_expected_value(self):
        for offset, weak in product((0, 1), (False, True)):
            with self.subTest(offset=offset, weak=weak):
                fixture = Fixture((atomic("x"), atomic("y")), (
                    (Load("r", "y", R), Store("wx", "x", Observed("r", offset), R)),
                    (CompareExchange("cas", "x", 1 + offset, 1, R, R, weak=weak),
                     Load("s", "x", R), Store("wy", "y", Observed("s"), R)),
                ))
                cyclic = explore(fixture)
                self.assertEqual(values(cyclic, ("r",)), {(0,)})
                self.assertTrue(all(not dict(w.comparisons)["cas"] for w in cyclic))
                seeded = explore(replace(fixture, locations=(atomic("x", 1 + offset), atomic("y"))))
                self.assertTrue(any(dict(w.comparisons)["cas"]
                                    and dict(w.observations)["r"] == 1
                                    and dict(w.rf)["cas"] == "init:x" for w in seeded))

    def test_conservative_data_and_control_dependency_cycles(self):
        constant = dependency_control()
        self.assertIn((1, 1), values(explore(constant), ("ry", "rx")))
        guarded = replace(constant, guards=(Guard("ry", "wx", 1), Guard("rx", "wy", 1)))
        self.assertEqual(explore(guarded), ())
        address_dependent = replace(constant, dependencies=(("ry", "wx"), ("rx", "wy")))
        self.assertNotIn((1, 1), values(explore(address_dependent), ("ry", "rx")))
        computed = replace(constant, threads=tuple(
            (read, replace(write, value=Observed(read.name))) for read, write in constant.threads
        ))
        self.assertEqual(values(explore(computed), ("ry", "rx")), {(0, 0)})
        self.assertNotIn((("ry", "wy"), ("rx", "wx")), {w.rf for w in explore(computed)})


def write_evidence(output):
    """Write all witnesses for the named reference and ADR-specific fixtures."""
    corpus = {name: fixture for name, fixture, _, _ in reference_fixtures()}
    constant = dependency_control()
    corpus.update({
        "store_buffering_relaxed": store_buffering(R, R),
        "store_buffering_sc": store_buffering(SC, SC),
        "store_buffering_sc_fences": store_buffering(R, R, fences=True),
        "same_value_plain_store": interrupted_relay(),
        "plain_race": publication(R),
        "plain_release_acquire": publication(Order.RELEASE),
        "weak_compare_exchange": weak_comparison(),
        "comparison_failure_acquire": compare_publication(Order.ACQUIRE),
        "comparison_failure_relaxed": compare_publication(Order.RELAXED),
        "independent_load_buffering": constant,
        "guarded_load_buffering": replace(constant, guards=(Guard("ry", "wx", 1), Guard("rx", "wy", 1))),
    })
    for name in sorted(corpus):
        fixture = corpus[name]
        witnesses = explore(fixture)
        record = {
            "profile": MODEL_PROFILE,
            "name": name,
            "fixture": {**asdict(fixture), "threads": [
                [{"operation": type(op).__name__, **asdict(op)} for op in thread]
                for thread in fixture.threads
            ]},
            "outcomes": [
                {"reads": reads, "comparisons": comparisons}
                for reads, comparisons in sorted({(w.observations, w.comparisons) for w in witnesses if not w.races})
            ],
            "witnesses": [{**asdict(w), "sb": sorted(w.sb), "sw": sorted(w.sw), "hb": sorted(w.hb)}
                          for w in witnesses],
        }
        output.write(json.dumps(record, sort_keys=True, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--witnesses", action="store_true")
    args = parser.parse_args()
    if args.witnesses:
        write_evidence(sys.stdout)
    else:
        unittest.main(argv=[sys.argv[0]])
