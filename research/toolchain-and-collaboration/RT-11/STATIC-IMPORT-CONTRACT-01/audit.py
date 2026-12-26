"""Check the on-disk SPG, native receipts and ordered paired deliveries."""
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import sys

fixture = json.loads(Path(__file__).with_name("fixture.json").read_bytes())
phases = ["prime", "edit", "repeat", "replace", "unoptimized"]


def digest(data):
    return sha256(data).hexdigest()


def audit(d):
    assert d["base"] == "d1d19c4e8336fc9198ed859508c5dab35d874704" and "failure" not in d
    assert d["missing"] == dict(code="BuildFailed", message="missing C import archive librtprobe.a for linux-x86_64")
    a, b = d["authored"].values()
    assert a["caller"] != b["caller"] and a["interface"] == b["interface"]
    assert {k for k in a["ids"] if a["ids"][k] != b["ids"][k]} == {"required"}
    for version, s in d["authored"].items():
        c, p = s["consumer_tables"], s["provider_tables"]
        for role, table in [("consumer", c), ("provider", p)]:
            assert s[role]["snapshot_id"] == table["package"]["snapshot_id"]
            assert s[role]["version"] == table["package"]["selection"]["version"] == version
        assert c["manifest"]["dependencies"] == {"action_provider": version}
        ids = s["ids"]
        if "diagnostics" in d:
            rules = {x["contractHash"]: x["predicate"]["expression"] for x in s["rules"]["contract_rules"]}
            assert rules[ids["required"]] == fixture["versions"][version]["required"]
        assert p["functions"][0]["canonicalBody"] == fixture["providerBody"]["canonicalBody"]
        assert p["functions"][0]["implHash"] == ids["supply"]
        body = next(x for x in c["functions"] if x["implHash"] == s["caller"])
        assert body["canonicalBody"]["source"] == '{ return call("%s", "%s"); }' % (ids["supply"], ids["required"])
        assert {x["interfaceHash"]: x["implHash"] for x in c["bindings"]}[s["interface"]] == s["caller"]
        r = s["verified"]["report"]["report"]
        assert (r["status"], r["scalar_status"]) == ("PARTIALLY_VERIFIED", "VERIFIED")
        assert r["calls"] == [dict(caller_impl_hash=s["caller"], callee_impl_hash=ids["supply"],
                                   required_contract_hash=ids["required"])]
        assert r["primitive_boundaries"][0]["status"] == "ASSUMED"
        assert s["verified"]["cache_stats"]["verdicts"] == dict(hits=1, misses=2)
    rows = d["rows"]
    assert len(rows) == 10
    out = []
    for i, x in enumerate(rows):
        j = i // 2
        version = "2" if j else "1"
        s = d["authored"][version]
        assert (x["phase"], x["role"], x["coordinate"]) == (phases[j], ["warm", "fresh"][i % 2], version)
        assert x["request"] == fixture["build"] | dict(snapshot_id=s["consumer"]["snapshot_id"], optimize=j != 4)
        r = x["response"]
        assert r["snapshot_id"] == x["request"]["snapshot_id"] and r["target"] == "linux-x86_64"
        assert r["verification_status"] == "unchecked" and not x["proof"]
        assert not {"runtime_provider", "debug_artifact"} & r.keys()
        assert list(r["native_imports"].values()) == [dict(abi="linux-x86_64-sysv", library="rtprobe",
                                                          linkage="static_archive", symbol="transform")]
        assert x["probe"] == dict(exit=0, stdout="41\n", stderr="")
        assert x["second"] == ("8" if j < 3 else "16")
        assert set(x["files"]) == {"artifact", "header"}
        assert x["files"]["header"]["sha256"] == digest(x["header_text"].encode()) == rows[0]["files"]["header"]["sha256"]
        src, = x["sources"]
        assert digest(src["text"].encode()) == src["sha256"]
        assert all("llmlang_source_" + h in src["text"] for h in (s["caller"], s["ids"]["supply"]))
        assert src["sha256"] == rows[2 if j else 0]["sources"][0]["sha256"]
        assert x["archive"]["sha256"] == digest(bytes.fromhex(x["archive_hex"])) == rows[6 if j >= 3 else 0]["archive"]["sha256"]
        if i in (2, 4, 8):
            assert x["archive_ns"] is None
            assert all(x[k] == rows[i-2][k] for k in ("archive", "mtime"))
        else:
            assert x["archive_ns"] > 0
        stage, = [e for e in x["timing"] if e["category"] == "compiler"]
        assert stage["step"] == "rustc" and stage["status"] == "passed" and 0 < stage["elapsed_ns"] <= x["wall_ns"]
        out.append([phases[j], x["role"], *[round(t / 1e6, 2) for t in
                    (x["archive_ns"] or 0, stage["elapsed_ns"], x["wall_ns"])]])
    assert rows[0]["archive_hex"] != rows[6]["archive_hex"]
    assert rows[0]["sources"][0]["sha256"] != rows[2]["sources"][0]["sha256"]
    assert rows[2]["request"] == rows[6]["request"] and rows[2]["response"] == rows[6]["response"]
    elfs = [x["files"]["artifact"]["sha256"] for x in rows]
    assert len(set(elfs[:6])) == 1 and elfs[6] == elfs[7] != elfs[0]
    assert len(set(elfs[7:])) == 3
    if "diagnostics" in d:
        for phase in phases:
            v = d["diagnostics"][phase]
            offsets = {i+k for i, l, r in v["blocks"] for k, (u, w) in
                       enumerate(zip(bytes.fromhex(l), bytes.fromhex(r))) if u != w}
            assert len(offsets) == v["different"] and (bool(offsets) == (phase == "unoptimized"))
            if offsets:
                assert not any(0x1040 <= i < 0x12aa for i in offsets)
                for k in (0, 1):
                    assert any(rows[8+k]["sources"][0]["relative_path"].encode() in bytes.fromhex(block[1+k])
                               for block in v["blocks"])
                out.append(["different bytes", len(offsets)])
    return out


for filename in sys.argv[1:]:
    raw = json.load(gzip.open(filename))
    for line in audit(raw):
        print(*line)
    for change in (lambda x: x.pop(), lambda x: x.append(x[0]), lambda x: x[6].update(second="8"),
                   lambda x: x[2].update(request=x[0]["request"]),
                   lambda x: x[2]["timing"].extend(x[2]["timing"])):
        bad = deepcopy(raw)
        change(bad["rows"])
        try:
            audit(bad)
        except (AssertionError, ValueError):
            continue
        raise RuntimeError("accepted altered evidence")
    bad = deepcopy(raw)
    bad["authored"]["2"]["verified"]["report"]["report"]["scalar_status"] = "FAILED"
    try:
        audit(bad)
    except AssertionError:
        continue
    raise RuntimeError("accepted changed verdict")
