"""Compare ordinary Alethe reuse and separately rechecked SQLite Lean artifacts."""

import argparse
import base64
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import runpy
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PIN = "6855a0a2b6f65a743541d377dd8e5e19d8ca4232"
BUILD = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
RT33 = "research/formal-verification/RT-33"
STORE = "research/formal-verification/RT-32/PROOF-CACHE-STORE-01/run.py"
TESTS = "draft/build/server/tests"
NAME = "smt12_cache_account"
FORMAT = "alethe/carcara-qf-lia-v1"
BOUNDS = {"U64": (0, (1 << 64) - 1), "I64": (-(1 << 63), (1 << 63) - 1)}


def require(condition, error):
    if not condition:
        raise ValueError(error)


def digest(data):
    return sha256(data).hexdigest()


def file_hash(file):
    with file.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def timed(function, *args, **kwargs):
    start = perf_counter_ns()
    result = function(*args, **kwargs)
    return result, perf_counter_ns() - start


def pin(root, relative):
    return subprocess.check_output(["git", "-C", root, "show", f"{PIN}:{relative}"])


def query(kind, semantics):
    lo, hi = BOUNDS[kind]
    low_term = f"(- {-lo})" if lo < 0 else str(lo)
    text = ("(set-logic QF_LIA)\n(declare-const arg_0 Int)\n"
            f"(assert (>= arg_0 {low_term}))\n(assert (<= arg_0 {hi}))\n"
            "(assert (not (>= arg_0 0)))\n(check-sat)\n(exit)\n")
    key = digest(json.dumps(["llmlang-certificate-query/v1", FORMAT, semantics, text],
                            separators=(",", ":")).encode())
    return {"bytes": text, "sha256": digest(text.encode()), "key": key}


def proof_record(log_path, current, proof, duration):
    cert = proof.get("checked_certificate")
    info = proof.get("verification_run_reuse", {})
    result = {
        "status": proof["status"], "query_key": proof["certificate_query_digest"],
        "solver_check": proof["solver_check"], "history_source": info.get("source"),
        "evidence_source": proof.get("certificate_evidence", {}).get("source"),
        "proof_sha256": digest(base64.b64decode(cert["payload"], validate=True)) if cert else None,
        "elapsed_ns": duration,
        "checker_calls": [json.loads(line) for line in log_path.read_text().splitlines()]
                         if log_path.exists() else [],
    }
    require(result["query_key"] == current["key"] and
            all(item["query_sha256"] == current["sha256"] for item in result["checker_calls"]),
            "certificate candidate was handled on a different assertion set")
    log_path.unlink(missing_ok=True)
    return result


def smt_lane(args, root, prior, helpers, wires):
    from verification_certificate_target import author, check

    proxy = root / "carcara"
    proxy.write_text("#!/bin/sh\nexec " + shlex.join((sys.executable, str(HERE / "checker_proxy.py"))) + ' "$@"\n')
    proxy.chmod(0o755)
    rows = {}
    server, scope, stop = (helpers[name] for name in ("server", "scope", "stop_suite_daemon"))

    def configure(directory, produce):
        directory.mkdir()
        log = directory / "calls.jsonl"
        return log, {"LLMLANG_CERTIFICATE_CVC5": str(args.cvc5 if produce else directory / "no-producer"),
                     "LLMLANG_CERTIFICATE_CARCARA": str(proxy), "Z3": str(args.z3),
                     "CACHE_STUDY_CARCARA": str(args.carcara), "CACHE_STUDY_CHECK_LOG": str(log)}

    origin = root / "origin"
    log, environ = configure(origin, True)
    state = origin / "state"
    unsigned = wires["U64"]
    with patch.dict(os.environ, environ), server(args.server, state, state_store="json") as client:
        work = author(client, NAME, "U64")
        require(work["identities"] == prior["origin"]["subject"], "archived positive SPG identity differs")
        (ok, proof), duration = timed(check, client, work)
        require(ok and proof["checked_certificate"] == prior["origin"]["certificate"],
                "cold proof does not match the archived public payload")
        original = base64.b64decode(proof["checked_certificate"]["payload"], validate=True)
        rows["cold_generated"] = proof_record(log, unsigned, proof, duration)
        file = state / "proof-cache" / "certificates" / unsigned["key"]
        require(file.read_bytes() == original, "missing exact local proof file")
        file.unlink()
        (ok, proof), duration = timed(check, client, work)
        require(ok, "normal warm verification refused")
        rows["warm_local_receipt"] = proof_record(log, unsigned, proof, duration)
        published, commit_elapsed = timed(client.call, "commit_workspace", scope(work))
        commit_stats = published["cache_stats"]["verification_runs"]
        require(commit_stats["certificates_rechecked"] == 1, "commit skipped certificate replay")
        log.unlink(missing_ok=True)
    stop(state)

    shortened = b"".join(original.splitlines(keepends=True)[:-1])
    imported_state = root / "imported"
    log, environ = configure(imported_state, False)
    state = imported_state / "state"
    with patch.dict(os.environ, environ), server(args.server, state) as client:
        imported = client.call("import_package", {"path": published["package_path"]})
        require(imported["snapshot_id"] == published["snapshot_id"], "imported snapshot differs")
        work = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
        malformed = state / "proof-cache" / "certificates" / unsigned["key"]
        malformed.parent.mkdir(parents=True, exist_ok=True)
        malformed.write_bytes(shortened)
        (ok, proof), duration = timed(check, client, work)
        require(ok and malformed.read_bytes() == shortened, "candidate precedence not isolated")
        rows["imported_over_bad_local_file"] = proof_record(log, unsigned, proof, duration)
    stop(state)

    controls = root / "controls"
    log, environ = configure(controls, False)
    state = controls / "state"
    with patch.dict(os.environ, environ), server(args.server, state) as client:
        for name, kind, candidate in (("malformed_without_history", "U64", shortened),
                                      ("signed_transplant", "I64", original)):
            current = wires[kind]
            work = author(client, NAME + "_" + kind.lower(), kind)
            cache = state / "proof-cache" / "certificates" / current["key"]
            cache.parent.mkdir(parents=True, exist_ok=True)
            cache.write_bytes(candidate)
            (ok, proof), duration = timed(check, client, work)
            require(ok == (kind == "U64"), f"unexpected live fallback for {kind}")
            row = proof_record(log, current, proof, duration)
            if kind == "I64":
                witness = proof["arguments"]["amount"]
                require(BOUNDS["I64"][0] <= witness < 0 and proof["state"] == {"balance": witness},
                        "rejected source witness fails independent domain check")
                row["source_witness"] = {"amount": witness, "balance": witness}
            rows[name] = row
    stop(state)

    expected = {
        "cold_generated": ("VERIFIED", True, None, "generated", original, "valid"),
        "warm_local_receipt": ("VERIFIED", False, "local", "replayed", original, "valid"),
        "imported_over_bad_local_file": ("VERIFIED", False, "package", "replayed", original, "valid"),
        "malformed_without_history": ("VERIFIED", True, None, None, shortened, "invalid"),
        "signed_transplant": ("REJECTED", True, None, None, original, "invalid"),
    }
    for name, (status, solver, history, origin, bytes_, checker) in expected.items():
        row = rows[name]
        require((row["status"], row["solver_check"], row["history_source"], row["evidence_source"]) ==
                (status, solver, history, origin), f"unexpected evidence route for {name}: {row}")
        (call,) = row["checker_calls"]
        require(call["proof_sha256"] == digest(bytes_) and call["stdout"] == checker
                and call["exit"] == (0 if checker == "valid" else 1), f"checker mismatch in {name}")
        require(row["proof_sha256"] == (digest(original) if checker == "valid" else None),
                "invalid proof gained checked evidence")
    return {"phases": rows, "commit_history_counts": {
        key: commit_stats[key] for key in ("local_rows", "package_rows", "certificates_rechecked",
                                          "solver_checks_avoided")},
            "same_snapshot_on_import": True, "commit_elapsed_ns": commit_elapsed}


def lean_lane(args, root, wires, store):
    work = root / "lean"
    work.mkdir()
    source = (HERE / "Account.lean").read_bytes()
    (work / "Account.lean").write_bytes(source)
    config = {"use_stdin": True, "unpermitted_axiom_hard_error": True, "permitted_axioms": [],
              "nat_extension": True, "string_extension": True, "print_success_message": True}
    (work / "config.json").write_text(json.dumps(config))
    env = os.environ | {"LC_ALL": "C", "LEAN_PATH": str(work), "PATH": f"{args.lean_bin}:{os.environ['PATH']}"}

    def run(tool, flags, data=None):
        return subprocess.run([args.lean_bin / tool, *flags], cwd=work, env=env,
                              input=data, capture_output=True, timeout=30, check=False)

    compilation, build_ns = timed(run, "lean", ["-DwarningAsError=true", "-o", "Account.olean", "Account.lean"])
    require(compilation.returncode == 0 and not compilation.stderr and
            compilation.stdout.count(b"does not depend on any axioms") == 2,
            f"Lean source checking failed: {compilation.stdout!r} {compilation.stderr!r}")
    exports = {}
    for root_name in ("unsigned", "signedWitness"):
        term, export_ns = timed(run, "leanexport", ["Account", "--", f"AccountCache.{root_name}"])
        require(term.returncode == 0 and not term.stderr and 0 < len(term.stdout) < 262144,
                f"Lean export failed: {term.stderr!r}")
        check, check_ns = timed(run, "nanoda_bin", ["config.json"], term.stdout)
        require(check.returncode == 0 and b"with no typechecker errors" in check.stdout and not check.stderr,
                f"external proof root refused: {check.stderr!r}")
        exports[root_name] = {"bytes": term.stdout, "byte_count": len(term.stdout),
                              "export_ns": export_ns, "check_ns": check_ns,
                              "check_output": check.stdout.decode(), "sha256": digest(term.stdout)}

    def request(kind, epoch):
        return store["Modular"](
            spg=wires[kind]["sha256"], caller_contract="balance >= 0", callee_contract="none",
            assumptions=(kind, FORMAT), profile=f"AccountCache/no-axioms/{epoch}",
            decoder="account-int-bounds-v1", generator=digest(source),
            compiler=digest(store["wire"]([file_hash(args.lean_bin / "lean"),
                                          file_hash(args.lean_bin / "leanexport")])),
            toolchain=file_hash(args.lean_bin / "nanoda_bin"),
        ).request()

    path = work / "cache.sqlite"
    first = request("U64", "active")
    malformed_request = request("U64", "fixture-malformed-receipt")
    malformed = b'{"meta":'
    for scope_key, body in ((first, exports["unsigned"]["bytes"]), (malformed_request, malformed)):
        if not path.exists():
            db = store["connect"](path)
            db.executescript(store["SCHEMA"])
        else:
            db = store["connect"](path)
        proof = store["Proof"]("modular", scope_key, base64.b64encode(body).decode())
        store["save"](db, proof)
        db.close()
    db = store["connect"](path)

    def from_cache(scope_key):
        address = store["lookup"](db, "modular", scope_key)
        if address is None:
            return None, None
        payload, = db.execute("SELECT payload FROM object WHERE digest = ?", (address,)).fetchone()
        return address, base64.b64decode(json.loads(payload)["body"], validate=True)

    rows = {}
    for label, scope_key, admitted in (("warm_exact", first, True),
                                       ("changed_epoch", request("U64", "later"), None),
                                       ("changed_domain", request("I64", "active"), None),
                                       ("malformed_body", malformed_request, False)):
        (address, body), lookup_ns = timed(from_cache, scope_key)
        record = {"request": scope_key, "address": address, "lookup_ns": lookup_ns}
        if body is None:
            require(admitted is None, "expected a cached payload")
        else:
            check, elapsed = timed(run, "nanoda_bin", ["config.json"], body)
            require((check.returncode == 0) == admitted
                    and (body == exports["unsigned"]["bytes"] if admitted else body == malformed),
                    f"unexpected Lean reuse format disposition: {check.stderr!r}")
            record |= {"check_elapsed_ns": elapsed, "check_exit": check.returncode,
                       "body_sha256": digest(body), "check_stdout": check.stdout.decode(),
                       "check_stderr": check.stderr.decode()}
        rows[label] = record

    # An addressable receipt can carry a different, well-typed theorem.
    # Model the disputed initial contents in a separate research cache.
    substitute_db = store["connect"](work / "substituted.sqlite")
    substitute_db.executescript(store["SCHEMA"])
    supplied = exports["signedWitness"]["bytes"]
    substituted = store["Proof"]("modular", first, base64.b64encode(supplied).decode())
    store["save"](substitute_db, substituted)
    address = store["lookup"](substitute_db, "modular", first)
    require(address == substituted.address(), "substitution control did not reach address lookup")
    payload, = substitute_db.execute("SELECT payload FROM object WHERE digest = ?", (address,)).fetchone()
    substitute_body = base64.b64decode(json.loads(payload)["body"], validate=True)
    checked, elapsed = timed(run, "nanoda_bin", ["config.json"], substitute_body)
    require(checked.returncode == 0 and b"with no typechecker errors" in checked.stdout
            and digest(substitute_body) != exports["unsigned"]["sha256"],
            "substitution control did not separate validity from unsigned binding")
    substitute_db.close()
    rows["different_valid_theorem"] = {
        "address": address, "request": first, "offered_sha256": digest(substitute_body),
        "required_sha256": exports["unsigned"]["sha256"], "check_exit": checked.returncode,
        "check_elapsed_ns": elapsed, "admission": "wrong_proof_root_for_exact_unsigned_request",
    }

    (address, body), _ = timed(from_cache, first)
    db.execute("UPDATE object SET payload = ? WHERE digest = ?", (b"corrupted content", address))
    try:
        from_cache(first)
    except store["CacheError"] as error:
        require(str(error) == "payload digest mismatch", f"unexpected store integrity error: {error}")
        rows["damaged_object"] = {"store_refusal": str(error)}
    else:
        raise ValueError("damaged content-addressed object admitted")
    db.close()
    return {"source_sha256": digest(source), "lean_axioms": compilation.stdout.decode().splitlines(),
            "cold_build_ns": build_ns, "cold": {name: {k: v for k, v in value.items() if k != "bytes"}
                                            for name, value in exports.items()},
            "config": config, "reuse": rows, "receipt_db_bytes": path.stat().st_size}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("checkout", "server", "z3", "cvc5", "carcara", "lean_bin"):
        parser.add_argument(tool, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    root = args.checkout
    archives = {
        "prior": f"{RT33}/SMT-EXTERNAL-CERTIFICATE-CACHE-01/evidence.json",
        "store": STORE,
        "certificate_source": "draft/src/server/proof_certificates.rs",
        "state_source": "draft/src/server/state_solver.rs",
        "history_source": "draft/src/server/verification_runs.rs",
        "fixture": f"{TESTS}/verification_certificate_target.py",
        "mcp": f"{TESTS}/mcp_e2e.py",
    }
    files = {name: pin(root, path) for name, path in archives.items()}
    for key in ("fixture", "mcp", "store", "certificate_source", "state_source", "history_source"):
        require((root / archives[key]).read_bytes() == files[key], f"live source differs for {key}")
    require(not subprocess.check_output(
        ["git", "-C", root, "diff", "--name-only", BUILD, PIN, "--", "draft/src/server", "draft/src/library",
         "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock"]),
        "prepared server source differs in the relevant build inputs")
    prior = json.loads(files["prior"])
    tools = {name: file_hash(getattr(args, name)) for name in ("server", "z3", "cvc5", "carcara")}
    require(tools == prior["tools_sha256"], "prepared production tools differ from prior")
    tools |= {name: file_hash(args.lean_bin / name) for name in ("lean", "leanexport", "nanoda_bin")}
    wires = {kind: query(kind, prior["profiles"]) for kind in BOUNDS}
    require(wires["U64"]["bytes"] == prior["origin"]["checker"]["wire"], "constructed query differs")
    sys.path.insert(0, str(root / TESTS))
    import mcp_e2e
    store = runpy.run_path(str(root / STORE))
    with TemporaryDirectory(prefix="lean-smt-cache-") as tmp:
        directory = Path(tmp)
        try:
            smt = smt_lane(args, directory, prior, vars(mcp_e2e), wires)
        finally:
            mcp_e2e.shutdown_suite_daemons()
        lean = lean_lane(args, directory, wires, store)
        sampled_scratch = sum(path.stat().st_size for path in directory.rglob("*")
                              if path.is_file() and not path.is_symlink())
    print(json.dumps({"baseline": PIN, "prepared_server_source": BUILD, "python": platform.python_version(),
                      "platform": platform.machine(), "tool_sha256": tools, "queries": wires,
                      "input_sha256": {name: digest(data) for name, data in files.items()},
                      "smt": smt, "lean": lean, "sampled_scratch_bytes": sampled_scratch}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
