"""Bind the maintained F80 source, ordinary solver requests and native artifact observations."""

import argparse
import ast
from collections import Counter
from gzip import compress
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
TESTS = "draft/build/server/tests"
SOURCE = "draft/src/server/upgrade/f80_copysign.llm"
PINS = {
    "server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
    "solver": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c",
    "rustc": "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed",
}
HIGH = 1 << 63
SIGN = 1 << 15
MAX_EXPONENT = SIGN - 1
WORDS = ((0, 0), (0, 1), (0, HIGH-1), (1, HIGH), (0x3fff, HIGH),
         (0x4000, HIGH|0x12345), (0x7ffe, 2*HIGH-1), (MAX_EXPONENT, HIGH),
         (MAX_EXPONENT, HIGH|1), (MAX_EXPONENT, HIGH|(HIGH>>1)|0x1234))
TIMEOUT = re.compile(rb"(?m)^\(set-option :timeout ([0-9]+)\)$")


def digest(raw):
    return sha256(raw).hexdigest()


def pinned(args):
    extra = json.loads((HERE / "loaded-scope.json").read_bytes())["pins"]
    assert digest(args.objdump.read_bytes()) == extra["objdump"]
    for key, sha in PINS.items():
        assert digest(getattr(args, key).read_bytes()) == sha
    for name, sha in PLAN["inputs"].items():
        original = subprocess.check_output(
            ["git", "-C", args.checkout, "show", f"{PLAN['baseline']}:{name}"], timeout=15
        )
        assert original == (args.checkout / name).read_bytes() and digest(original) == sha
    changes = subprocess.check_output(
        ["git", "-C", args.checkout, "diff", "--name-only", PLAN["server_source"], PLAN["baseline"], "--",
         "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"], timeout=15
    )
    assert not changes
    selector = ast.parse((args.checkout / TESTS / "mcp_e2e.py").read_text())
    numeric, = [node for node in selector.body if isinstance(node, ast.FunctionDef) and node.name == "exercise_numeric"]
    calls = [node.lineno for node in ast.walk(numeric) if isinstance(node, ast.Call)
             and isinstance(node.func, ast.Attribute) and node.func.attr == "scenario"
             and isinstance(node.args[0], ast.Name) and node.args[0].id == "check_f80_copysign"]
    line, = calls
    return line


def pack(word):
    exponent, significand = word
    assert bool(exponent & MAX_EXPONENT) == bool(significand & HIGH), word
    return significand.to_bytes(8, "little") + exponent.to_bytes(2, "little")


def corpus():
    rows = []
    for exponent, first_sign, second_sign in product(range(SIGN), (0, SIGN), (0, SIGN)):
        payload = 1 if exponent == 0 else (HIGH if exponent == MAX_EXPONENT else HIGH | exponent)
        rows.append(((exponent | first_sign, payload), (second_sign, 0)))
    strata = [(exponent | sign, payload) for exponent, payload in WORDS for sign in (0, SIGN)]
    rows.extend(product(strata, repeat=2))
    return b"".join(pack(magnitude) + pack(sign) for magnitude, sign in rows)


def query_slice(logs, marks, label, target):
    segments = []
    exact = []
    for path in sorted(logs.iterdir()):
        data = path.read_bytes()[marks.get(path, 0):]
        if not data.strip():
            continue
        exact.append(data)
        for part in re.split(rb"(?m)^\(reset\)\n", data)[1:]:
            script, sep, _ = part.partition(b"(check-sat)\n")
            if not sep:
                continue
            script = TIMEOUT.sub(b"(set-option :timeout 5000)", script) + sep
            segments.append(digest(script))
    normalized = lambda script: TIMEOUT.sub(b"(set-option :timeout 5000)", script)
    exact.sort(key=normalized)
    for ordinal, raw in enumerate(exact):
        (target / f"{label}-{ordinal}.smt2.gz").write_bytes(compress(raw, mtime=0))
    return {"checks": dict(sorted(Counter(segments).items())),
            "wire_sha256": [digest(raw) for raw in exact],
            "normalized_wire_sha256": [digest(normalized(raw)) for raw in exact]}


def report(reply):
    group = reply.get("verification", reply)
    body = group.get("report", {}).get("report", {})
    return {"status": body.get("status"), "floating_checks": body.get("floating_checks", []),
            "solver": body.get("floating_solver"), "failures": group.get("failures", [])}


def native(args, client, published, scratch):
    vectors = corpus()
    probe_source = (HERE / "probe.rs").read_text()
    receipt = []
    for level in (0, 3):
        built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                              "optimize": level == 3})
        export = built["exports"]["f80_sign_copy.copy_sign"]
        assert re.fullmatch(r"[A-Za-z_][A-Za-z_0-9]*", export)
        artifact = Path(built["artifact"])
        assert artifact.is_file()
        source = scratch / "probe.rs"
        source.write_text(probe_source.replace("SELECTED_EXPORT", export))
        binary = scratch / "observer"
        subprocess.run([args.rustc, "--edition=2021", "-C", f"opt-level={level}", "--extern",
                        f"llmlang_native={artifact}", source, "-o", binary], check=True, timeout=30)
        table = subprocess.check_output([args.objdump, "-t", binary], text=True, timeout=15)
        symbols = [line.split()[-1] for line in table.splitlines()
                   if line.split() and ".text" in line.split() and export in line.split()[-1]]
        instructions = []
        if len(symbols) == 1:
            symbol, = symbols
            disassembly = subprocess.check_output(
                [args.objdump, "-d", "--insn-width=16", f"--disassemble={symbol}", binary], text=True, timeout=15
            )
            pattern = re.compile(r"^\s*([a-f0-9]+):\s+([a-f0-9 ]+)\t(.+)$", re.M)
            raw_instructions = pattern.findall(disassembly)
            if raw_instructions:
                first = int(raw_instructions[0][0], 16)
                instructions = [
                    {"offset": int(address, 16) - first, "bytes": bytes.fromhex(encoded).hex(), "operation": op}
                    for address, encoded, op in raw_instructions
                ]
        name_op = f"instructions-O{level}.json"
        (args.output / name_op).write_text(json.dumps({"symbols": symbols, "instructions": instructions}, indent=2) + "\n")
        output = subprocess.check_output([binary], input=vectors, timeout=15)
        assert len(output) == len(vectors) // 2
        name = f"native-O{level}.gz"
        (args.output / name).write_bytes(compress(output, mtime=0))
        receipt.append({"level": level, "output_file": name, "artifact_sha256": digest(artifact.read_bytes()),
                        "reader_sha256": digest(binary.read_bytes()), "output_sha256": digest(output),
                        "input_sha256": digest(vectors), "native_cases": len(output) // 10,
                        "export": export, "build_verification_status": built["verification_status"],
                        "probe_source_sha256": digest(source.read_bytes()), "instruction_file": name_op,
                        "instruction_digest": digest((args.output / name_op).read_bytes())})
    return receipt


def ordinary(args):
    from f80_copysign_target import check_f80_copysign
    from mcp_e2e import TestSession, read_object, server, shutdown_suite_daemons
    from package_certificates_target import traced_z3

    with TemporaryDirectory(prefix="f80-copysign-") as temporary:
        work = Path(temporary)
        with patch.dict(os.environ, {"RUSTC": str(args.rustc), "Z3": str(args.solver)}):
            proxy, logs = traced_z3(work)
            actual = TestSession.call
            authoring = []
            verify = []
            published = None
            correct = None

            def observe(client, method, parameters, **kwargs):
                nonlocal published, correct
                starts = {path: path.stat().st_size for path in logs.iterdir()}
                result = actual(client, method, parameters, **kwargs)
                if method == "apply_change_set":
                    label = parameters["idempotency_key"]
                    ops = [row for row in parameters["operations"] if row["op"] in ("put_function", "put_contract")]
                    authoring.append({"label": label, "ops": ops, "identities": result.get("identities"),
                                      "error": result.get("code"), "diagnostic": result.get("message")})
                    if label == "f80_sign_copy":
                        correct = result
                elif method in ("verify_workspace", "commit_workspace"):
                    label = ("verified-reference" if method == "verify_workspace" else
                             "published-reference" if result.get("snapshot_id") else "refused-mutants")
                    obligations = []
                    for run_id in result.get("run_ids", []):
                        root = f"llmlang://workspace/{parameters['workspace_id']}/object"
                        run = read_object(client, f"{root}/verification_runs/{run_id}")["row"]
                        obligation = read_object(client, f"{root}/verification_obligations/{run['obligation_hash']}")["row"]
                        obligations.append({"obligation": obligation, "status": run["status"],
                                            "certificate": run.get("certificate")})
                    verify.append({"label": label, "error": result.get("code"),
                                   "report": report(result), "obligations": obligations,
                                   "wires": query_slice(logs, starts, label, args.output)})
                    if result.get("snapshot_id"):
                        published = result
                return result

            try:
                with patch.dict(os.environ, {"Z3": str(proxy)}):
                    with server(args.server, work / "state", timeout=120) as client:
                        with patch.object(TestSession, "call", observe):
                            check_f80_copysign(client)
                        assert correct and published
                        spg = client.call("inspect_spg", {"snapshot_id": published["snapshot_id"]})["tables"]
                        subject = spg["functions"][correct["identities"]["copy_sign"]]
                        assert subject["canonicalBody"] == (args.checkout / SOURCE).read_text().strip()
                        observations = native(args, client, published, work)
                return {"authoring": authoring, "checks": verify, "stored_subject": subject,
                        "snapshot": published["snapshot_id"], "artifacts": observations}
            finally:
                shutdown_suite_daemons()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "solver", "rustc", "objdump", "output"):
        parser.add_argument(name, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    line = pinned(args)
    args.output.mkdir(exist_ok=True, parents=True)
    sys.path.insert(0, str(args.checkout / TESTS))
    receipt = ordinary(args)
    print(json.dumps({"baseline": PLAN["baseline"], "tools": PINS, "required_selector_line": line,
                      "ordinary": receipt}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
