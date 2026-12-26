"""Issue a separate Linux descriptor receipt from two clean MCP authoring sessions."""
import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

import check_linux_descriptors as descriptors
from current_named_selection_audit import fields, independent_decoder
from expand_size_catalog import fingerprint, runtime_digest


def file_hash(path):
    with path.open("rb") as f:
        h = sha256()
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
        return h.hexdigest()


def archived(commit, path):
    relative = path.relative_to(descriptors.io.ROOT)
    return subprocess.check_output(["git", "show", commit + ":" + str(relative)], cwd=descriptors.io.ROOT)


def historical_origin():
    source = descriptors.RECEIPT.with_name("implementation-080-linux-descriptors-origin-8bec668b.json")
    assert file_hash(source) == "2e7ac4ee1971d7b8d89572a575a51ecd91f5dc16521db899d5e90e7133e1e080"
    old = json.loads(source.read_text())
    # Materialize the immutable evidence from its actual publication, never
    # from a checkout whose runtime and obligations may have changed.
    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        for source_path in (descriptors.RECEIPT, descriptors.GROUP / "libc/verification_runs.dump"):
            (root / source_path.name).write_bytes(archived(old["archive_commit"], source_path))
        return validate_origin(old, root / descriptors.RECEIPT.name, root)


def validate_origin(old, receipt_path, archive):
    assert file_hash(receipt_path) == old["receipt_sha256"]
    receipt = json.loads(receipt_path.read_text())
    assert {b["primitive_runtime_digest"] for b in receipt["builtin"]["proof"]["boundaries"]} == {
        old["primitive_runtime_digest"]
    }
    libc = receipt["libc"]
    assert all(libc[k] == v for k, v in old["libc"].items())
    assert fingerprint(old["sequence_checks"]) == old["diagnostic"] == libc["proof"]["diagnostic"]
    assert all(r["solver"] == old["toolchain"]["sequence_solver"] for r in old["sequence_checks"])
    tool = fingerprint(["llmlang-verification-toolchain/v1", old["toolchain"]])
    assert tool == old["toolchain_digest"]
    attempts = []
    for row in fields(archive, "verification_runs", independent_decoder()):
        run, subject, status, producer, stamp = (row[i].decode() for i in (2, 3, 4, 5, 7))
        assert producer == tool
        assert run == fingerprint(["llmlang-verification-run/v2", subject, status, producer, stamp])
        attempts.append((subject, producer, status))
    assert len(attempts) == 52 and fingerprint(sorted(attempts)) == libc["runs"]
    return old, receipt, sorted(attempts)


def origin():
    historical, previous, _ = historical_origin()
    record = descriptors.RECEIPT.with_name("implementation-133-runtime-checker.json")
    assert file_hash(record) == "8348821b08670ca429cc140c2e24599478554de6f8f160d8269f08d43adc47a2"
    checker = json.loads(record.read_bytes())
    checks = checker["sequence_checks"]
    tools = dict(server=checker["sha256"]["draft/build/server/target/debug/llmlang-server"],
                 sources={}, scalar_tools=checker["tools"], floating_solver=None,
                 sequence_solver=checks[0]["solver"])
    current = json.loads(descriptors.RECEIPT.read_bytes())
    for name, row in previous.items():
        for key in ("version", "status", "source"):
            assert current[name][key] == row[key]
    assert runtime_digest() != historical["primitive_runtime_digest"]
    assert current["libc"]["obligations"] != previous["libc"]["obligations"]
    candidate = dict(archive_commit="bf1efebb8c1fca5f112b3e2a37c4ad6ccd26bd58",
                     receipt_sha256="705950d9d0da321496af58b00a14ee99db7efbca74d0b7b58766f84cfcfb1585",
                     primitive_runtime_digest=runtime_digest(), toolchain=tools,
                     toolchain_digest=fingerprint(["llmlang-verification-toolchain/v1", tools]),
                     diagnostic=fingerprint(checks), sequence_checks=checks,
                     libc={key: current["libc"][key] for key in historical["libc"]},
                     historical_origin=historical)
    archive = descriptors.GROUP / "libc"
    for path in (archive / "verification_runs.dump", archive / "verification_obligations.dump"):
        assert path.read_bytes() == archived(candidate["archive_commit"], path)
    return validate_origin(candidate, descriptors.RECEIPT, archive)


def probe(server):
    """Independently measure the tools and the live Linux Z3 image."""
    tools = {}
    paths = {}
    for name, command, option in (("Boogie", "boogie", "/version"), ("Z3", "z3", "--version")):
        path = Path(shutil.which(command)).resolve(strict=True)
        paths[name] = path
        banner = subprocess.check_output([path, option], text=True).splitlines()[0]
        tools[name] = dict(executable_sha256=file_hash(path), version=banner)
    path = paths["Z3"]
    with subprocess.Popen([path, "-in", "-smt2"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as child:
        child.stdin.write("(get-info :version)\n")
        child.stdin.flush()
        answer = child.stdout.readline().strip()
        assert answer.startswith('(:version "') and answer.endswith('")')
        version = answer.split('"')[1]
        proc = Path("/proc") / str(child.pid)
        assert (proc / "exe").resolve(strict=True) == path
        mapped = {}
        for line in (proc / "maps").read_text().splitlines():
            row = line.split(maxsplit=5)
            if int(row[4]):
                item = Path(row[5])
                assert item.stat().st_ino == int(row[4])
                if row[5] not in mapped:
                    mapped[row[5]] = file_hash(item)
        child.communicate("(exit)\n", timeout=10)
        assert child.returncode == 0
    assert mapped[str(path)] == tools["Z3"]["executable_sha256"]
    solver = dict(version=version, executable=str(path), executable_digest=mapped[str(path)], mapped_files=mapped)
    return dict(server=file_hash(server), sources={}, scalar_tools=tools, floating_solver=None,
                sequence_solver=dict(version=version, fingerprint=solver))


def qualify(history, toolchain, proof, tables):
    old, archived, attempts = history
    assert proof["primitive_boundaries"]
    assert all(row["primitive_runtime_digest"] == old["primitive_runtime_digest"]
               for row in proof["primitive_boundaries"])
    assert proof["tools"] == toolchain["scalar_tools"]
    assert proof["sequence_solver"] == toolchain["sequence_solver"]
    assert proof["boogie_summary"] == dict(errors=0, expected_input_domain_probe_errors=0, verified=6)
    assert fingerprint(tables["verification_obligations"]) == archived["libc"]["obligations"]
    # No inherited verdict is an input. The fresh author has executed all checks.
    # Compare the complete ordered rows with just the current independently measured solver.
    expected = [dict(row, solver=toolchain["sequence_solver"]) for row in old["sequence_checks"]]
    assert proof["sequence_checks"] == expected
    tool = fingerprint(["llmlang-verification-toolchain/v1", toolchain])
    runs = tables["verification_runs"]
    assert descriptors.runs(tables) == sorted((key, tool, verdict) for key, _, verdict in attempts)
    for key, row in runs.items():
        assert key == row["runId"] == fingerprint(["llmlang-verification-run/v2", row["obligationHash"],
                                                  row["status"], tool, row["checkedAt"]])
    current = deepcopy(archived)
    current["libc"]["proof"]["diagnostic"] = fingerprint(expected)
    current["libc"]["runs"] = fingerprint(descriptors.runs(tables))
    if tool == old["toolchain_digest"]:
        assert current == archived
    return current


def controls(history, tools, proof, tables):
    # Keep verdicts intact while independently perturbing provenance and subjects.
    run = next(iter(tables["verification_runs"]))
    obligation = next(iter(tables["verification_obligations"]))
    cases = [
        ("tools", "server"),
        ("tools", "sequence_solver", "fingerprint", "executable"),
        ("proof", "sequence_checks", 0, "history_query_digest"),
        ("proof", "primitive_boundaries", 0, "primitive_runtime_digest"),
        ("tables", "verification_obligations", obligation, "verificationContextHash"),
        ("tables", "verification_runs", run, "toolchainDigest"),
        ("tables", "verification_runs", run, "checkedAt"),
    ]
    for case in cases:
        data = dict(tools=tools, proof=proof, tables=tables)
        data[case[0]] = deepcopy(data[case[0]])
        target = data
        for key in case[:-1]:
            target = target[key]
        target[case[-1]] += "0"
        try:
            qualify(history, data["tools"], data["proof"], data["tables"])
        except AssertionError:
            continue
        raise AssertionError(case)


def run(server, work, store, history, tools):
    work = work / store
    with descriptors.frames.graph_session(server, work / "author", store) as c:
        syscalls, libc, proof = descriptors.compose_checked(c)
        tables = descriptors.package_tables(c, "libc")
        (work / "authored.json").write_text(json.dumps(proof, sort_keys=True))
        receipt = qualify(history, tools, proof, tables)
        controls(history, tools, proof, tables)
        paths = {}
        for name, version in descriptors.VERSIONS.items():
            pub = dict(package_name=name, package_path=descriptors.BASE / name)
            if name != "builtin":
                pub = syscalls if name == "syscalls" else libc
                assert pub["version_hash"] == version
            paths[name] = descriptors.io.clean_git_package(work / name, pub)
    # Replay the newly issued publication in another state directory. No
    # package import can serve as a local proof marker under ADR-069.
    def compare(report, restored):
        (work / "restored.json").write_text(json.dumps(report, sort_keys=True))
        assert report == proof
        assert restored["verification_runs"] == tables["verification_runs"]
        assert qualify(history, tools, report, restored) == receipt

    descriptors.stale(server, work / "stale", store, paths)
    descriptors.replay_checked(server, work / "restore", store, paths, receipt, fresh=compare)
    assert probe(server) == tools
    return dict(receipt=receipt, report=proof, toolchain=tools, origin=history[0],
                toolchain_digest=fingerprint(["llmlang-verification-toolchain/v1", tools]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    if not __debug__ or args.work.exists():
        parser.error("requires assertions and fresh output")
    server, work = args.server.resolve(strict=True), args.work.resolve()
    history, tools = origin(), probe(server)
    # reconcile() uses the process-wide z3py context.
    first = run(server, work, "file", history, tools)
    second = run(server, work, "sqlite", history, tools)
    assert first == second
    (work / "qualified.json").write_text(json.dumps(first, sort_keys=True, indent=2) + "\n")
