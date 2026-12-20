"""Check exact Toolchain-generated scalar Boogie bodies on exhaustively pinned inputs."""

import argparse
import ctypes
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

MAX = 9223372036854775807
SUCCESS = 0
OVERFLOW = 1

CASES = {
    "asymmetric": (
        range(-4, 5),
        "(n < 0 and result == 0 - n) or (n >= 0 and result == n + 1)",
        "{ if n < 0 { return 0 - n; } return n + 1; }",
        "{ if n <= 0 { return 0 - n; } return n + 1; }",
    ),
    "quotient": (
        range(-9, 10),
        "(n < 0 and 3 * result >= n and 3 * result - 3 < n) or "
        "(n >= 0 and 3 * result <= n and n < 3 * result + 3)",
        "{ return n / 3; }",
        "{ return (n + 1) / 3; }",
    ),
    "saturating": (
        range(MAX - 4, MAX + 1),
        f"(n == {MAX} and result == n) or (n < {MAX} and result == n + 1)",
        f"{{ if n == {MAX} {{ return n; }} return n + 1; }}",
        "{ return n + 1; }",
    ),
}


def digest(path):
    """Bind source, tool capture and native artifacts by their observed bytes."""
    return sha256(path.read_bytes()).hexdigest()


def wanted(case, value):
    """State the independent reference for the finite public inputs."""
    if case == "asymmetric":
        return abs(value) + int(value >= 0)
    if case == "quotient":
        return ((-1) if value < 0 else 1) * (abs(value) // 3)
    assert case == "saturating"
    return min(MAX, value + 1)


def evaluated(case, mutant, value):
    """State the explicitly changed outcomes without interpreting generated Boogie."""
    if not mutant:
        return wanted(case, value), SUCCESS
    if case == "asymmetric":
        return (abs(value) if value == 0 else wanted(case, value)), SUCCESS
    if case == "quotient":
        after = value + 1
        return ((-1) if after < 0 else 1) * (abs(after) // 3), SUCCESS
    if value == MAX:
        return 0, OVERFLOW
    return wanted(case, value), SUCCESS


def apply(client, name, body, domain, ensures):
    """Store an exact typed scalar body and its published contract in one workspace."""
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    changed = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "body", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "goal", "rules": [
            {"kind": "requires", "predicate": f"{domain[0]} <= n <= {domain[-1]}"},
            {"kind": "ensures", "predicate": ensures},
        ]},
        {"op": "put_function", "id": "f", "signature": "(n: I64) -> I64", "canonical_body": body,
         "provided_contract": local("goal")},
        {"op": "put_interface", "id": "api", "name": "f", "public_contract": local("goal")},
        {"op": "bind", "interface": local("api"), "implementation": local("f"),
         "expected_implementation": None},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_backend_subject"}},
    ]))
    identity = changed["identities"]["f"]
    uri = f"llmlang://workspace/{changed['workspace_id']}/object/functions/{identity}"
    record = read_object(client, uri)
    assert record["row"]["canonical_body"] == body
    return changed, record["content_hash"]


def body_parts(text, claim):
    """Split one captured scalar body without rewriting the generated statements."""
    marker = f"procedure {claim}("
    assert text.count(marker) == 1
    common, tail = text.split(marker, 1)
    header, body = tail.split("\n{\n", 1)
    body, _ = body.split("\n}\n", 1)
    signature, *clauses = header.splitlines()
    assert signature == "arg_0: int) returns (result_value: int, result_error: int)"
    premises = [line.strip().removeprefix("requires ") for line in clauses if line.strip().startswith("requires ")]
    assert len(premises) == 2
    assert set(line.strip().split()[0] for line in clauses) == {"requires", "ensures"}
    variables = list(re.finditer(r"^  var [a-z_0-9]+: int;\n", body, flags=re.M))
    assert all(match.start() == (variables[index - 1].end() if index else 0)
               for index, match in enumerate(variables))
    stop = variables[-1].end() if variables else 0
    return common, signature, premises, body[:stop], body[stop:]


def concrete_program(text, claim, domain, case, mutant, expected_kind):
    """Check original guards plus one independently required outcome per concrete input."""
    common, signature, premises, variables, body = body_parts(text, claim)
    chunks = [common]
    for index, n in enumerate(domain):
        expected = evaluated(case, mutant, n) if expected_kind == "source" else (wanted(case, n), SUCCESS)
        value, error = expected
        # On a checked-error return the only public observation here is the error class.
        expected_value = f" && result_value == {value}" if error == SUCCESS else ""
        check = "".join(f"  assert {clause}\n" for clause in premises)
        chunks.append(
            f"procedure replay_{index:02d}({signature}\n  requires arg_0 == {n};\n"
            f"  ensures result_error == {error}{expected_value};\n"
            f"{{\n{variables}{check}{body}\n}}\n"
        )
    return "\n".join(chunks)


def run_boogie(boogie, z3, directory, label, program):
    """Check all per-input obligations and retain each solver verdict, never just a summary."""
    file = directory / f"{label}.bpl"
    file.write_text(program)
    output = subprocess.run([str(boogie), "/trace", "/proverOpt:SOLVER=z3", f"/proverOpt:PROVER_PATH={z3}",
                             file.name], cwd=directory, text=True, capture_output=True, timeout=50, check=False)
    assert "Boogie program verifier finished" in output.stdout, (output.stdout, output.stderr)
    blocks = re.split(r"^Verifying replay_(\d+) \.\.\.$", output.stdout, flags=re.MULTILINE)
    verdicts = {}
    for index in range(1, len(blocks), 2):
        status = "counterexample" if re.search(r"^.+Error:", blocks[index + 1], flags=re.MULTILINE) else "verified"
        verdicts[int(blocks[index])] = status
    assert sorted(verdicts) == list(range(len(verdicts))) and verdicts
    return [verdicts[index] for index in sorted(verdicts)]


def native(client, checked, case, domain):
    """Independently check the published subject at both native optimization modes."""
    published = client.call("commit_workspace", scope(checked))
    checks = {}
    for level in (0, 3):
        output = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                              "artifact_kind": "c_shared", "optimize": level != 0})
        function = ctypes.CDLL(output["artifact"]).llmlang_c_backend_subject
        function.argtypes = [ctypes.c_int64]
        function.restype = ctypes.c_int64
        observations = [[n, function(n)] for n in domain]
        assert observations == [[n, wanted(case, n)] for n in domain]
        checks[level] = observations
    return checks


def variants(client, directory, tools, export):
    """Match exact captured backend obligations, fresh replay and native behavior."""
    results = {}
    for case, (domain, ensures, reference, faulty) in CASES.items():
        for mutant, body in ((False, reference), (True, faulty)):
            label = f"{case}_{'mutant' if mutant else 'reference'}"
            checked, row = apply(client, label, body, domain, ensures)
            report = client.call("verify_workspace", scope(checked))["report"]["report"]
            assert report["status"] == ("REJECTED" if mutant else "VERIFIED"), (label, report["status"])
            check, = report["checks"]
            capture = directory / f"{report['boogie_source_sha256']}.bpl"
            assert digest(capture) == report["boogie_source_sha256"]
            source = capture.read_text()
            if export is not None:
                (export / f"{label}.bpl").write_bytes(capture.read_bytes())
            disposition = {}
            for kind in ("source", "public"):
                replay = concrete_program(source, check["body_procedure"], domain, case, mutant, kind)
                statuses = run_boogie(tools.boogie, tools.z3, directory, label + "_" + kind, replay)
                expected = ["verified" if kind == "source" or evaluated(case, mutant, x) == (wanted(case, x), SUCCESS)
                            else "counterexample" for x in domain]
                assert statuses == expected, (label, kind, statuses, expected)
                disposition[kind] = statuses
            if mutant:
                refused = client.call("commit_workspace", scope(checked), succeeds=False)
                assert refused["code"] == "VerificationFailed"
            results[label] = {"source": body, "row_content_hash": row, "impl_hash": checked["identities"]["f"],
                              "render_sha256": report["boogie_source_sha256"], "status": report["status"],
                              "input_values": list(domain), "checks": disposition,
                              "native": None if mutant else native(client, checked, case, domain),
                              "confirmed_source": [item for item in check.get("body_counterexamples", [])
                                                   if item.get("status") == "confirmed-source"]}
    return results


def main():
    """Record the exact tool, source, and finite observations with optional captured Boogie files."""
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("server", "boogie", "z3"):
        parser.add_argument(key, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--captured", type=Path)
    args = parser.parse_args()
    if args.captured is not None:
        args.captured.mkdir()
    wrapper = HERE / "capture-boogie.sh"
    with TemporaryDirectory(prefix="llmlang-bpl-correspondence-") as scratch:
        directory = Path(scratch)
        env = {"BOOGIE": str(wrapper), "LLMLANG_REAL_BOOGIE": str(args.boogie), "Z3": str(args.z3),
               "LLMLANG_BPL_CAPTURE": scratch}
        try:
            with patch.dict(os.environ, env), server(args.server, directory / "server") as client:
                results = variants(client, directory, args, args.captured)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "python": platform.python_version(),
        "tools_sha256": {name: digest(getattr(args, name)) for name in ("server", "boogie", "z3")},
        "sources_sha256": {path.name: digest(path) for path in (Path(__file__), wrapper)},
        "tools_version": {name: subprocess.check_output([getattr(args, name), opt], text=True).strip()
                          for name, opt in (("boogie", "/version"), ("z3", "--version"))},
        "results": results,
    }, indent=2))


if __name__ == "__main__":
    main()
