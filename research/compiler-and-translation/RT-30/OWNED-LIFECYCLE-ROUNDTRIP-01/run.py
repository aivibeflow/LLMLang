"""Check two bounded lifecycle import/export loops through an ordinary LLMLang build."""

import argparse
from collections import Counter
import ctypes
from hashlib import file_digest, sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from translate import emit, import_llmlang, import_source


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROVIDER_SOURCE = HERE.parent / "SHARED-OWNERSHIP-RUNTIME-01"
PLAN = json.loads((HERE / "criteria.json").read_text())
SERVER = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
PROVIDER_PINS = {"runtime.c": "3bc1c41f90f36b904040fb97022b9afcdb94917765da244305ee48013be5675a",
                 "runtime.h": "ec2079c3224cab5ab03da8c27f8362824f6570de42b17332a091738c76a0adca"}
ABI = "linux-x86_64-sysv"
CTYPE = ctypes.c_uint32
FILES = ("criteria.json", "translate.py", "run.py", "lease.c.in", "lease.rs.in", "lease.body.json",
         "original.c", "original.rs", "observer.c", "bridge.c", "measure.c")

sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import binding, declaration, make_archive
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


def identity(path):
    """Record exact tool or artifact identity."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def execute(*argv, directory=None, succeeds=True):
    """Bound all tool launches and keep their diagnostics available."""
    env = {key: value for key, value in os.environ.items() if not key.startswith("LD_")}
    env.update(LC_ALL="C", TZ="UTC")
    result = subprocess.run(argv, cwd=directory, env=env, capture_output=True, text=True, timeout=45)
    assert not succeeds or result.returncode == 0, (result.args, result.stdout, result.stderr)
    return result


def auth_source(language, text, receipt):
    """Require both exact source identity and the independently reconstructed provenance."""
    _, observed = import_source(language, text)
    assert observed == receipt and sha256(text.encode()).hexdigest() == receipt["source_sha256"]


def author(client, package, archive, term):
    """Emit the admitted term into normal LLMLang C-import and C-shared entry points."""
    workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    provider = declaration("provider", "bridge_apply", archive)
    provider["signature"] = "(operation: U32, actor: U32, peer: U32, handle: U32, payload: U32) -> U32"
    provider["c_import"].pop("signature")
    text = emit("body", package, term)
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, package, [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        provider, *binding("provider", target=True),
        {"op": "put_function", "id": "transaction",
         "signature": "(owner: U32, peer: U32, payload: U32, mode: U32) -> U32",
         "canonical_body": text, "provided_contract": local("plain"), "arch": "x86_64", "os": "linux"},
        *binding("transaction", target=True, exported=True),
    ]))
    snapshot = client.call("commit_workspace", scope(edited))
    imported = client.call("import_package", {"path": snapshot["package_path"]})
    assert imported["snapshot_id"] == snapshot["snapshot_id"]
    output = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                          "artifact_kind": "c_shared", "optimize": True})
    assert output["verification_status"] == "unchecked"
    assert any(row["symbol"] == "bridge_apply" for row in output["native_imports"].values()), output
    package_path = Path(snapshot["package_path"])
    functions = json.loads((package_path / "functions.json").read_text())
    stored, = [row for row in functions if "source" in row["canonicalBody"]]
    admitted, receipt = import_llmlang(stored["canonicalBody"]["source"], package, snapshot["snapshot_id"])
    assert admitted == term
    proof = receipt | {"tables": {name: identity(package_path / name)
                                 for name in ("functions.json", "exports.json", "bindings.json")},
                       "implementation": stored["implHash"], "signature": stored["functionSignatureHash"],
                       "authored_body_sha256": sha256(text.encode()).hexdigest()}
    return Path(output["artifact"]), "llmlang_c_transaction", admitted, proof


def native(args, work, language, stem, text, entry):
    """Compile the exact admitted source in its own native frontend."""
    source = work / f"{stem}.{language}"
    source.write_text(text)
    library = work / f"lib{stem}.so"
    if language == "c":
        execute(args.cc, "-std=c17", "-O2", "-Wall", "-Wextra", "-Werror", "-shared", "-fPIC",
                "-Wl,--no-undefined", source.name, "-L.", "-lowned", "-o", library.name, directory=work)
    else:
        execute(args.rustc, "--edition=2021", f"--crate-name={stem}", "--crate-type=cdylib",
                "-Copt-level=2", "-Cstrip=debuginfo", "-L", "native=.", source.name,
                "-o", library.name, directory=work)
    needed = execute(args.readelf, "-dW", library).stdout
    assert "Shared library: [libowned.so]" in needed, needed
    return library, entry


def packed(status, generation=0, byte=0):
    """Encode one provider observation."""
    return (status << 24) | (generation << 8) | byte


class Model:
    """Independent single-slot ownership model used to compute all observable events."""

    def __init__(self, busy):
        self.generation = int(busy)
        self.live = (2, 91) if busy else None
        self.events = []

    def snapshot(self):
        return packed(self.live[0] + 1, self.generation, self.live[1]) if self.live else packed(0, self.generation)

    def observe(self, action, owner, peer, handle, value):
        if owner not in range(4) or (action == 1 and peer not in range(4)) or (action == 0 and value >= 256):
            result = packed(1)
        elif action == 0:
            if self.live:
                result = packed(2)
            else:
                self.generation += 1
                self.live = owner, value
                result = packed(0, self.generation, value)
        elif self.live is None or handle != self.generation:
            result = packed(3)
        elif owner != self.live[0]:
            result = packed(4)
        elif action == 3:
            self.live = None
            result = packed(0, self.generation)
        else:
            if action == 1:
                self.live = peer, self.live[1]
            result = packed(0, self.generation, self.live[1])
        self.events.append([action, owner, peer, handle, value, result, self.snapshot()])
        return result


def oracle(term, request):
    """Derive the transaction outcome and every ordered provider observation."""
    owner, peer, payload, mode, busy = request
    model = Model(busy)
    if mode not in (0, term.former_owner_mode):
        return [6, model.snapshot(), []]
    created = model.observe(0, owner, 0, 0, payload)
    if created >> 24:
        return [created >> 24, model.snapshot(), model.events]
    generation = model.generation
    moved = model.observe(1, owner, peer, generation, 0)
    if moved >> 24:
        cleanup = model.observe(3, owner, 0, generation, 0)
        return [(moved >> 24) | ((cleanup >> 24) << 8), model.snapshot(), model.events]
    read = model.observe(2, owner if mode else peer, 0, generation, 0)
    released = model.observe(3, peer, 0, generation, 0)
    result = (read >> 24) | ((released >> 24) << 8) | ((read & 255) << 16)
    return [result, model.snapshot(), model.events]


def symbol(library, name, arity, result=CTYPE):
    """Bind only the declared fixed-width experiment ABI."""
    fn = getattr(library, name)
    fn.argtypes = [CTYPE] * arity
    fn.restype = result
    return fn


def execute_cases(provider_path, binaries, term, mutant):
    """Check full native traces and prove an output-preserving cleanup omission is visible."""
    provider = ctypes.CDLL(str(provider_path), mode=ctypes.RTLD_GLOBAL)
    initialize = symbol(provider, "prepare_observer", 2, None)
    state = symbol(provider, "rt_snapshot", 0)
    count = symbol(provider, "trace_count", 0)
    field = symbol(provider, "trace_field", 2)

    def observe(fn, request):
        initialize(int(request[4]), 1)
        result = fn(*request[:4])
        observed = count()
        assert observed <= 4
        return [result, state(), [[field(i, j) for j in range(7)] for i in range(observed)]]

    cases = list(product((0, 1, 3, 4), (0, 1, 3, 4), (0, 127, 255, 256), (0, 1, 2, 3), (False, True)))
    examples = {
        "success": (0, 1, 127, 0, False), "transfer-denial": (0, 4, 127, 0, False),
        "read-denial": (0, 1, 127, term.former_owner_mode, False), "busy": (0, 1, 127, 0, True),
        "mode-rejected": (0, 1, 127, 3, False),
    }
    rows = []
    for label, (path, entry) in binaries.items():
        native_entry = symbol(ctypes.CDLL(str(path)), entry, 4)
        digest = sha256()
        counts = Counter()
        selected = {}
        for request in cases:
            observed = observe(native_entry, request)
            assert observed == oracle(term, request), (label, request, observed, oracle(term, request))
            counts[len(observed[2])] += 1
            digest.update(json.dumps([request, observed], separators=(",", ":")).encode())
            for name, example in examples.items():
                if request == example:
                    selected[name] = {"request": request, "observations": observed}
        rows.append({"label": label, "cases": len(cases), "calls": dict(sorted(counts.items())),
                     "trace_sha256": digest.hexdigest(), "samples": selected})
    assert len({row["trace_sha256"] for row in rows}) == 1
    path, entry = mutant
    changed = observe(symbol(ctypes.CDLL(str(path)), entry, 4), examples["transfer-denial"])
    expected = oracle(term, examples["transfer-denial"])
    assert changed[0] == expected[0] == 1
    assert changed[1] == packed(1, 1, 127) and expected[1] == packed(0, 1)
    assert [row[0] for row in changed[2]] == [0, 1] and [row[0] for row in expected[2]] == [0, 1, 3]
    return rows, {"name": "same-result transfer cleanup omitted", "request": examples["transfer-denial"],
                  "observed": changed, "expected": expected}


def reject_cases(source_language, source, term, provenance):
    """Exercise strict source admission and exact provenance binding."""
    alterations = {
        "extra-item": source + "\nconst unsigned extra = 0;",
        "unrecognized-mode": source.replace(f"mode != {term.former_owner_mode}u", "mode != 9u", 1),
        "cleanup-omitted": source.replace(
            "rt_apply(3u, owner, 0u, handle, 0u)" if source_language == "c" else
            "unsafe { rt_apply(3u32, owner, 0u32, handle, 0u32) }",
            "0u" if source_language == "c" else "0u32", 1),
        "wrong-success-cleanup-owner": source.replace(
            "rt_apply(3u, peer," if source_language == "c" else "rt_apply(3u32, peer,",
            "rt_apply(3u, owner," if source_language == "c" else "rt_apply(3u32, owner,", 1),
        "preprocessing-or-unknown-attribute": ("#define owned 1\n" if source_language == "c" else
                                                "#[allow(dead_code)]\n") + source,
    }
    tests = {}
    for name, text in alterations.items():
        assert text != source, name
        try:
            import_source(source_language, text)
        except ValueError as exc:
            tests[name] = {"disposition": str(exc), "source_sha256": sha256(text.encode()).hexdigest()}
        else:
            raise AssertionError((name, text))
    same_semantics = "// different source occurrence\n" + source
    assert import_source(source_language, same_semantics)[0] == term
    try:
        auth_source(source_language, same_semantics, provenance)
    except AssertionError:
        tests["stale-provenance"] = {"disposition": "refused", "source_sha256": sha256(same_semantics.encode()).hexdigest()}
    else:
        raise AssertionError("stale provenance accepted")
    return tests, alterations["cleanup-omitted"]


def timing(args, provider, measure, all_binaries):
    """Collect matched native dispatch and full lifecycle costs outside Python calls."""
    rows = []
    order = list(all_binaries)
    counts = [("busy-dispatch", 1, PLAN["timing"]["busy_dispatch_calls"]),
              ("complete-lifecycle", 0, PLAN["timing"]["complete_lifecycles"])]
    for trial in range(PLAN["timing"]["rounds"]):
        rotated = order[trial:] + order[:trial]
        for label in rotated:
            path, entry = all_binaries[label]
            for mode, busy, iterations in counts:
                elapsed, result, state = map(int, execute(measure, provider, path, entry, str(busy),
                                                          str(iterations)).stdout.split())
                assert result == iterations * (2 if busy else 7 << 16)
                assert state == (packed(3, 1, 91) if busy else packed(0, iterations))
                rows.append({"artifact": label, "mode": mode, "trial": trial + 1, "wall_ns": elapsed,
                             "transactions": iterations, "result_sum": result, "final_state": state})
    return rows


def main():
    """Import, emit, reimport, execute, and measure both bounded lifecycle routes."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc", "cc", "readelf"):
        parser.add_argument(f"--{name}", required=True, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    assert identity(args.server)["sha256"] == SERVER
    assert all(identity(PROVIDER_SOURCE / name)["sha256"] == sha for name, sha in PROVIDER_PINS.items())
    routes, all_binaries = [], {}
    with TemporaryDirectory(prefix="llmlang-owned-translation-") as tmp:
        work = Path(tmp)
        runtime = work / "runtime.o"
        provider = work / "libowned.so"
        execute(args.cc, "-std=c17", "-O2", "-fPIC", "-Drt_apply=rt_apply_real",
                "-c", PROVIDER_SOURCE / "runtime.c", "-o", runtime)
        execute(args.cc, "-std=c17", "-O2", "-shared", "-fPIC", "-Wl,-soname,libowned.so",
                "-Wl,--no-undefined", runtime, HERE / "observer.c", "-o", provider)
        provider_identity = identity(provider)
        archive = make_archive(work, "owned_bridge", (HERE / "bridge.c").read_text())
        archive_identity = identity(archive)
        measure = work / "measure"
        execute(args.cc, "-std=c17", "-O2", "-Wall", "-Wextra", "-Werror", HERE / "measure.c", "-ldl", "-o", measure)
        measure_identity = identity(measure)
        with patch.dict(os.environ, {"RUSTC": str(args.rustc)}):
            try:
                with server(args.server, work / "state") as client:
                    client.install_archives(archive)
                    for language, target in (("c", "rs"), ("rs", "c")):
                        source = (HERE / f"original.{language}").read_text()
                        term, source_receipt = import_source(language, source)
                        auth_source(language, source, source_receipt)
                        middle, middle_entry, middle_term, build = author(client, f"lease_{language}", archive, term)
                        converted = emit(target, f"export_{language}", middle_term)
                        reimported, output_receipt = import_source(target, converted)
                        returned = emit(language, f"returned_{language}", reimported)
                        reentered, returned_receipt = import_source(language, returned)
                        assert term == reimported == reentered
                        auth_source(target, converted, output_receipt)
                        auth_source(language, returned, returned_receipt)
                        controls, mutant = reject_cases(language, source, term, source_receipt)
                        binaries = {
                            f"{language}_original": native(args, work, language, f"{language}_original",
                                                           source, source_receipt["entry"]),
                            f"{language}_llmlang": (middle, middle_entry),
                            f"{language}_export": native(args, work, target, f"{language}_export",
                                                         converted, output_receipt["entry"]),
                            f"{language}_returned": native(args, work, language, f"{language}_returned",
                                                           returned, returned_receipt["entry"]),
                        }
                        fault = native(args, work, language, f"{language}_mutant", mutant, source_receipt["entry"])
                        observations, negative = execute_cases(provider, binaries, term, fault)
                        routes.append({"from": language, "to": target, "source": source_receipt,
                                       "generated": output_receipt, "returned": returned_receipt, "llmlang": build,
                                       "artifacts": {label: identity(artifact) for label, (artifact, _) in binaries.items()},
                                       "refusals": controls, "mutation_artifact": identity(fault[0]),
                                       "mutation": negative, "observations": observations})
                        all_binaries.update(binaries)
                    durations = timing(args, provider, measure, all_binaries)
            finally:
                shutdown_suite_daemons()
    print(json.dumps({
        "id": PLAN["id"], "baseline": PLAN["baseline"], "host": {"arch": platform.machine(),
        "kernel": platform.release(), "python": platform.python_version(), "cpu_affinity": sorted(os.sched_getaffinity(0))},
        "source": {name: identity(HERE / name) for name in FILES}, "shared_provider_inputs": PROVIDER_PINS,
        "provider": provider_identity, "bridge_archive": archive_identity, "timing_driver": measure_identity,
        "server": identity(args.server) | {"source": SERVER_SOURCE},
        "cc": identity(args.cc) | {"version": execute(args.cc, "--version").stdout.splitlines()[0]},
        "rustc": identity(args.rustc) | {"version": execute(args.rustc, "-vV").stdout.strip()},
        "routes": routes, "timing_clock": "CLOCK_MONOTONIC_RAW", "samples": durations,
    }, indent=2))


if __name__ == "__main__":
    main()
