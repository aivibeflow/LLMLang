"""Check production Boolean subterm traces against independent bit sets."""
import base64
import functools
import hashlib
import json
import operator
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server"))
import boolean_evidence as client

PKG = ROOT / "draft/packages/stdlib"
SRC = ROOT / "draft/src/server"
ARCHIVE = HERE.parents[1] / "RT-33/BOOL-WIRE-REFINEMENT-01/service.json"


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def read(path):
    return json.loads(path.read_bytes(), object_pairs_hook=client.unique)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def subjects():
    archive = read(ARCHIVE)["subjects"]
    runs = read(PKG / "verification_runs.json")
    obligations = read(PKG / "verification_obligations.json")
    functions = read(PKG / "functions.json")
    roster = [r["runId"] for r in runs if r.get("certificate", {}).get("format") == client.PROOF]
    require(roster and sorted(roster) == sorted(v["run_id"] for v in archive.values()), "roster")
    for name, item in archive.items():
        run, = [r for r in runs if r["runId"] == item["run_id"]]
        obligation, = [o for o in obligations if o["obligationHash"] == run["obligationHash"]]
        body, = [f for f in functions if f["implHash"] == obligation["callerImplHash"]]
        require(run["status"] == "VERIFIED" and obligation["kind"] == "body_conformance"
                and run["obligationHash"] == item["obligation_hash"]
                and obligation["verificationContextHash"] == item["verification_context_hash"]
                and body["implHash"] == item["implementation"], "subject")
        cert = run["certificate"]
        data = base64.b64decode(cert["payload"], validate=True)
        require(cert["format"] == client.PROOF and data == bytes(item["payload"])
                and base64.b64encode(data).decode() == cert["payload"], "certificate")
        wire = item["wire"]
        key = key_for(item, wire)
        require(data[:64] == key.encode(), "wrong query")
        yield name, item, data, dict(
            run=run, obligation=obligation, body_sha256=digest(body["canonicalBody"].encode()),
            manifest=item["manifest"], wire=wire, key=key, external_assumptions=[],
            payload_sha256=digest(data))


def key_for(item, wire):
    m = item["manifest"]
    return digest(json.dumps([client.PROOF, m["language_version"],
                              m["language_component_registry_digest"], wire],
                             separators=(",", ":")).encode())


def reference(wire, key, data):
    """Bit r denotes membership of valuation r in the term's truth set."""
    try:
        q = client.parse(wire)
    except (client.Unsupported, client.Limit):
        return ["unsupported"]
    n = 2 ** len(q.names)
    universe = (1 << n) - 1
    atoms = {name: (f"v{i}", sum(1 << r for r in range(n) if (r // (2 ** i)) % 2))
             for i, name in enumerate(q.names)}
    atoms.update({"true": ("true", universe), "false": ("false", 0)})
    trace = []

    def walk(t):
        if isinstance(t, str):
            label, mask = atoms[t]
        else:
            label = t[0]
            args = [walk(c) for c in t[1:]]
            if label in ("and", "or"):
                mask = functools.reduce(operator.and_ if label == "and" else operator.or_, args)
                label += "/" + str(len(args))
            elif label == "not":
                mask = universe ^ args[0]
            elif label == "=":
                mask = universe ^ (args[0] ^ args[1])
            elif label == "=>":
                mask = (universe ^ args[0]) | args[1]
            else:
                raise ValueError("unsupported operator")
        trace.append(label + " " + format(mask, f"0{n}b")[::-1])
        return mask

    columns = []
    for term in q.assertions:
        columns.append(walk(term))
        trace.append("assert")
    valid = (len(data) == 64 + n and data[:64] == key.encode()
             and all(i < len(columns) and not columns[i] & (1 << r)
                     for r, i in enumerate(data[64:])))
    return [f"{n} {str(valid).lower()}", *trace]


def compile_probe(tmp, mutation=None):
    src = (SRC / "boolean_certificates.rs").read_text()
    start = src.index("const MAX_VARIABLES:")
    end = src.index("pub(super) fn replay_rows")
    src = "use std::collections::BTreeMap;\n" + src[start:end]
    if mutation:
        old, new = mutation
        require(src.count(old) == 1, "source drift")
        src = src.replace(old, new)
    (tmp / "boolean_rows.rs").write_bytes((SRC / "boolean_rows.rs").read_bytes())
    path = tmp / "main.rs"
    path.write_text(src + (HERE / "probe.rs").read_text())
    exe = tmp / "probe"
    subprocess.run(["rustc", "--edition=2021", "-Adead_code", str(path), "-o", str(exe)],
                   check=True, timeout=60)
    return exe


def observe(exe, wire, key, data):
    return subprocess.run([str(exe), key, data.hex()], input=wire.encode(),
                          stdout=subprocess.PIPE, check=True, timeout=5).stdout.decode().splitlines()


def check(tmp, records):
    exe = compile_probe(tmp)
    for name, item, data, binding in records:
        wire = item["wire"]
        wrong = bytearray(data)
        wrong[-1] = 255
        for case, text, payload in [
            ("original", wire, data), ("missing-close", wire.rstrip()[:-1], data),
            ("arity", wire.replace("(not ", "(not true ", 1), data),
            ("unknown", wire + "(assert (xor true false))", data),
            ("index", wire, wrong), ("truncated", wire, data[:-1]),
            ("stale", wire + " ", data)]:
            key = key_for(item, text)
            expected = reference(text, key, payload)
            actual = observe(exe, text, key, payload)
            require(actual == expected, (name, case, actual, expected))
            if case in ("missing-close", "arity", "unknown"):
                require(actual == ["unsupported"], case)
            else:
                require(actual[0].endswith(" true" if case == "original" else " false"), case)
            print(json.dumps([name, case, actual]))
    # The real zip obligation masks both changes at the assertion root.
    _, item, data, binding = next(r for r in records if r[0] == "zip")
    for fault, old, new in [
        ("decoder", "*symbols.get(name)?", "(*symbols.get(name)?).min(0)"),
        ("evaluator", "1 << index", "1 << (*index).min(0)")]:
        exe = compile_probe(tmp, (old, new))
        actual = observe(exe, item["wire"], binding["key"], data)
        expected = reference(item["wire"], binding["key"], data)
        require(actual[0] == expected[0] == "4 true" and actual[-2:] == expected[-2:], fault)
        changes = [(a, b) for a, b in zip(actual, expected, strict=True) if a != b]
        require(changes == [("v0 0101" if fault == "decoder" else "v1 0101", "v1 0011")],
                (fault, changes))
        print(json.dumps([fault, actual]))


if __name__ == "__main__":
    records = list(subjects())
    manifest = {name: b for name, _, _, b in records}
    if sys.argv[1:] == ["--describe"]:
        print(json.dumps(manifest, indent=2, sort_keys=True))
    else:
        require(not sys.argv[1:] and manifest == read(HERE / "manifest.json"), "input drift")
        with tempfile.TemporaryDirectory() as d:
            check(Path(d), records)
