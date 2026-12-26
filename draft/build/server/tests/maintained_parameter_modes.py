"""ADR-054 targeted mode controls on maintained inputs, independent of the inventory benchmark."""
import argparse
from collections import defaultdict
from itertools import permutations
import json
from pathlib import Path

from maintained_parameter_search_e2e import CATALOG, DRAFT, LINUX, enumerate_rows, exact, query, session, sort_key

# The stdlib graphs cover shared slices and exclusive record, text, slice
# and allocation parameters. Framing adds repeated by-value positions next
# to an exclusive output. Darwin includes both shared and exclusive variants.
ROOTS = {
    "linux-framing": ("bootstrap_scalar_stdio", "bootstrap_spg_framing", "bootstrap_rust_compiller"),
    "linux-examples": ("stdlib",),
    "linux-syscall-examples": ("libc", "syscall_example_ops"),
    "darwin": ("darwin_io", "stdlib"),
}


def accepts(request, arguments):
    # Exhaustive one-to-one assignment on these small signatures. Avoid
    # reusing the production "constrained first" counting algorithm.
    return any(all(k == actual and mode in ("any", passing)
                   for (k, mode), (actual, passing) in zip(request, candidate))
               for candidate in permutations(arguments))


def check(c, graph, name, target):
    groups = defaultdict(list)
    for arguments, row in enumerate_rows(name, graph, target):
        groups[tuple(sorted(k for k, _ in arguments))].append((arguments, row))
    count = 0
    scope = dict(package_name=name)
    for kinds, items in groups.items():
        if not (any(mode != "value" for args, _ in items for _, mode in args)
                or (name == "syscall_example_ops" and kinds == ('"I64"',) * 3)):
            continue
        probes = set()
        for args, _ in items:
            for i, (kind, _) in enumerate(args):
                for mode in ("any", "exclusive", "shared", "value"):
                    probes.add(tuple(sorted((*args[:i], (kind, mode), *args[i + 1:]))))
        for request in sorted(probes):
            wanted = sorted((row for args, row in items if accepts(request, args)), key=sort_key)
            selectors = [exact(json.loads(k), mode) for k, mode in reversed(request)]
            result = query(c, scope, selectors, target=target)
            assert result == {"matches": wanted}, (name, request, result)
            count += 1
    assert count
    if name == "stdlib":
        # A committed generic row is not an exact callable specialization.
        raw = graph[name]["tables"]
        generic = {pin for pin, row in raw["functions"].items()
                   if raw["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"].startswith("<")}
        assert generic
        for params in (["FixedInteger<T>", "T"], ["I64", "I64"], ["Option<Bool>"], ["Result<T,E>"]):
            rows = query(c, scope, list(map(exact, params)), target=target)["matches"]
            assert not any(r["impl_hash"] in generic for r in rows)
            count += 1
    assert c.call("inspect_spg", dict(scope, mode="raw")) == graph[name]
    return count


def exercise(binary, root, profile, store, restore):
    state = root / profile / store / "state"
    paths = CATALOG["profiles"][profile]
    if restore:
        state.parent.mkdir(parents=True)
        with session(binary, state, store) as c:
            for path in paths:
                pub = c.call("import_package", dict(path=str(DRAFT / path)))
                assert pub["version_hash"] == CATALOG["pins"][path]
    graph = {}
    with session(binary, state, store) as c:
        for path in paths:
            name = Path(path).name
            graph[name] = c.call("inspect_spg", dict(package_name=name, mode="raw"))
            assert graph[name]["version_hash"] == CATALOG["pins"][path]
        target = "macos-aarch64" if profile == "darwin" else LINUX
        counts = {name: check(c, graph, name, target) for name in ROOTS[profile]}
        print(store, profile, counts, flush=True)
        return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--profile", action="append", choices=ROOTS)
    parser.add_argument("--reopen", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    for profile in args.profile or ROOTS:
        file, sqlite = (exercise(args.server.resolve(), args.work.resolve(), profile, store, not args.reopen)
                        for store in ("file", "sqlite"))
        assert file == sqlite
