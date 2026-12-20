"""Check mixed recursive, foreign and actual proof artifacts in SQLite."""

from argparse import ArgumentParser
from base64 import b64decode, b64encode
from contextlib import closing
import ctypes
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import runpy
import sqlite3
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
BASELINE = "913e03e8319d1ef79e4f023215262eeb292a365b"
RT = "research/semantic-representation/RT-05"
MIXED = f"{RT}/MIXED-ARTIFACT-ARCHIVE-01/run.py"
RECURSIVE = f"{RT}/RECURSIVE-OPERATION-ENVELOPE-01/check.py"
GRAPH = "research/PROTOTYPES/DEPENDENCY-GRAPH-01/src"
STATES = {
    "baseline": ("base", False, 2, "measured"),
    "rename": ("base", True, 2, "measured"),
    "recursive": ("tuned", False, 2, "measured"),
    "foreign": ("base", False, 3, "measured"),
    "proof": ("base", False, 2, "renamedTheorem"),
}
CASES = tuple(product(range(4), (0, 1, 3, 4)))


def digest(data):
    """Identify exact file, model or proof bytes."""
    return sha256(data).hexdigest()


def run(directory, command, data=None, env=None):
    """Invoke an exact offline compiler or checker."""
    result = subprocess.run(command, cwd=directory, input=data, env=env,
                            capture_output=True, check=True, timeout=60)
    if result.stderr:
        raise ValueError(result.stderr.decode())
    return result.stdout


def expected(revision, shift):
    """Predict arithmetic and trace separately from the decoded native route."""
    values = []
    for fuel, value in CASES:
        amount = 2 if fuel % 2 and revision == "tuned" else 1
        trace = "".join("AB"[index % 2] for index in range(fuel + 1))
        values.append(((value + amount) % 5 + shift, trace))
    return values


def proof_source(revision, shift, theorem):
    """Build one finite claim about the abstract model of the pinned fixture."""
    outputs = ", ".join(str(value) for value, _ in expected(revision, shift))
    odd_step = 2 if revision == "tuned" else 1
    cases = ", ".join(f"({fuel}, {word})" for fuel, word in CASES)
    return f"""namespace MixedArchive

def model (fuel word : Nat) : Nat :=
  (word + (if fuel % 2 = 0 then 1 else {odd_step})) % 5 + {shift}

def inputs : List (Nat × Nat) := [{cases}]

theorem {theorem} : inputs.map (fun (fuel, word) => model fuel word) = [{outputs}] := by decide

#print axioms {theorem}

end MixedArchive
""".encode()


def check_proof(proof, lean_bin, directory):
    """Check an exported term independently under an empty axiom allowlist."""
    result = run(directory, [lean_bin / "nanoda_bin", "config.json"], proof)
    assert b"with no typechecker errors" in result


def export_proof(lean_bin, directory, revision, shift, theorem):
    """Build and export the exact finite Lean statement before archive admission."""
    source = proof_source(revision, shift, theorem)
    (directory / "Observation.lean").write_bytes(source)
    env = os.environ | {"LEAN_PATH": str(directory), "PATH": f"{lean_bin}:{os.environ['PATH']}", "LC_ALL": "C"}
    result = run(directory, [lean_bin / "lean", "-DwarningAsError=true", "-o",
                             "Observation.olean", "Observation.lean"], env=env)
    assert b"does not depend on any axioms" in result
    term = run(directory, [lean_bin / "leanexport", "Observation", "--", f"MixedArchive.{theorem}"], env=env)
    check_proof(term, lean_bin, directory)
    return source, term


def compiled_foreign(compiler, directory, shift):
    """Build the real public C symbol used by the fixture."""
    output = directory / f"foreign-{shift}.so"
    run(directory, [compiler, "-std=c17", "-Wall", "-Wextra", "-Werror", "-O2",
                    "-shared", "-fPIC", "-Wl,--build-id=none", f"-DINCREMENT={shift}",
                    HERE / "foreign.c", "-o", output])
    return output.read_bytes()


def build_rows(mixed, candidate, native, source, proof, revision, renamed, theorem):
    """Address the graph and bind it to exact native and independently checkable proof bytes."""
    store = candidate["ContentStore"]()
    Dependency = candidate["Dependency"]
    kind = "rt05-envelope-profile-v1"
    profile = store.put(kind, {"arithmetic": "wrap-five"})
    operation = candidate["operation"](store, profile)
    contract = candidate["relation"](store, operation, "public_contract")
    refs = candidate["provider"](store, "keyed", profile, contract, revision, renamed)
    native_hash = digest(native)
    foreign = store.put("rt05-foreign-binary-v1", {"sha256": native_hash, "symbol": "archived_shift"})
    combined = store.put("rt05-mixed-observation-v1", {},
                         [Dependency("requires", refs["caller"], "recursive"),
                          Dependency("requires", foreign, "foreign")])
    row = mixed["row"]
    rows = {}
    for key in sorted(store.hashes()):
        value = store.get(key)
        rows[f"graph/{key}"] = row("graph", {"kind": value.kind, "payload": value.payload,
                                            "dependencies": [dep.record() for dep in value.dependencies]})
    rows["selection"] = row("selection", {"root": combined})
    rows["artifact/foreign"] = row("foreign", {"sha256": native_hash, "binary": b64encode(native).decode()})
    rows["artifact/proof"] = row("proof", {"scope": combined, "source_sha256": digest(source),
                                         "theorem": theorem, "proof_sha256": digest(proof),
                                         "binary": b64encode(proof).decode()})
    return rows


def reconstruct(candidate, rows):
    """Read values through the maintained content-store admission with exact dependencies."""
    store = candidate["ContentStore"]()
    Dependency = candidate["Dependency"]
    todo = {key.removeprefix("graph/"): row["value"] for key, row in rows.items() if row["kind"] == "graph"}
    while todo:
        ready = [key for key, record in todo.items()
                 if all(dep["target_hash"] in store for dep in record["dependencies"])]
        assert ready, "missing dependency or a cycle in physical addresses"
        for key in ready:
            record = todo.pop(key)
            actual = store.put(record["kind"], record["payload"],
                               tuple(Dependency(**dep) for dep in record["dependencies"]))
            assert actual == key
    return store


def admit_proof(row, request, lean_bin, work):
    """Require exact proof scope and root bytes before independent term checking."""
    proof = b64decode(row["binary"], validate=True)
    for field in ("scope", "source_sha256", "theorem", "proof_sha256"):
        if row[field] != request[field]:
            raise ValueError(f"wrong {field}")
    if digest(proof) != row["proof_sha256"]:
        raise ValueError("changed proof bytes")
    check_proof(proof, lean_bin, work)


def observe(candidate, rows, request, lean_bin, work):
    """Compare one decoded archive through its actual addressed and foreign routes."""
    store = reconstruct(candidate, rows)
    combined = rows["selection"]["value"]["root"]
    roles = {dep.role: dep.target_hash for dep in store.get(combined).dependencies}
    member = candidate["explicit"](store, roles["recursive"])
    foreign = store.get(roles["foreign"]).payload
    recorded = rows["artifact/foreign"]["value"]
    artifact = b64decode(recorded["binary"], validate=True)
    assert digest(artifact) == recorded["sha256"] == foreign["sha256"]
    library = work / f"{foreign['sha256']}.so"
    if library.exists():
        assert library.read_bytes() == artifact
    else:
        library.write_bytes(artifact)
    provider = getattr(ctypes.CDLL(str(library)), foreign["symbol"])
    provider.argtypes, provider.restype = [ctypes.c_int32], ctypes.c_int32
    result = []
    for fuel, word in CASES:
        value, trace = candidate["run_member"](store, member, fuel, word)
        result.append((provider(value), trace))
    assert request["scope"] == combined
    admit_proof(rows["artifact/proof"]["value"], request, lean_bin, work)
    return result


def save(db, label, archive):
    """Write the immutable blocks and publish one exact root transactionally."""
    with db:
        db.executemany("INSERT OR IGNORE INTO blocks VALUES (?, ?)", archive.blocks.items())
        db.execute("INSERT INTO roots VALUES (?, ?)", (label, archive.root))


def reload(mixed, path, label):
    """Reopen the physical cache, read its exact root and validate all accessed blocks."""
    with closing(sqlite3.connect(f"{path.as_uri()}?mode=ro", uri=True)) as db:
        root, = db.execute("SELECT root FROM roots WHERE label = ?", (label,)).fetchone()
        blocks = dict(db.execute("SELECT digest, data FROM blocks"))
    return mixed["unpack"](mixed["Archive"](root, blocks))


def storage(path):
    """Measure exact SQLite page bytes and filesystem allocation separately."""
    with closing(sqlite3.connect(f"{path.as_uri()}?mode=ro", uri=True)) as db:
        pages, = db.execute("PRAGMA page_count").fetchone()
        page_bytes, = db.execute("PRAGMA page_size").fetchone()
    size = path.stat()
    assert pages * page_bytes == size.st_size
    return {"pages": pages, "page_bytes": page_bytes, "file_bytes": size.st_size,
            "allocated_bytes": size.st_blocks * 512}


def physical(mixed, layout, label, baseline, edited, directory):
    """Write a fresh repository, measure base plus edit, and re-read both roots."""
    path = directory / f"{layout}-{label}.sqlite"
    with closing(sqlite3.connect(path)) as db:
        db.executescript("CREATE TABLE blocks(digest TEXT PRIMARY KEY, data BLOB);"
                         "CREATE TABLE roots(label TEXT PRIMARY KEY, root TEXT REFERENCES blocks(digest));")
        save(db, "baseline", baseline)
    before = storage(path)
    with closing(sqlite3.connect(path)) as db:
        save(db, "edit", edited)
    after = storage(path)
    reloaded = reload(mixed, path, "edit")
    assert reload(mixed, path, "baseline") == mixed["unpack"](baseline)
    return reloaded, {
        "before": before, "after": after,
        "logical_new_address_bytes": sum(len(data) for key, data in edited.blocks.items()
                                         if key not in baseline.blocks),
        "total_encoded_bytes": sum(map(len, edited.blocks.values())),
        "physical_objects": len(edited.blocks),
    }


def load_candidates(checkout):
    """Bind the production-independent archive and decoder prototypes to the baseline."""
    changed = subprocess.check_output(["git", "-C", checkout, "diff", "--name-only", BASELINE, "--",
                                       MIXED, RECURSIVE, GRAPH])
    assert not changed
    mixed = runpy.run_path(checkout / MIXED)
    candidate = runpy.run_path(checkout / RECURSIVE)
    return mixed, candidate


def main():
    """Build all variants, replay every storage layout and check the stale evidence controls."""
    parser = ArgumentParser(description=__doc__)
    for field in ("checkout", "compiler", "lean_bin"):
        parser.add_argument(field, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    mixed, candidate = load_candidates(args.checkout)
    tool_paths = [args.compiler, *(args.lean_bin / name for name in ("lean", "leanexport", "nanoda_bin"))]
    fingerprints = {path.name: digest(path.read_bytes()) for path in tool_paths}
    receipt = {"baseline": BASELINE, "tool_sha256": fingerprints, "states": {}, "layouts": {},
               "source_sha256": {name: digest((args.checkout / name).read_bytes()) for name in (MIXED, RECURSIVE)}}
    with TemporaryDirectory(prefix="llmlang-mixed-archive-") as temp:
        work = Path(temp)
        config = {"use_stdin": True, "unpermitted_axiom_hard_error": True, "permitted_axioms": [],
                  "nat_extension": True, "string_extension": True, "print_success_message": True}
        (work / "config.json").write_text(json.dumps(config))
        natives = {shift: compiled_foreign(args.compiler, work, shift) for shift in (2, 3)}
        variants = {}
        for label, (revision, renamed, shift, theorem) in STATES.items():
            source, proof = export_proof(args.lean_bin, work, revision, shift, theorem)
            rows = build_rows(mixed, candidate, natives[shift], source, proof, revision, renamed, theorem)
            variants[label] = rows
            request = {field: value for field, value in rows["artifact/proof"]["value"].items() if field != "binary"}
            receipt["states"][label] = request | {"native_bytes": len(natives[shift]), "proof_bytes": len(proof)}
        assert variants["rename"] == variants["baseline"]
        assert variants["proof"]["selection"] == variants["baseline"]["selection"]
        assert variants["proof"]["artifact/proof"] != variants["baseline"]["artifact/proof"]
        assert all(variants[label]["selection"] != variants["baseline"]["selection"]
                   for label in ("recursive", "foreign"))
        for layout in mixed["LAYOUTS"]:
            baseline = mixed["pack"](variants["baseline"], layout)
            receipt["layouts"][layout] = {}
            for label, rows in variants.items():
                archive = mixed["pack"](rows, layout)
                restored, costs = physical(mixed, layout, label, baseline, archive, work)
                assert restored == rows
                revision, _, shift, _ = STATES[label]
                outcomes = observe(candidate, restored, receipt["states"][label], args.lean_bin, work)
                assert outcomes == expected(revision, shift)
                receipt["layouts"][layout][label] = costs | {"oracle_cases": len(outcomes)}
        old = variants["baseline"]["artifact/proof"]["value"]
        check_proof(b64decode(old["binary"], validate=True), args.lean_bin, work)
        refusals = {}
        for label in ("recursive", "foreign"):
            request = receipt["states"][label]
            for relabel in (False, True):
                offered = old | {key: request[key] for key in ("scope", "source_sha256")} if relabel else old
                wrong = mixed["pack"](variants[label] | {"artifact/proof": mixed["row"]("proof", offered)}, "by-record")
                restored = mixed["unpack"](wrong)["artifact/proof"]["value"]
                try:
                    admit_proof(restored, request, args.lean_bin, work)
                except ValueError as error:
                    assert str(error) == ("wrong proof_sha256" if relabel else "wrong scope")
                    refusals[f"{label}-{int(relabel)}"] = str(error)
                else:
                    raise AssertionError("admitted an older proof for a changed operation")
        receipt["refusals"] = refusals
    print(json.dumps(receipt, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
