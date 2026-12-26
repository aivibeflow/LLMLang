"""Independent Wave14 unified generic declaration, obligation and named-reference inventory."""

from pathlib import Path
from collections import Counter
from hashlib import sha256
import json

from bootstrap_current_unified_boundary_e2e import MAGIC, frames, independent_decoder, varint
from labeled_named_roster import DRAFT, WAVE, profiles, records


def fields(buf):
    offset = 0
    while offset < len(buf):
        tag, offset = varint(buf, offset)
        assert tag & 7 == 2
        size, offset = varint(buf, offset)
        assert offset + size <= len(buf)
        yield tag >> 3, buf[offset : offset + size]
        offset += size


def scan():
    inventory = list(profiles())
    assert len(inventory) == 625
    declarations = [r for r in inventory if r["signature"].startswith("<")]
    pins = {r["impl"] for r in declarations}
    names = {name for r in declarations for name in r["names"]}
    assert (len(declarations), len(pins), len(names)) == (80, 19, 18)

    def digest(value):
        return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()

    report = dict(declarations=digest(sorted(declarations, key=lambda r: (r["path"], r["impl"]))), calls={})
    report["implementations"] = {}
    for item in declarations:
        shape = {key: item[key] for key in ("signature", "scope", "contract", "body", "names")}
        assert report["implementations"].setdefault(item["impl"], shape) == shape
    provider = {}
    report["profiles"] = {}
    for p in sorted({r["path"] for r in declarations}):
        signatures = dict(records(DRAFT / p, "function_signatures", (1, 2)))
        interfaces = {
            api: (name, contract, sig)
            for api, name, contract, sig in records(DRAFT / p, "interfaces", (2, 3, 4, 5))
        }
        selected = []
        revisions = {r["version"] for r in declarations if r["path"] == p}
        (version_hash,) = revisions
        for version, api, pin, arch, os in records(DRAFT / p, "bindings", (2, 3, 4, 6, 7)):
            if pin in pins:
                name, contract, sig = interfaces[api]
                descriptor = report["implementations"][pin]
                assert version == version_hash and descriptor["signature"] == signatures[sig]
                assert name in descriptor["names"]
                assert descriptor["contract"] == contract
                selected.append([name, arch, os, pin])
                provider[version, api, pin] = (name, contract, sig)
        report["profiles"][p] = dict(
            version=version_hash, bindings=digest(sorted(selected)), count=len(selected)
        )
    decode = independent_decoder()

    def rows(path, table):
        for frame in frames((DRAFT / path / (table + ".dump")).read_bytes()):
            yield dict(fields(decode(MAGIC + frame)))

    for path in WAVE["unified"]:

        imports = {r[1].decode(): r[3].decode() for r in rows(path, "imports") if r[2] == b"native_package"}
        hits = []
        for row in rows(path, "functions"):
            if 8 not in row:
                continue
            named = row[8]
            assert named[:2] == b"\x08\x01"
            for tag, raw in fields(named[2:]):
                if tag == 8:
                    item = dict(fields(raw))
                    if 2 not in item:
                        continue
                    raw = item[2]
                elif tag not in (4, 5, 6):
                    continue
                ref = dict(fields(raw))
                if ref[2].decode() in names:
                    slot, name, api, contract, sig = (ref[i].decode() for i in range(1, 6))
                    candidates = [
                        pin
                        for version, key, pin in provider
                        if version == imports[slot]
                        and key == api
                        and provider[version, key, pin] == (name, contract, sig)
                    ]
                    assert len(candidates) == 1, (path, name, candidates)
                    hits.append((row[1].decode(), name, candidates[0], api, contract, sig, imports[slot]))
        edges = []
        for r in rows(path, "verification_obligations"):
            if r.get(5, b"").decode() in pins:
                caller, pin, contract, context = [r[i].decode() for i in (4, 5, 8, 9)]
                assert any(
                    version == imports["stdlib"] and key == pin and value[1] == contract
                    for (version, _, key), value in provider.items()
                )
                edges.append((caller, pin, context))
        if hits or edges:
            if path.startswith("examples/"):
                assert Counter((r[0], r[2]) for r in hits) == Counter((a, b) for a, b, _ in edges)
            report["calls"][path] = dict(
                callers=len({r[0] for r in hits}),
                references=len(hits),
                by_name=Counter(r[1] for r in hits),
                compatibility=len(edges),
                inputs=digest([sorted(hits), sorted(edges)]),
            )
    return report


if __name__ == "__main__":
    report = scan()
    ledger = Path(__file__).with_name("fixtures") / "current_generic_selection.json"
    assert report == json.loads(ledger.read_bytes()), report
    print(
        "80 declaration occurrences, 19 implementations,",
        sum(row["references"] for row in report["calls"].values()),
        "generic references",
    )
