"""Observe ordinary native compilation under consumed and unconsumed edits."""

import argparse
from contextlib import ExitStack, contextmanager
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Event, Thread
from time import monotonic_ns

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
FIXTURE = json.loads((HERE / "fixture.json").read_bytes())
BASELINE = "0bbc76a77fbe5ed0aae50bbfc78520784130edfa"
PREPARED = "153976c60f209f761da543f3a8b7e3e3760287f9"
SERVER_HASH = "70823ae56b6038707a768520efd091b3ef590924517001aed16266ee63f169d8"
PRIOR = HERE.parent / "CONSUMED-CONTRACT-NATIVE-ACTION-01/check.py"
C_FIXTURE = HERE.parent / "CONSUMED-CONTRACT-SHARED-LIBRARY-01/run.py"
NAMES = (FIXTURE["provider"], FIXTURE["consumer"])


def invoke(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True, timeout=30).strip()


def sha(data):
    return sha256(data).hexdigest()


def serial(data):
    return gzip.compress(json.dumps(data, indent=2, sort_keys=True).encode() + b"\n", mtime=0)


@contextmanager
def daemon(server, rustc, directory):
    directory.mkdir(parents=True)
    state = directory / "state"
    temp = directory / "temp"
    temp.mkdir()
    timing, proof = directory / "timing.jsonl", directory / "proof.jsonl"
    timing.touch()
    proof.touch()
    env = os.environ | {"TMPDIR": str(temp), "RUSTC": str(rustc),
                       "LLMLANG_TIMING_JOURNAL": str(timing), "LLMLANG_CI_CACHE_JOURNAL": str(proof)}
    from mcp_e2e import TestSession, connect_http
    from mcp_test_daemon import daemon as launch
    with launch(server, "--state-store", "json", "--state-dir", state, env=env) as (url, token):
        with connect_http(url, token=token, timeout=90) as transport:
            yield TestSession(transport), temp, timing, proof


def published_rows(record, names):
    dest = Path(record["package_path"])
    return {name: json.loads((dest / f"{name}.json").read_bytes()) for name in names}


def author(prior, server, rustc, directory):
    edit, scope, local = prior["change"], prior["scope"], prior["local"]
    version, contract, function, export = (prior[key] for key in ("version", "contract", "function", "export"))
    provider, consumer = NAMES
    authored, public, entry_id = {}, None, None
    with daemon(server, rustc, directory) as (client, *_):
        for coordinate, values in FIXTURE["versions"].items():
            source = edit(client, prior["new"](client, provider), "produce-" + coordinate, [
                version(coordinate), contract("provided", FIXTURE["providerGuarantee"]),
                contract("required", values["required"]), contract("unused", values["unused"]),
                function("supply", FIXTURE["providerBody"]["canonicalBody"], local("provided")),
                *export("supply", provider, local("provided")),
            ])
            provider_record = client.call("commit_workspace", scope(source))
            ids = source["identities"]
            body = FIXTURE["consumerBody"]["canonicalBody"].replace("{implementation}", ids["supply"]).replace(
                "{requiredContract}", ids["required"])
            if coordinate == "1":
                work = prior["new"](client, consumer)
                exports = export("entry", consumer, local("goal"))
                exports.append({
                    "op": "put_export", "interface": local("api"),
                    "declaration": {"abi": "linux-x86_64-sysv", "symbol": FIXTURE["symbol"]},
                })
                operations = [
                    version("1"), prior["dependency"]("1"), contract("goal", FIXTURE["consumerGuarantee"]),
                    function("entry", body, local("goal")), *exports,
                ]
            else:
                work = client.call("open_workspace", {
                    "snapshot_id": authored[str(int(coordinate) - 1)]["consumer"]["snapshot_id"]})
                previous = str(int(coordinate) - 1)
                operations = [version(coordinate, previous), prior["dependency"](coordinate, previous)]
                if coordinate == "2":
                    resource = prior["read_object"](
                        client, f"llmlang://workspace/{work['workspace_id']}/object/functions/{entry_id}")
                    operations.extend([
                        function("entry", body, public["goal"]),
                        {"op": "bind", "interface": public["api"], "implementation": local("entry"),
                         "expected_implementation": entry_id},
                        {"op": "remove_object", "table": "functions", "identity": entry_id,
                         "expected_hash": resource["content_hash"]},
                    ])
            selected = edit(client, work, "consume-" + coordinate, operations)
            entry_id = selected["identities"].get("entry", entry_id)
            if coordinate == "1":
                public = selected["identities"]
            verified = prior["verify"](client, selected, entry_id, ids, "VERIFIED")
            accepted = client.call("commit_workspace", scope(selected))
            authored[coordinate] = {
                "provider": provider_record, "consumer": accepted, "ids": ids,
                "caller": entry_id, "interface": public["api"], "authoring_operations": operations,
                "verified": verified,
                "provider_tables": published_rows(provider_record, ("package", "contracts", "functions", "bindings")),
                "consumer_tables": published_rows(accepted, ("package", "manifest", "functions", "bindings")),
            }
    return authored


def file_info(path):
    data = path.read_bytes()
    return {"sha256": sha(data), "bytes": len(data), "inode": path.stat().st_ino}


def read_log(log, start):
    with log.open("rb") as stream:
        stream.seek(start)
        return [json.loads(line) for line in stream]


def sample_source(temp, stop, observations):
    while not stop.is_set():
        for path in temp.glob("*/package.rs"):
            try:
                data = path.read_bytes()
            except FileNotFoundError:
                continue
            if data:
                key = (str(path.relative_to(temp)), sha(data))
                if key in observations:
                    observations[key]["samples"] += 1
                else:
                    observations[key] = {"text": data.decode(), "samples": 1}
        stop.wait(0.005)


def build(view, row, coordinate, role, retained=None):
    client, temp, timing, proof = view
    request = FIXTURE["build"] | {"snapshot_id": row["consumer"]["snapshot_id"]}
    start_timing, start_proof = timing.stat().st_size, proof.stat().st_size
    captures = {}
    stop = Event()
    observer = Thread(target=sample_source, args=(temp, stop, captures))
    observer.start()
    try:
        start = monotonic_ns()
        response = client.call("build_package", request)
        wall_ns = monotonic_ns() - start
    finally:
        stop.set()
        observer.join()
    output = {key: Path(response[key]) for key in ("artifact", "header")}
    native_probe = (
        "import ctypes,sys; f=getattr(ctypes.CDLL(sys.argv[1]),sys.argv[2]); "
        "f.argtypes=(); f.restype=ctypes.c_int64; print(f())"
    )
    probe = subprocess.run([sys.executable, "-B", "-c", native_probe, output["artifact"], FIXTURE["symbol"]],
                           text=True, capture_output=True, timeout=10)
    return {
        "coordinate": coordinate, "role": role, "request": request, "response": response,
        "wall_ns": wall_ns, "timing": read_log(timing, start_timing), "proof": read_log(proof, start_proof),
        "sources": [{"relative_path": path, "sha256": digest, **data}
                    for (path, digest), data in captures.items()],
        "files": {key: file_info(path) for key, path in output.items()},
        "file_paths": {key: str(path) for key, path in output.items()},
        "header_text": output["header"].read_text(),
        "probe": {"exit": probe.returncode, "stdout": probe.stdout, "stderr": probe.stderr},
        "prior_inodes": {role: os.fstat(handle.fileno()).st_ino for role, handle in retained.items()}
        if retained else None,
    }


def load(client, row):
    for role in ("provider", "consumer"):
        exact = row[role]
        imported = client.call("import_package", {"path": exact["package_path"]})
        assert imported["snapshot_id"] == exact["snapshot_id"]


def execute(server, rustc, scratch, measured, output, result):
    for repetition in (1, 2):
        rows = []
        result["repetitions"][str(repetition)] = rows
        root = scratch / f"repetition-{repetition}"
        with daemon(server, rustc, root / "warm") as warm:
            load(warm[0], measured["1"])
            rows.append(build(warm, measured["1"], "1", "warm_baseline"))
            for coordinate in ("2", "3"):
                clean_role = "clean_consumed" if coordinate == "2" else "clean_unconsumed"
                warm_role = "warm_consumed" if coordinate == "2" else "warm_unconsumed"
                load(warm[0], measured[coordinate])
                with daemon(server, rustc, root / f"cold-{coordinate}") as clean:
                    load(clean[0], measured[coordinate])
                    attempts = [(warm, warm_role), (clean, clean_role)]
                    for view, role in attempts if repetition == 1 else reversed(attempts):
                        rows.append(build(view, measured[coordinate], coordinate, role))
                if coordinate == "3":
                    incumbent = next(row["file_paths"] for row in rows if row["role"] == warm_role)
            with ExitStack() as stack:
                handles = {role: stack.enter_context(Path(path).open("rb"))
                           for role, path in incumbent.items()}
                rows.append(build(warm, measured["3"], "3", "warm_exact_repeat", handles))
        output.write_bytes(serial(result))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--rustc", type=Path, required=True)
    parser.add_argument("--scratch", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    server, rustc = args.server.resolve(), args.rustc.resolve()
    assert sha(server.read_bytes()) == SERVER_HASH
    pins = {}
    for path in ("draft/src/server", "draft/src/library", "draft/build/server",
                 str(PRIOR.relative_to(ROOT)), str(C_FIXTURE.relative_to(ROOT))):
        identity = invoke("git", "rev-parse", f"{BASELINE}:{path}")
        assert not invoke("git", "diff", BASELINE, "--", path)
        if path.startswith("draft/"):
            assert invoke("git", "rev-parse", f"{PREPARED}:{path}") == identity
        pins[path] = identity
    prior = runpy.run_path(str(PRIOR))
    result = {
        "baseline": BASELINE, "prepared_server_source": PREPARED,
        "source_objects": pins, "seed": os.environ.get("PYTHONHASHSEED"),
        "tools": {"server_sha256": SERVER_HASH, "rustc_sha256": sha(rustc.read_bytes()),
                  "rustc": invoke(rustc, "--version", "--verbose"),
                  "python": sys.version.split()[0], "dotnet": invoke("dotnet", "--version"),
                  "boogie": invoke("boogie", "/version"), "z3": invoke("z3", "--version"),
                  "linker": invoke(shutil.which("ld"), "--version").splitlines()[0]},
        "repetitions": {},
    }
    args.scratch.mkdir(parents=True, exist_ok=True)
    try:
        with TemporaryDirectory(prefix="compiled-action-", dir=args.scratch) as directory:
            scratch = Path(directory)
            result["authored"] = author(prior, server, rustc, scratch / "author")
            execute(server, rustc, scratch, result["authored"], args.output, result)
    except Exception as error:
        result["failure"] = {"exception": type(error).__name__, "message": str(error)}
        args.output.write_bytes(serial(result))
        raise


if __name__ == "__main__":
    main()
