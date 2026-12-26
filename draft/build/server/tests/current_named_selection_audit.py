"""Read the current named wire roster without re-running the publication matrix."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

from bootstrap_current_unified_boundary_e2e import varint
from labeled_named_roster import DRAFT, archived_function_rows, independent_decoder, records
from named_catalog_inventory import table


def digest(obj):
    return sha256(json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def parts(raw):
    # All columns used here are length-delimited. The selected manifest
    # repeats implementation and binding fields in wire order.
    pos = 0
    while pos < len(raw):
        tag, pos = varint(raw, pos)
        size, pos = varint(raw, pos)
        assert tag & 7 == 2 and pos + size <= len(raw)
        yield tag >> 3, raw[pos : pos + size]
        pos += size


def single(raw):
    pairs = list(parts(raw))
    assert len(dict(pairs)) == len(pairs)
    return dict(pairs)


def fields(path, name, decode):
    for raw in table(path, name, decode):
        yield single(raw)


def manifest(path, decode, bindings, reachable):
    (version,) = fields(path, "versions", decode)
    selected = list(parts(version[2]))
    implementations = [value.decode() for key, value in selected if key == 2]
    assert sorted(implementations) == sorted(reachable), path
    mapped = []
    for key, value in selected:
        if key == 4:
            row = single(value)
            mapped.append((version[1].decode(), *(row[k].decode() for k in (1, 4, 2, 3))))
    assert sorted(mapped) == sorted(bindings), path


def read_selection(draft):
    wave = json.loads((draft / "reports/implementation-073-075-integration-wave11.json").read_bytes())
    wave["unified"]["examples/profiles/managed/managed_balance_transfer"] = dict(
        rows=3, pins="aa313b564d3cd7e05aa2debe8522d5d67d4a2dc4e23773c182bf16a2685d7d2a"
    )
    decode = independent_decoder()
    counts = Counter()
    selected = {}
    detached = {}
    providers = {}
    dependencies = {}
    for path, selection in wave["unified"].items():
        p = draft / path
        rows = archived_function_rows(p)
        assert selection == dict(rows=len(rows), pins=digest(sorted(rows)))
        interfaces = {i: (n, c, s) for i, n, c, s in records(p, "interfaces", (2, 3, 4, 5))}
        rules = {r[2].decode() for r in fields(p, "contract_rules", decode)}
        bound = set()
        bindings = list(records(p, "bindings", (2, 3, 4, 6, 7)))
        versions = {b[0] for b in bindings}
        assert len(versions) == 1
        providers[path] = (p.name, versions.pop())
        dependencies[path] = {
            (r[1].decode(), r[3].decode()) for r in fields(p, "imports", decode) if r[2] == b"native_package"
        }
        for ver, i, impl, a, o in bindings:
            name, public, signature = interfaces[i]
            assert signature == rows[impl][0]
            bound.add(impl)
            counts["bindings"] += 1
            counts["different_contracts"] += int(public != rows[impl][2])
            counts["public_rules"] += int(public in rules)
        for pin, (_, _, provided, _, _, text) in rows.items():
            role = "declaration" if text.startswith("extern ") else "bound" if pin in bound else "private"
            if role == "declaration":
                assert pin in bound
            counts[role] += 1
            counts[role + "_with_rules"] += int(provided in rules)
            if text.startswith("// stdlib "):
                assert "/linux-descriptor-bootstrap/" in path
                counts["directives"] += 1
        edges = []
        for r in fields(p, "verification_obligations", decode):
            if r[3] == b"call_compatibility":
                caller, callee, required, context = [r[i].decode() for i in (4, 5, 8, 9)]
                assert caller in rows and len(required) == len(context) == 64
                edges.append((caller, callee, required, context))
                counts["local" if callee in rows else "external"] += 1
        reachable = bound.copy()
        while True:
            next_set = reachable | {b for a, b, _, _ in edges if a in reachable and b in rows}
            if next_set == reachable:
                break
            reachable = next_set
        manifest(p, decode, bindings, reachable)
        if rows.keys() - reachable:
            detached[path] = rows.keys() - reachable
        selected[path] = dict(
            bindings=bindings,
            interfaces=interfaces,
            edges=edges,
            functions={k: [*v[:-1], sha256(v[-1].encode()).hexdigest()] for k, v in rows.items()},
            tables={
                key: sha256((p / (key + ".dump")).read_bytes()).hexdigest()
                for key in ("function_signatures", "contracts", "contract_rules", "imports")
            },
        )
    assert len(selected) == 40
    assert detached.keys() == {
        "packages/profiles/linux-core/libc",
        "packages/profiles/linux-descriptors/libc",
    }
    assert len(set.union(*detached.values())) == 3 and all(len(x) == 3 for x in detached.values())
    assert counts == dict(
        bindings=643,
        different_contracts=72,
        public_rules=389,
        bound=603,
        bound_with_rules=418,
        external=245,
        local=553,
        declaration=10,
        declaration_with_rules=7,
        private=15,
        private_with_rules=15,
        directives=4,
    )
    pins = {k for v in selected.values() for k in v["functions"]}
    assert len(pins) == 361
    variants = Counter()
    ambiguous = Counter()
    for path, v in selected.items():
        for caller, callee, required, _ in v["edges"]:
            if callee in v["functions"]:
                assert required == v["functions"][callee][2]
                continue
            candidates = [
                key
                for key, identity in providers.items()
                if identity in dependencies[path]
                and any(row[2] == callee for row in selected[key]["bindings"])
            ]
            variants[len(candidates)] += 1
            if len(candidates) == 2:
                assert set(candidates) == {
                    "packages/profiles/linux-descriptor-bootstrap/stdlib",
                    "packages/profiles/linux-framing/stdlib",
                }
                family = (
                    "linux-descriptor-bootstrap"
                    if "/linux-descriptor-bootstrap/" in path
                    else "linux-framing"
                )
                ambiguous[family, path.split("/")[-1]] += 1
                candidates = [p for p in candidates if f"/{family}/" in p]
            (provider,) = candidates
            target = selected[provider]
            provided = target["functions"][callee][2]
            public = {target["interfaces"][i][1] for _, i, b, _, _ in target["bindings"] if b == callee}
            assert required == provided and required in public
    assert variants == {1: 201, 2: 44}
    assert ambiguous == {
        (family, role): n
        for family in ("linux-descriptor-bootstrap", "linux-framing")
        for role, n in (
            ("bootstrap_scalar_stdio", 4),
            ("bootstrap_spg_framing", 9),
            ("bootstrap_rust_compiller", 9),
        )
    }
    return selected, counts


def compare_contexts(previous, current):
    """Allow reordered calls and changed contexts, preserving edge multiplicity."""
    assert previous.keys() == current.keys()
    changes = {}
    for path, selection in current.items():
        before, after = previous[path].copy(), selection.copy()
        old_edges, new_edges = before.pop("edges"), after.pop("edges")
        assert before == after, path
        assert Counter(e[:3] for e in old_edges) == Counter(e[:3] for e in new_edges), path
        changed = sum((Counter(new_edges) - Counter(old_edges)).values())
        if changed:
            changes[path] = changed
    return changes


def audit(previous_draft=None):
    selected, counts = read_selection(DRAFT)
    assert digest(selected) == "690e5c5e9f421e93a9e78844521f9b3e16302ccc3670efa5587ca84f2058a305"
    if previous_draft is not None:
        previous, _ = read_selection(previous_draft)
        assert digest(previous) == "03d1a8f9cb3af6caffbf28f4cd251d37d078cf57638e3b0c3ea24a670ab51da4"
        changes = compare_contexts(previous, selected)
        print("Changed call contexts", sum(changes.values()), changes)
    print(len(selected), dict(counts), digest(selected))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--previous-draft", type=Path, help="compare with the Wave 17 draft directory")
    if not __debug__:
        parser.error("audit requires assertions")
    audit(parser.parse_args().previous_draft)
