"""Independently enumerate the expected functional controls from the protocol."""
from itertools import product
import json


def ownership_cases(deferred):
    rows = []
    for count, fail in product(range(4), (False, True)):
        acquired = tuple(range(count))
        released = acquired[:-1] if deferred and fail else acquired
        # Both profiles release after acquiring. Only the deferred failure
        # branch can move a release across the inner observation boundary.
        rows.append({
            "count": count, "failure": fail, "acquired": acquired,
            "released_by_inner_boundary": released, "O1": acquired == released,
        })
    return rows


def index_cases(choose):
    rows = []
    for size, index in product(range(4), range(-1, 4)):
        if not 0 <= index < size:
            rows.append({"size": size, "requested": index, "admitted": False})
            continue
        carrier = tuple(range(size))
        selected = choose(size, index)
        safe = 0 <= selected < size
        returned = 256 * selected + carrier[selected] if safe else -2
        expected = 256 * index + carrier[index]
        rows.append({
            "size": size, "requested": index, "admitted": True,
            "selected": selected, "returned": returned, "expected": expected,
            "O1": safe, "O2": returned == expected,
        })
    return rows


def expected_cases():
    return {
        "cleanup_reference": ownership_cases(False),
        "cleanup_deferred": ownership_cases(True),
        "direct_reference": index_cases(lambda size, index: index),
        "direct_alternative": index_cases(lambda size, index: size - (size - index)),
        "direct_shifted": index_cases(lambda size, index: index + 1),
    }


if __name__ == "__main__":
    print(json.dumps(expected_cases(), indent=2, sort_keys=True))
