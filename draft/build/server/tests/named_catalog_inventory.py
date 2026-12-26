"""Independent occurrence and identity audit of the wave 7 product selections."""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path

from bootstrap_current_unified_boundary_e2e import archived_function_rows, wire_spans
from bootstrap_spg_framing_e2e import MAGIC, frames, independent_decoder
from check_unified_coverage import SNAPSHOT, catalog_inventory
from unified_active_named_e2e import PROVIDERS, ROOTS
from unified_profile_named_e2e import DRAFT, ROWS
from unified_size_spelling_e2e import digest

REPORT = DRAFT / "reports/implementation-074-named-catalog.json"


def fields(raw, tags):
    return [raw[start:end] for start, end in wire_spans(raw, tags)]


def table(root, name, decode):
    data = (root / (name + ".dump")).read_bytes()
    assert data.startswith(MAGIC)
    for block in frames(data):
        yield decode(MAGIC + block)


def labeled(root, decode, snapshot):
    def read(name):
        return json.loads((root / (name + ".json")).read_bytes())

    manifest = read("manifest")
    label = read("package")["selection"]["version"]
    version, = [v["versionHash"] for v in read("versions") if v["version"] == label]
    profile = manifest["profile"]
    assert profile in ("llmlang.spg.tables.v15", "llmlang.spg.tables.v17")
    foreign = profile.endswith(".v17")
    sources = {r["implHash"]: r for r in read("functions")}
    records = {}
    for raw in table(root, "functions", decode):
        pin, body, contract, signature, arch, os_name = fields(raw, (2, 4, 5, 6, 7, 8))
        pin = pin.decode()
        row = sources[pin]
        assert pin not in records
        assert [s.decode() for s in (contract, signature, arch, os_name)] == [
            row[k] for k in ("providedContractHash", "functionSignatureHash", "arch", "os")]
        if foreign:
            declaration, = fields(body, (2,))
            provider, symbol = fields(declaration, (1, 2))
            assert row["canonicalBody"] == {"foreign": {"importHash": provider.decode(), "symbol": symbol.decode()}}
        else:
            assert body.decode() == row["canonicalBody"]
        key = (root.relative_to(DRAFT).as_posix(), pin)
        assert snapshot[key]["status"] == ("DECLARATION" if foreign else "EQUIVALENT")
        records[pin] = (None, foreign, sha256(raw).hexdigest())
    assert records.keys() == sources.keys()
    return dict(profile=profile, label=label, version=version, dependencies=manifest["dependencies"]), records


def named(root, decode, selected):
    profile, language, registry = [x.decode() for x in fields((root / "manifest.pb").read_bytes(), (1, 2, 3))]
    version_row, = table(root, "versions", decode)
    version = fields(version_row, (1, 2))[0].decode()
    assert version == selected["version"]
    pins = {}
    for row in table(root, "imports", decode):
        # The only non-package import in this catalog is System.
        parts = fields(row, (1, 2, 3) if root.name != "darwin_io" else (1, 2))
        library, kind, *revision = [x.decode() for x in parts]
        slot = library + ":" + kind
        assert slot not in pins
        pins[slot] = revision[0] if revision else None
    assert pins == selected["imports"], root
    signatures = {}
    for raw in table(root, "function_signatures", decode):
        key, text = fields(raw, (1, 2))
        material = f"llmlang-function-signature/v2\0{language}\0sha256:{registry}\0".encode() + text
        assert sha256(material).hexdigest() == key.decode()
        signatures[key.decode()] = text
    # The strict field list rejects both AST-only and dual-arm rows. Include
    # all reference metadata when comparing repeated stored occurrences.
    wire = archived_function_rows(root)
    records = {}
    for raw in table(root, "functions", decode):
        key = fields(raw, (1, 2, 4, 5, 6, 7, 8))[0].decode()
        signature, body, contract, arch, os_name, text = wire[key]
        assert signature in signatures
        identity = dict(function_signature_hash=signature, body_hash=body, provided_contract_hash=contract)
        if arch or os_name:
            identity.update(arch=arch, os=os_name)
        assert key == digest("llmlang-implementation/v2", identity)
        assert text.startswith(("extern ", "{"))
        records[key] = (body, text.startswith("extern "), sha256(raw).hexdigest())
    assert records.keys() == wire.keys()
    return dict(profile=profile, version=version, imports=pins), records


def labeled_scope(selections, catalog):
    # Record only correspondences supported by separate checked receipts.
    # A provider role can survive a signature, contract or identity change.
    core = json.loads((DRAFT / "build/server/tests/fixtures/core_publication.json").read_bytes())
    for name, item in core.items():
        mapped = {r["labeled"] for r in item["functions"].values() if r["labeled"]}
        selections["packages/" + name]["core_source_roles"] = len(mapped)
    selections["packages/stdlib"]["darwin_requires_proof"] = catalog["darwin"]["refused"]
    selections["packages/darwin_io"]["current_declarations"] = catalog["darwin"]["declarations"]
    selections["packages/libm"]["numerical_source_roles"] = catalog["libm"]["stored"]
    selections["packages/libm"]["hardware_excluded"] = catalog["libm"]["hardware"]
    for path, item in selections.items():
        if item["group"] == "labeled" and path.startswith("examples/"):
            counterpart = "examples/profiles/linux-x86_64/" + Path(path).name
            if counterpart in selections:
                item["separate_entry_selection"] = counterpart
            else:
                # Checked by check_syscall_examples.py --refusals-only.
                assert Path(path).name[:4] in {"0004", "0005", "0006", "0007", "0008"}
                item["entry_proposal"] = "refused"


def inventory():
    decode = independent_decoder()
    snapshot = {(r["package"], r["impl_hash"]): r for r in json.loads(SNAPSHOT.read_bytes())["rows"]}
    # Also compare the historical logical digests and compatibility closure.
    catalog = catalog_inventory(DRAFT)
    replay = dict(ROWS)
    for name, version in ROOTS.items():
        path = (PROVIDERS if name in ("builtin", "syscalls", "stdlib") else DRAFT / "packages") / name
        dependencies = {"builtin": (), "syscalls": ("builtin",), "stdlib": ("builtin", "syscalls")}
        imports = {n + ":native_package": ROOTS[n] for n in dependencies.get(name, ("stdlib",))}
        replay[path.relative_to(DRAFT).as_posix()] = dict(version=version, imports=imports)
    products = {f.parent for tree in ("examples", "packages") for f in (DRAFT / tree).rglob("functions.dump")}
    unified = {p.parent for p in DRAFT.rglob("manifest.pb") if "target" not in p.parts}
    assert {p.relative_to(DRAFT).as_posix() for p in unified} == replay.keys()
    locations = defaultdict(list)
    forms = defaultdict(set)
    bodies = defaultdict(set)
    selections = {}
    pins = defaultdict(set)
    for root in sorted(products | unified):
        path = root.relative_to(DRAFT).as_posix()
        if root in unified:
            meta, rows = named(root, decode, replay[path])
            group = "named" if root in products else "fixture"
        else:
            meta, rows = labeled(root, decode, snapshot)
            group = "labeled"
        bound = set()
        for raw in table(root, "bindings", decode):
            version, _, pin, _, _ = fields(raw, (2, 3, 4, 6, 7))
            if root in unified:
                assert version.decode() == meta["version"]
            if version.decode() == meta["version"]:
                bound.add(pin.decode())
        assert bound <= rows.keys()
        dump = sha256((root / "functions.dump").read_bytes()).hexdigest()
        if path in ROWS:
            item = ROWS[path]
            assert (len(rows), len(bound), dump) == (item["rows"], item["bound"], item["functions_dump"])
        declarations = sum(foreign for _, foreign, _ in rows.values())
        selections[path] = dict(meta, group=group, rows=len(rows), declarations=declarations,
                                bound=len(bound), functions_dump=dump)
        for pin, (body, _, wire) in rows.items():
            locations[pin].append(path)
            forms[pin].add(wire)
            if body and group == "named":
                bodies[body].add(pin)
        pins[group].update(rows)
    # Only count matches against the 17 live labeled sets. The 92 retired
    # bootstrap comparison rows must not leak into this denominator.
    for path, item in selections.items():
        if item["group"] == "labeled":
            candidates = [r for (owner, key), r in snapshot.items() if owner == path and key in pins["labeled"]]
            assert len(candidates) == item["rows"]
            item["comparison_body_matches"] = sum(r.get("body_hash") in bodies for r in candidates)
            for name, revision in item["dependencies"].items():
                assert selections["packages/" + name]["label"] == revision
        else:
            for slot, version in item["imports"].items():
                if version is not None:
                    owner, kind = slot.split(":")
                    assert kind == "native_package"
                    assert any(Path(label).name == owner and entry["version"] == version
                               for label, entry in selections.items() if entry["group"] == item["group"])

        item["shared"] = sum(path in paths and len(paths) > 1 for paths in locations.values())
    labeled_scope(selections, catalog)
    assert catalog["roots"] == len(products)
    assert catalog["unified"] == sum(s["rows"] for s in selections.values() if s["group"] == "named")
    assert pins["named"].isdisjoint(pins["labeled"])
    assert pins["fixture"].isdisjoint(pins["named"] | pins["labeled"])
    groups = {}
    for name, keys in pins.items():
        members = [s for s in selections.values() if s["group"] == name]
        groups[name] = dict(roots=len(members), rows=sum(s["rows"] for s in members),
                            declarations=sum(s["declarations"] for s in members), distinct_impl=len(keys),
                            occurrences=dict(sorted(Counter(str(len(locations[k])) for k in keys).items())))
    return dict(groups=groups, selections=selections, product_impl=len(pins["named"] | pins["labeled"]),
                product_named_body=len(bodies), repeated_impl={k: v for k, v in locations.items() if len(v) > 1},
                differing_wire={k: sorted(v) for k, v in forms.items() if len(v) > 1},
                shared_body={k: sorted(v) for k, v in bodies.items() if len(v) > 1})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, help="write an independent candidate report instead of comparing")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    result = inventory()
    data = (json.dumps(result, indent=2, sort_keys=True) + "\n").encode()
    if args.output:
        args.output.write_bytes(data)
    else:
        assert REPORT.read_bytes() == data, "named catalog inventory changed"
    print(result["groups"], sha256(data).hexdigest())
