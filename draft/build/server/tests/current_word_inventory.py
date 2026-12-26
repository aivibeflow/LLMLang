"""ADR-080 wave 11 wire audit. Use --rows for exact per-occurrence pins."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import re

from bootstrap_current_unified_boundary_e2e import archived_function_rows
from bootstrap_spg_framing_e2e import MAGIC, frames, independent_decoder, projected_index
from labeled_named_catalog_e2e import DRAFT, WAVE
from labeled_named_roster import roster
from named_catalog_inventory import fields, table
from unified_size_spelling_e2e import digest
from check_unified_vectors import field, integer


def inventory(verbose):
    decode = independent_decoder()
    counts = Counter()
    products, dependencies, literals, composites = set(), set(), set(), set()
    for path, expected in sorted(WAVE["unified"].items()):
        root = DRAFT / path
        # Check every index, including empty tables. Offsets are in compressed dumps.
        dumps = list(root.glob("*.dump"))
        assert len(dumps) == 17
        for p in dumps:
            data = p.read_bytes()
            assert data.startswith(MAGIC)
            blocks = frames(data)
            index = projected_index(blocks)
            projected = b"".join(field(1, field(1, bytes.fromhex(h)) + integer(2, offset))
                                 for h, offset in sorted(index.items()))
            assert p.with_suffix(".index.pb").read_bytes() == projected, p
            counts["indexes"] += 1
            if p.stem not in ("functions", "function_signatures"):
                for block in blocks:
                    assert not re.search(rb"(?i)\b[iu](size|word)\b", decode(MAGIC + block)), p
        manifest = (root / "manifest.pb").read_bytes()
        assert not re.search(rb"(?i)\b[iu](size|word)\b", manifest)
        versions, = table(root, "versions", decode)
        version = fields(versions, (1, 2))[0].decode()
        products.add((root.name, version))
        imports = {}
        for raw in table(root, "imports", decode):
            tags = (1, 2) if root.name == "darwin_io" else (1, 2, 3)
            name, kind, *pin = [x.decode() for x in fields(raw, tags)]
            imports[name + ":" + kind] = pin[0] if pin else None
            if pin:
                dependencies.add((name, pin[0]))
        # Recompute every SignatureHash and ImplHash from actual wire fields.
        _, language, registry = fields(manifest, (1, 2, 3))
        prefix = b"llmlang-function-signature/v2\0" + language + b"\0sha256:" + registry + b"\0"
        records = archived_function_rows(root)
        assert len(records) == expected["rows"]
        counts["functions"] += len(records)
        signatures = {}
        for raw in table(root, "function_signatures", decode):
            key, text = [x.decode() for x in fields(raw, (1, 2))]
            assert sha256(prefix + text.encode()).hexdigest() == key
            signatures[key] = text
            assert set(re.findall(r"(?i)\b[iu](?:size|word)\b", text)) <= {"USize"}, text
            counts["signatures"] += 1
            counts["size_signatures"] += "USize" in text
        interfaces = {}
        for raw in table(root, "interfaces", decode):
            key, name, contract, sig = [x.decode() for x in fields(raw, (2, 3, 4, 5))]
            assert sig in signatures
            interfaces[key] = (name, contract, sig)
            counts["size_interfaces"] += "USize" in signatures[sig]
        bindings = {}
        for raw in table(root, "bindings", decode):
            owner, interface, pin, arch, system = [x.decode() for x in fields(raw, (2, 3, 4, 6, 7))]
            assert owner == version and pin in records
            name, contract, sig = interfaces[interface]
            bindings.setdefault(pin, []).append((interface, name, contract, sig, arch, system))
            counts["bindings"] += 1
            counts["size_bindings"] += "USize" in signatures[sig]
        if verbose:
            prototypes = {k: text for k, text in signatures.items() if "USize" in text}
            print(json.dumps(dict(path=path, version=version, imports=imports, manifest=manifest.hex(),
                signatures=prototypes, interfaces={k: v for k, v in interfaces.items() if v[2] in prototypes}),
                sort_keys=True))
        for raw in table(root, "functions", decode):
            pin = fields(raw, (1, 2, 4, 5, 6, 7, 8))[0].decode()
            sig, body, contract, arch, system, text = records[pin]
            identity = dict(function_signature_hash=sig, body_hash=body, provided_contract_hash=contract)
            if arch or system:
                identity.update(arch=arch, os=system)
            assert digest("llmlang-implementation/v2", identity) == pin
            signature = signatures[sig]
            assert all(b[3] == sig for b in bindings.get(pin, []))
            counts["size_prototypes"] += "USize" in signature
            counts["size_text"] += "USize" in text
            # Token-level check in named_print_tests::corpus separates byte
            # literals from source identifiers. The wire also carries call types.
            retained = None
            if b"Usize" in raw or b"ISize" in raw:
                if "Usize" in text or "ISize" in text:
                    assert root.name == "bootstrap_rust_compiller"
                    retained = "compiler protocol bytes"
                    literals.add(pin)
                    counts["compiler_literal_rows"] += 1
                else:
                    assert root.name == "stdlib" and b"Option<Usize>" in raw
                    retained = "v1 Option<Usize> descriptor"
                    composites.add(pin)
                    counts["composite_rows"] += 1
            if verbose:
                print(json.dumps(dict(path=path, version=version, imports=imports, signature=signature,
                    signature_hash=sig, impl_hash=pin, body_hash=body, contract=contract, arch=arch, os=system,
                    text_sha256=sha256(text.encode()).hexdigest(), retained=retained,
                    bindings=bindings.get(pin, [])), sort_keys=True))
    assert dependencies <= products
    counts.update(products=len(products), provider_pins=len(dependencies),
                  compiler_literal_ids=len(literals), composite_ids=len(composites))
    # The separately selected labeled API retains its own spelling. Link
    # comparison targets by the checked roster, never by a text substitution.
    for row in roster():
        counts["labeled"] += 1
        signature = "Usize" in row["signature"]
        source = "Usize" in str(row["source"])
        counts["labeled_old_signature"] += signature
        counts["labeled_old_source"] += source
        if signature or source:
            assert row["role"] == "bound"
            counts["labeled_old_union"] += 1
            counts["with_comparison"] += bool(row["targets"])
            counts["comparison_occurrences"] += len(row["targets"])
            if verbose:
                print(json.dumps(row, sort_keys=True))
    assert counts["functions"] == 625 and counts["labeled"] == 602
    assert counts["size_signatures"] == 81 and counts["size_bindings"] == 63
    assert counts["compiler_literal_rows"] == 16 and counts["composite_rows"] == 5
    return dict(sorted(counts.items()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rows", action="store_true")
    args = parser.parse_args()
    print(json.dumps(inventory(args.rows)))
