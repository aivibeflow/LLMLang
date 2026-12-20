"""Validate native P02–P05 boundary fixtures against independent finite oracles."""

import argparse
import ctypes as c
from hashlib import sha256
from itertools import combinations_with_replacement, permutations, product
import json
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
DAFNY = HERE.parent / "DAFNY-ACCEPTANCE-01/Cases.dfy"


class Links(c.Structure):
    """One node with two atomic fixture fields."""

    _fields_ = [("previous", c.c_int32), ("next", c.c_int32)]


class Node(c.Structure):
    """Child pointers represented as exact arena indices in the native fixture."""

    _fields_ = [("left", c.c_int32), ("right", c.c_int32)]


def native(path):
    """Bind all native scalar and aggregate signatures."""
    library = c.CDLL(str(path))
    library.search.argtypes = (c.POINTER(c.c_int32), c.c_size_t, c.c_int32, c.POINTER(c.c_size_t))
    library.search.restype = c.c_int
    library.sort_window.argtypes = (c.POINTER(c.c_int32), c.c_size_t, c.c_size_t)
    library.sort_window.restype = None
    library.connect.argtypes = (c.POINTER(Links), c.c_size_t, c.c_size_t)
    library.connect.restype = None
    library.tree_count.argtypes = (c.POINTER(Node), c.c_int32, c.c_uint64, c.POINTER(c.c_uint64))
    library.tree_count.restype = c.c_int
    return library


def search(library):
    """Compare exact membership and distinguish an incomplete search."""
    for n in range(6):
        for values, key in product(combinations_with_replacement((-1, 0, 1), n), range(-2, 3)):
            items = (c.c_int32 * n)(*values)
            steps = c.c_size_t()
            answer = library.search(items, n, key, c.byref(steps))
            expected = [index for index, value in enumerate(values) if key == value] or [-1]
            yield {"array": values, "key": key, "result": answer, "valid": expected, "steps": steps.value,
                   "pass": answer in expected and steps.value <= n}


def sort(library):
    """Compare full arrays to a separate sorted slice and surrounding frame."""
    for n in range(5):
        for values in product((-1, 0, 1), repeat=n):
            for low, high in combinations_with_replacement(range(n + 1), 2):
                items = (c.c_int32 * n)(*values)
                library.sort_window(items, low, high)
                expected = [*values[:low], *sorted(values[low:high]), *values[high:]]
                yield {"array": values, "window": (low, high), "result": list(items), "expected": expected,
                       "sorted_result": list(items)[low:high] == sorted(items[low:high]),
                       "pass": list(items) == expected}


def connect(library):
    """Check both changed fields and the complete frame while other links already exist."""
    for left, right, first, second in permutations(range(4)):
        start = [[-1, -1] for _ in range(4)]
        start[first][1], start[second][0] = second, first
        native_arena = (Links * 4)(*(Links(*entry) for entry in start))
        library.connect(native_arena, left, right)
        expected = [row.copy() for row in start]
        expected[left][1], expected[right][0] = right, left
        observed = [[row.previous, row.next] for row in native_arena]
        yield {"input": start, "endpoints": (left, right), "result": observed, "expected": expected,
               "pass": observed == expected}


def topologies(size):
    """Enumerate every ordered binary-tree shape with a finite number of nodes."""
    if size == 0:
        yield None
        return
    for left in range(size):
        for a, b in product(topologies(left), topologies(size - 1 - left)):
            yield a, b


def tree(library):
    """Use exact enumerated topology size and a checked limit as the oracle."""
    for size in range(5):
        for shape, limit in product(topologies(size), range(6)):
            rows = []

            def encode(item):
                if item is None:
                    return -1
                left, right = (encode(child) for child in item)
                index = len(rows)
                rows.append(Node(left, right))
                return index

            root = encode(shape)
            assert len(rows) == size
            arena = (Node * len(rows))(*rows)
            out = c.c_uint64(999)
            actual = library.tree_count(arena, root, limit, c.byref(out))
            expected = (1, size) if size <= limit else (0, 999)
            yield {"tree": shape, "limit": limit, "result": (actual, out.value), "expected": expected,
                   "pass": (actual, out.value) == expected}


def command(*args):
    """Execute one exact proof, compiler or version command."""
    return subprocess.check_output([str(arg) for arg in args], text=True, timeout=40)


def pin(path):
    """Identify a relevant source or executable by content."""
    return sha256(path.read_bytes()).hexdigest()


def main():
    """Run the checked lemmas and the full declared native matrix."""
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("lean", "cc"):
        parser.add_argument(tool, type=lambda arg: Path(arg).resolve(strict=True))
    args = parser.parse_args()
    proofs = command(args.lean, "-DwarningAsError=true", HERE / "Obligations.lean").splitlines()
    assert len(proofs) == 15 and all("sorryAx" not in result and "native_decide" not in result for result in proofs)
    summaries = []
    with TemporaryDirectory(prefix="llmlang-dafny-transfer-") as directory:
        root = Path(directory)
        for optimization, mutation in product(("-O0", "-O2"), (False, True)):
            path = root / f"native-{optimization}-{mutation}.so"
            flags = ("-DMUTATE", "-Wno-unused-parameter") if mutation else ()
            command(args.cc, "-std=c17", "-Wall", "-Wextra", "-Werror", "-shared", "-fPIC", optimization,
                    *flags, HERE / "reference.c", "-o", path)
            library = native(path)
            by_case = {}
            for case, oracle in (("P02", search), ("P03", sort), ("P04", connect), ("P05", tree)):
                rows = list(oracle(library))
                failures = [item for item in rows if not item["pass"]]
                assert bool(failures) == mutation, (case, optimization, failures)
                if case == "P03" and mutation:
                    assert all(item["sorted_result"] for item in failures)
                by_case[case] = {"cases": len(rows), "failed": len(failures), "first_failure": next(iter(failures), None),
                                 "observations_sha256": sha256(json.dumps(rows, sort_keys=True).encode()).hexdigest()}
            summaries.append({"optimization": optimization, "mutation": mutation, "native_sha256": pin(path),
                              "cases": by_case})
    print(json.dumps({"python": platform.python_version(), "proofs": proofs,
        "tools": {name: {"version": command(tool, "--version").splitlines()[0], "sha256": pin(tool)}
                  for name, tool in vars(args).items()},
        "source_sha256": {file.name: pin(file) for file in (Path(__file__), HERE/"Obligations.lean", HERE/"reference.c", DAFNY)},
        "native": summaries,
    }, indent=2))


if __name__ == "__main__":
    main()
