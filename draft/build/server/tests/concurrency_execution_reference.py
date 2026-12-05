"""Produce full reference result and witness rows for the Rust evaluator test."""

from dataclasses import asdict
from itertools import product
import json

from draft.build.server import memory_model as model
from draft.build.server.concurrency_verification import outcomes


def result_expression(reads):
    result = {"constant": 0}
    for read in reads:
        result = {
            "op": "add",
            "left": {"op": "multiply", "left": result, "right": {"constant": 7}},
            "right": {"read": read},
        }
    return result


def fixture(operations):
    return {
        "locations": {"x": -2, "y": -3},
        "threads": [operations[:2], operations[2:]],
        "result": result_expression([op["name"] for op in operations if op["kind"] != "store"]),
        "start_failure_result": -1,
    }


def fence_publication_fixtures():
    ready = {"kind": "load", "name": "ready", "location": "x", "order": "acquire"}
    payload = {"kind": "load", "name": "payload", "location": "y", "order": "relaxed"}
    write = {"kind": "store", "name": "write", "location": "y", "order": "relaxed", "value": 1}
    publish = {**write, "name": "publish", "location": "x", "order": "release"}
    release_fence = {"kind": "fence", "name": "release-fence", "order": "release"}
    acquire_fence = {"kind": "fence", "name": "acquire-fence", "order": "acquire"}
    relaxed_store = {**publish, "order": "relaxed"}
    relaxed_load = {**ready, "order": "relaxed"}
    writer_threads = [
        [write, publish],
        [write, release_fence, relaxed_store],
        [write, relaxed_store, release_fence],
    ]
    reader_threads = [
        [ready, payload],
        [relaxed_load, acquire_fence, payload],
        [acquire_fence, relaxed_load, payload],
    ]
    for pair in product(reader_threads, writer_threads):
        if pair == (reader_threads[0], writer_threads[0]):
            continue
        yield {
            "locations": {"x": 0, "y": 0},
            "threads": list(pair),
            "result": result_expression(["ready", "payload"]),
            "start_failure_result": -1,
        }


def compare_exchange_fixtures():
    comparison = {
        "kind": "compare_exchange", "name": "compare", "location": "x",
        "expected": -2, "desired": -3, "success": "acq_rel", "failure": "acquire", "weak": True,
    }
    observe = {"kind": "load", "name": "observe", "location": "x", "order": "seq_cst"}
    passenger = {**observe, "name": "unused", "location": "y", "order": "relaxed"}
    acquire = ("acquire", "acq_rel", "seq_cst")
    order_pairs = [(success, "relaxed") for success in ("relaxed", "release", *acquire)]
    order_pairs.extend((success, "acquire") for success in acquire)
    order_pairs.append(("seq_cst", "seq_cst"))
    for (success, failure), weak, expected in product(order_pairs, (False, True), (-2, 7)):
        compare = {**comparison, "success": success, "failure": failure, "weak": weak, "expected": expected}
        own = {**fixture([compare, observe, passenger]), "result": {"read": "observe"}}
        yield own
        rival = {**comparison, "name": "rival", "expected": -3, "desired": -4}
        yield {**own, "threads": [own["threads"][0], [rival, passenger]]}

    ready = {**observe, "name": "ready", "order": "relaxed"}
    payload = {**ready, "name": "payload", "location": "y"}
    write = {**payload, "kind": "store", "name": "write", "value": 1}
    publish = {**write, "name": "publish", "location": "x", "order": "release"}
    publication = {
        "locations": {"x": 0, "y": 0},
        "start_failure_result": -1,
        "result": result_expression(["ready", "payload"]),
    }
    for failure in ("acquire", "relaxed"):
        compare = {**comparison, "expected": 2, "desired": 3, "failure": failure, "weak": False}
        yield {**publication, "threads": [[ready, compare, payload], [write, publish]]}
    for success in ("acq_rel", "relaxed"):
        compare = {**comparison, "expected": 1, "desired": 2, "success": success, "failure": "relaxed"}
        yield {**publication, "threads": [[compare, ready, payload], [write, publish]]}

    refused = {**comparison, "success": "release", "failure": "acquire"}
    yield {**fixture([refused, observe, passenger]), "result": {"read": "observe"}}
    repeated = {**comparison, "desired": comparison["expected"]}
    yield {**fixture([repeated, observe, passenger]), "result": {"read": "observe"}}


def compare_sc_failure_fixtures():
    store = {"kind": "store", "name": "worker:0", "location": "x", "order": "seq_cst", "value": 1}
    for expected, weak, failure, success in (
        (7, False, "seq_cst", "seq_cst"),
        (7, False, "acquire", "seq_cst"),
        (0, False, "seq_cst", "seq_cst"),
        (0, True, "seq_cst", "seq_cst"),
        (7, False, "seq_cst", "acq_rel"),
        (7, True, "seq_cst", "acq_rel"),
    ):
        compare = {"kind": "compare_exchange", "name": "worker:attempt", "location": "y",
                   "expected": expected, "desired": 2, "success": success, "failure": failure, "weak": weak}
        yield {
            "locations": {"x": 0, "y": 0}, "start_failure_result": -1,
            "threads": [[store, compare], [
                {**store, "name": "parent:0", "location": "y"},
                {**compare, "name": "parent:1", "location": "x", "expected": 7,
                 "success": "seq_cst", "weak": False},
            ]],
            "result": {"condition": {"comparison": "worker:attempt"}, "then": {"constant": 2},
                       "else": {"read": "worker:attempt"}},
        }


def compare_projection_fixtures():
    comparison = {
        "kind": "compare_exchange", "name": "attempt", "location": "x",
        "expected": -7, "desired": 11, "success": "acq_rel", "failure": "acquire", "weak": False,
    }
    release = {"kind": "store", "name": "publish", "location": "x", "order": "release", "value": -2}
    old = {"read": "attempt"}
    success = {"comparison": "attempt"}
    failure_value = {"op": "add", "left": {"constant": 100}, "right": old}
    base = {"locations": {"x": -7, "y": -9}, "start_failure_result": -1}
    for weak, negated in product((False, True), repeat=2):
        then, otherwise = (failure_value, old) if negated else (old, failure_value)
        yield {
            **base, "threads": [[{**comparison, "weak": weak}], [release]],
            "result": {"condition": {"not": success} if negated else success, "then": then, "else": otherwise},
        }

    unrelated = {**release, "location": "y"}
    other = {**comparison, "name": "second", "expected": 11, "desired": 17, "weak": True}
    for name in ("attempt", "second"):
        yield {
            **base, "threads": [[comparison, other], [unrelated]],
            "result": {"condition": {"comparison": name}, "then": {"read": name}, "else": {"constant": 50}},
        }

    overflow = {"op": "add", "left": {"constant": (1 << 63) - 1}, "right": {"constant": 1}}
    for weak in (False, True):
        yield {
            **base, "threads": [[{**comparison, "weak": weak}], [unrelated]],
            "result": {"condition": success, "then": old, "else": overflow},
        }


def copy_store_fixtures():
    read_x = {"kind": "load", "name": "read-x", "location": "x", "order": "relaxed"}
    read_y = {**read_x, "name": "read-y", "location": "y"}
    observe = {**read_y, "name": "observe"}
    write_y = {
        "kind": "store", "name": "write-y", "location": "y", "order": "relaxed",
        "value": {"read": "read-x", "add": 0},
    }
    write_x = {**write_y, "name": "write-x", "location": "x", "value": {"read": "read-y", "add": 0}}
    base = {"locations": {"x": 7, "y": -4}, "result": {"read": "observe"}, "start_failure_result": -1}
    loads = ("relaxed", "acquire", "seq_cst")
    stores = ("relaxed", "release", "seq_cst")
    for rx, ry, wx, wy in product(loads, loads, stores, stores):
        worker = [{**read_x, "order": rx}, {**write_y, "order": wy}, observe]
        parent = [{**read_y, "order": ry}, {**write_x, "order": wx}]
        yield {**base, "threads": [worker, parent]}
        yield {**base, "threads": [worker, [parent[0], {**parent[1], "value": 9}]]}

    add = {**write_x, "kind": "fetch_add", "value": 1}
    yield {**base, "threads": [[read_x, write_y, observe], [add]]}
    offset = {**write_y, "value": {"read": "read-x", "add": 1}}
    yield {**base, "threads": [[read_x, offset, observe], [{**write_x, "value": 9}]]}
    yield {**base, "threads": [[read_x, offset, observe], [read_y, write_x]]}
    negative = {**offset, "value": {"read": "read-x", "add": -9}}
    yield {**base, "threads": [[read_x, negative, observe], [{**write_x, "value": 9}]]}

    maximum = (1 << 63) - 1
    minimum = -(1 << 63)
    yield {**base, "threads": [[read_x, offset, observe], [{**write_x, "value": maximum}]]}
    yield {**base, "locations": {"x": minimum, "y": -4},
           "threads": [[read_x, negative, observe], []]}
    yield {**base, "locations": {"x": maximum, "y": -4},
           "threads": [[{**write_x, "value": 7}, read_x, offset, observe], []]}

    subtract = {**write_y, "value": {"read": "read-x", "subtract": 1}}
    yield {**base, "threads": [[read_x, subtract, observe], [{**write_x, "value": 9}]]}
    yield {**base, "threads": [[read_x, subtract, observe], [read_y, write_x]]}
    for initial, literal in ((minimum, minimum), (0, minimum), (-maximum, 1), (minimum, 1), (maximum, -1)):
        store = {**write_y, "value": {"read": "read-x", "subtract": literal}}
        yield {**base, "locations": {"x": initial, "y": -4}, "threads": [[read_x, store, observe], []]}
    yield {**base, "locations": {"x": minimum, "y": -4},
           "threads": [[{**write_x, "value": 7}, read_x, subtract, observe], []]}


def compare_dependency_fixtures():
    read_y = {"kind": "load", "name": "r", "location": "y", "order": "relaxed"}
    write_x = {
        "kind": "store", "name": "wx", "location": "x", "order": "relaxed",
        "value": {"read": "r", "add": 0},
    }
    read_x = {**read_y, "name": "s", "location": "x"}
    write_y = {**write_x, "name": "wy", "location": "y", "value": {"read": "s", "add": 0}}
    for offset, weak, independent in product((0, 1), (False, True), (False, True)):
        expected = 1 + offset
        seeded = expected if independent else 0
        worker_store = {**write_x, "value": {"read": "r", "add": offset}}
        compare = {"kind": "compare_exchange", "name": "cas", "location": "x",
                   "success": "relaxed", "failure": "relaxed", "weak": weak,
                   "expected": expected, "desired": 1}
        yield {
            "locations": {"x": seeded, "y": 0},
            "threads": [[read_y, worker_store], [compare, read_x, write_y]],
            "result": {"read": "r"}, "start_failure_result": -1,
        }


def ordered_fetch_add_fixtures():
    ready = {"kind": "load", "name": "ready", "location": "flag"}
    data = {"kind": "load", "name": "data", "location": "payload", "order": "relaxed"}
    write = {"kind": "store", "name": "write", "location": "payload", "order": "relaxed", "value": 1}
    publish = {**write, "name": "publish", "location": "flag"}
    result = {"locations": {"flag": 0, "payload": 0}, "start_failure_result": -1,
              "result": result_expression(["ready", "data"])}
    orders = ("relaxed", "acquire", "release", "acq_rel", "seq_cst")
    for fetch in orders:
        for store in ("relaxed", "release", "seq_cst"):
            yield {**result, "threads": [
                [{**ready, "kind": "fetch_add", "order": fetch, "value": 1}, data],
                [write, {**publish, "order": store}],
            ]}
        for load in ("relaxed", "acquire", "seq_cst"):
            yield {**result, "threads": [
                [{**ready, "order": load}, data],
                [write, {**publish, "kind": "fetch_add", "order": fetch}],
            ]}
    for first, second in product(orders, repeat=2):
        yield {
            "locations": {"flag": 0},
            "threads": [[{**ready, "kind": "fetch_add", "order": first, "value": 1},
                         {**ready, "name": "after", "order": "acquire"}],
                        [{**publish, "kind": "fetch_add", "order": second}]],
            "result": result_expression(["ready", "after", "publish"]), "start_failure_result": -1,
        }
    for fetch in ("acquire", "release", "acq_rel", "seq_cst"):
        yield {
            "locations": {"flag": (1 << 63) - 1},
            "threads": [[{**ready, "kind": "fetch_add", "order": fetch, "value": 1},
                         {**ready, "name": "wrapped", "order": "relaxed"}], []],
            "result": {"read": "wrapped"}, "start_failure_result": -1,
        }


def seq_cst_fetch_add_echo_fixtures():
    store = {"kind": "store", "name": "worker:0", "location": "x", "order": "seq_cst", "value": 1}
    peer = {"kind": "load", "name": "parent:peer", "location": "x", "order": "seq_cst"}
    echo = {**peer, "name": "worker:echo", "location": "z", "order": "acquire"}
    for order in ("seq_cst", "acq_rel"):
        yield {
            "locations": {"x": 0, "y": 0, "z": 2}, "start_failure_result": -1,
            "threads": [
                [store, {"kind": "fetch_add", "name": "worker:old", "location": "y", "order": order,
                         "value": 1}, echo],
                [{**store, "name": "parent:0", "location": "y"}, peer,
                 {**store, "name": "parent:2", "location": "z", "order": "release",
                  "value": {"read": "parent:peer", "add": 0}}],
            ],
            "result": {"op": "add",
                       "left": {"op": "multiply", "left": {"constant": 3}, "right": {"read": "worker:old"}},
                       "right": {"read": "worker:echo"}},
        }


def i32_load_store_fixtures():
    minimum, maximum = -(1 << 31), (1 << 31) - 1
    load = {"kind": "load", "name": "read", "location": "value", "order": "acquire"}
    store = {"kind": "store", "name": "publish", "location": "value", "order": "release", "value": maximum}
    base = {"cell_bits": 32, "locations": {"value": minimum}, "threads": [[load], [store]],
            "result": {"read": "read"}, "start_failure_result": -7}
    yield base
    yield {**base, "locations": {"value": -1}, "threads": [[load], [{**store, "value": 0}]]}
    yield {**base, "locations": {"value": maximum + 1}}
    yield {**base, "locations": {"value": minimum - 1}}
    yield {**base, "threads": [[load], [{**store, "value": maximum + 1}]]}
    yield {**base, "result": {"constant": 0}}
    yield {**base, "threads": [[load, {**store, "value": {"read": "read", "add": 0}}], []]}
    yield {**base, "threads": [[load], [{**store, "kind": "fetch_add"}]]}
    yield {**base, "cell_bits": 16}


def u32_load_store_fixtures():
    maximum = (1 << 32) - 1
    load = {"kind": "load", "name": "read", "location": "value", "order": "acquire"}
    store = {"kind": "store", "name": "publish", "location": "value", "order": "release", "value": maximum}
    base = {"cell_bits": 32, "cell_unsigned": True, "locations": {"value": 1 << 31},
            "threads": [[load], [store]], "result": {"read": "read"}, "start_failure_result": -1}
    yield base
    yield {**base, "locations": {"value": maximum}, "threads": [[load], [{**store, "value": 0}]]}
    yield {**base, "locations": {"value": -1}}
    yield {**base, "locations": {"value": maximum + 1}}
    yield {**base, "threads": [[load], [{**store, "value": -1}]]}
    yield {**base, "threads": [[load], [{**store, "value": maximum + 1}]]}
    yield {**base, "threads": [[load, {**store, "value": {"read": "read", "add": 0}}], []]}
    yield {**base, "threads": [[load], [{**store, "kind": "fetch_add"}]]}
    yield {**base, "result": {"op": "add", "left": {"read": "read"}, "right": {"read": "read"}}}
    yield {**base, "cell_bits": 64}


def u32_relaxed_fetch_add_fixtures():
    maximum = (1 << 32) - 1
    fetch = {"kind": "fetch_add", "name": "old", "location": "value", "order": "relaxed", "value": 1}
    after = {"kind": "load", "name": "after", "location": "value", "order": "relaxed"}
    base = {"cell_bits": 32, "cell_unsigned": True, "locations": {"value": maximum},
            "threads": [[fetch, after], []], "result": {"read": "after"}, "start_failure_result": -1}
    yield base
    yield {**base, "result": {"read": "old"}}
    yield {**base, "locations": {"value": 2}, "threads": [[{**fetch, "value": maximum}, after], []]}
    yield {**base, "threads": [[{**fetch, "value": -1}, after], []]}
    yield {**base, "threads": [[{**fetch, "value": maximum + 1}, after], []]}
    for order in ("acquire", "release", "acq_rel", "seq_cst"):
        yield {**base, "threads": [[{**fetch, "order": order}, after], []]}


def u32_widened_read_sum_fixtures():
    maximum = (1 << 32) - 1
    ready = {"kind": "load", "name": "ready", "location": "flag", "order": "acquire"}
    data = {"kind": "load", "name": "data", "location": "payload", "order": "relaxed"}
    write = {**data, "kind": "store", "name": "write", "value": 1}
    publish = {**ready, "kind": "store", "name": "publish", "order": "release", "value": maximum}
    result = {"op": "add", "left": {"read": "ready"}, "right": {"read": "data"}}
    base = {"cell_bits": 32, "cell_unsigned": True, "locations": {"flag": 0, "payload": 0},
            "start_failure_result": -1, "result": result, "threads": [[ready, data], [write, publish]]}
    yield base
    yield {**base, "threads": [[{**ready, "order": "relaxed"}, data], [write, publish]]}
    yield {**base, "locations": {"flag": maximum, "payload": maximum}, "threads": [[ready, data], []]}
    yield {**base, "result": {**result, "op": "multiply"}}
    yield {**base, "result": {**result, "left": {"constant": 1}}}
    yield {**base, "result": {**result, "right": result}}


def u32_ordered_fetch_add_fixtures():
    maximum = (1 << 32) - 1
    ready = {"kind": "load", "name": "ready", "location": "flag", "order": "acquire"}
    data = {"kind": "load", "name": "data", "location": "payload", "order": "relaxed"}
    write = {**data, "kind": "store", "name": "write", "value": 1}
    publish = {**ready, "kind": "store", "name": "publish", "order": "release", "value": maximum}
    acquire_read = {**ready, "kind": "fetch_add", "value": 1}
    acquire_write = {**acquire_read, "name": "publish", "value": maximum}
    base = {"cell_bits": 32, "cell_unsigned": True, "locations": {"flag": 0, "payload": 0},
            "start_failure_result": -1, "result": {"op": "add", "left": {"read": "ready"}, "right": {"read": "data"}},
            "threads": [[acquire_read, data], [write, publish]]}
    yield base
    yield {**base, "threads": [[{**acquire_read, "order": "relaxed"}, data], [write, publish]]}
    yield {**base, "threads": [[ready, data], [write, acquire_write]]}
    yield {**base, "threads": [[{**acquire_read, "order": "release"}, data], [write, publish]]}
    yield {**base, "threads": [[ready, data], [write, {**acquire_write, "order": "release"}]]}
    yield {**base, "threads": [[{**acquire_read, "order": "acq_rel"}, data], [write, publish]]}
    yield {**base, "threads": [[ready, data], [write, {**acquire_write, "order": "acq_rel"}]]}


def u32_fence_publication_fixtures():
    ready = {"kind": "load", "name": "ready", "location": "flag", "order": "relaxed"}
    data = {"kind": "load", "name": "data", "location": "payload", "order": "relaxed"}
    write = {**data, "kind": "store", "name": "write", "value": 1}
    publish = {**ready, "kind": "store", "name": "publish", "value": (1 << 32) - 1}
    acquire = {"kind": "fence", "name": "read_fence", "order": "acquire"}
    release = {"kind": "fence", "name": "write_fence", "order": "release"}
    base = {"cell_bits": 32, "cell_unsigned": True, "locations": {"flag": 0, "payload": 0},
            "start_failure_result": -1, "result": {"op": "add", "left": {"read": "ready"}, "right": {"read": "data"}},
            "threads": [[ready, acquire, data], [write, release, publish]]}
    yield base
    yield {**base, "threads": [[ready, acquire, data], [write, publish, release]]}
    yield {**base, "threads": [[acquire, ready, data], [write, release, publish]]}
    for order in ("acq_rel", "seq_cst"):
        yield {**base, "threads": [[ready, acquire, data], [write, {**release, "order": order}, publish]]}


def i32_relaxed_fetch_add_fixtures():
    maximum = (1 << 31) - 1
    fetch = {"kind": "fetch_add", "name": "old", "location": "value", "order": "relaxed", "value": 1}
    after = {"kind": "load", "name": "after", "location": "value", "order": "relaxed"}
    base = {"cell_bits": 32, "locations": {"value": maximum}, "threads": [[fetch, after], []],
            "result": {"read": "after"}, "start_failure_result": -1}
    yield base
    yield {**base, "result": {"read": "old"}}
    yield {**base, "locations": {"value": -(1 << 31)}, "threads": [[{**fetch, "value": -1}, after], []]}
    yield {**base, "threads": [[{**fetch, "value": maximum + 1}, after], []]}
    for order in ("acquire", "release", "acq_rel", "seq_cst"):
        yield {**base, "threads": [[{**fetch, "order": order}, after], []]}
    yield {**base, "locations": {"value": -(1 << 31)},
           "threads": [[{**fetch, "order": "acq_rel", "value": -1}, after], []]}


def i32_widened_read_sum_fixtures():
    ready = {"kind": "load", "name": "ready", "location": "flag", "order": "acquire"}
    data = {"kind": "load", "name": "data", "location": "payload", "order": "relaxed"}
    write = {**data, "kind": "store", "name": "write", "value": 1}
    publish = {**write, "name": "publish", "location": "flag", "order": "release", "value": 2}
    result = {"op": "add", "left": {"read": "ready"}, "right": {"read": "data"}}
    base = {"cell_bits": 32, "locations": {"flag": 0, "payload": 0}, "start_failure_result": -1,
            "result": result, "threads": [[ready, data], [write, publish]]}
    yield base
    yield {**base, "threads": [[{**ready, "order": "relaxed"}, data], [write, publish]]}
    fetch_add = {**ready, "kind": "fetch_add", "order": "relaxed", "value": 1}
    yield {**base, "threads": [[fetch_add, data], [write, publish]]}
    for order in ("acquire", "release", "acq_rel"):
        yield {**base, "threads": [[{**fetch_add, "order": order}, data], [write, publish]]}
    for order in ("relaxed", "acquire", "release", "acq_rel"):
        yield {**base, "threads": [[ready, data], [write, {**publish, "kind": "fetch_add", "order": order}]]}
    for bound in (-(1 << 31), (1 << 31) - 1):
        yield {**base, "locations": {"flag": bound, "payload": bound}, "threads": [[ready, data], []]}
    yield {**base, "result": {**result, "op": "multiply"}}
    yield {**base, "result": {**result, "right": {"constant": 1}}}
    yield {**base, "result": {**result, "left": result}}


def narrow_seq_cst_fetch_add_marker_fixtures(unsigned):
    marker = {"kind": "load", "name": "marker", "location": "x", "order": "seq_cst"}
    store = {"kind": "store", "name": "publish", "location": "y", "value": 1, "order": "seq_cst"}
    width = {"cell_bits": 32, **({"cell_unsigned": True} if unsigned else {})}
    sentinel = (1 << 32) - 1 if unsigned else 4
    for order in ("seq_cst", "acq_rel"):
        yield {
            **width, "locations": {"x": 0, "y": 0}, "start_failure_result": -1,
            "threads": [
                [marker, {"kind": "fetch_add", "name": "old", "location": "y", "value": 1, "order": order}],
                [store, {**store, "name": "anchor", "location": "x", "value": 2},
                 {**store, "name": "signal", "location": "x", "value": sentinel, "order": "relaxed"}],
            ],
            "result": {"op": "add", "left": {"read": "marker"}, "right": {"read": "old"}},
        }


def fixtures():
    kinds = {
        "load": ("relaxed", "acquire", "seq_cst"),
        "store": ("relaxed", "release", "seq_cst"),
        "fetch_add": ("relaxed",),
    }
    options = [
        {"kind": kind, "location": location, "order": order}
        for kind, orders in kinds.items()
        for location, order in product(("y", "x"), orders)
    ]
    for selected in product(options, repeat=4):
        operations = []
        for index, (name, operation) in enumerate(zip(("z", "r", "p", "a"), selected, strict=True)):
            row = {**operation, "name": name}
            if row["kind"] != "load":
                row["value"] = (index % 2) * 2 - 1
            operations.append(row)
        yield fixture(operations)

    read = {"kind": "load", "name": "read", "order": "seq_cst", "location": "x"}
    store = {"kind": "store", "name": "store", "order": "seq_cst", "location": "x", "value": 1}
    six = fixture([read, store, *({**store, "name": f"w{i}"} for i in range(4))])
    yield six
    yield {**six, "threads": [*six["threads"], [{**store, "name": "seventh"}]]}
    yield {**six, "locations": {f"unused{i}": 0 for i in range(13)}}
    yield {
        **fixture([read, store]),
        "locations": {"x": (1 << 63) - 1},
        "result": {"op": "multiply", "left": {"read": "read"}, "right": {"constant": 2}},
    }
    yield {**fixture([read, store]), "result": {"constant": -1}}

    ready = {**read, "name": "ready", "order": "acquire"}
    payload = {**read, "name": "payload", "location": "y", "order": "relaxed"}
    write = {**store, "name": "write", "location": "y", "order": "relaxed"}
    publish = {**store, "name": "publish", "order": "release"}
    relay = {**store, "name": "relay", "kind": "fetch_add", "order": "relaxed"}
    publication = {
        **fixture([ready, payload, write, publish, relay]),
        "locations": {"x": 0, "y": 0},
        "result": result_expression(["ready", "payload"]),
    }
    yield publication
    break_sequence = {**store, "name": "break", "order": "relaxed"}
    yield {**publication, "threads": [[ready, payload], [write, publish, break_sequence, relay]]}
    yield {
        **fixture([relay, read]),
        "locations": {"x": (1 << 63) - 1},
        "result": {"read": "relay"},
    }
    yield from fence_publication_fixtures()
    yield from compare_exchange_fixtures()
    yield from compare_sc_failure_fixtures()
    yield from compare_projection_fixtures()
    yield from copy_store_fixtures()
    yield from compare_dependency_fixtures()
    yield from ordered_fetch_add_fixtures()
    yield from seq_cst_fetch_add_echo_fixtures()
    yield from i32_load_store_fixtures()
    yield from u32_load_store_fixtures()
    yield from u32_relaxed_fetch_add_fixtures()
    yield from u32_widened_read_sum_fixtures()
    yield from u32_ordered_fetch_add_fixtures()
    yield from u32_fence_publication_fixtures()
    yield from i32_relaxed_fetch_add_fixtures()
    yield from i32_widened_read_sum_fixtures()
    yield from narrow_seq_cst_fetch_add_marker_fixtures(unsigned=False)
    yield from narrow_seq_cst_fetch_add_marker_fixtures(unsigned=True)


def witness_row(witness):
    if witness is None:
        return None
    return {**asdict(witness), "sb": sorted(witness.sb), "sw": sorted(witness.sw),
            "hb": sorted(witness.hb)}


def main():
    for item in fixtures():
        try:
            expected = [(result, witness_row(witness)) for result, witness in sorted(outcomes(item).items())]
        except (model.InvalidFixture, model.UnsupportedFixture) as error:
            expected = str(error)
        print(json.dumps((item, expected), separators=(",", ":")))


if __name__ == "__main__":
    main()
