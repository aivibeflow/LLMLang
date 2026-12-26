"""Exercise exact frozen application records through immutable LLMLang reader versions."""
import ast
from ctypes import CDLL, c_int64
from hashlib import file_digest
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
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_text())
BODIES = json.loads((HERE / "bodies.json").read_text())
SOURCE = HERE.parent / "cases/POB-021.json"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
SUITE = "draft/build/server/tests"
INPUTS = tuple(product(PLAN["payload_domain"]["lengths"], PLAN["payload_domain"]["packed_little_endian_octets"]))
SIGNATURE = "(len: I64, raw: I64) -> I64"
OLD = {"read": "read_old", "relay": "relay_old"}
NEW = {"read": "read_new", "relay": "relay_new", "materialize": "materialize"}
sys.path.insert(0, str(ROOT / SUITE))
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

def formula(text):
    """Read only the arithmetic and Boolean fragment used in the submitted query."""
    text = re.sub(r"!(?!=)", " not ", text.replace("&&", " and ").replace("||", " or "))
    tree = ast.parse(text.strip(), mode="eval")
    allowed = (ast.Expression, ast.Name, ast.Load, ast.Constant, ast.UnaryOp, ast.Not, ast.USub,
               ast.BinOp, ast.Add, ast.Sub, ast.Mult, ast.Compare, ast.Eq, ast.NotEq, ast.Lt,
               ast.LtE, ast.Gt, ast.GtE, ast.BoolOp, ast.And, ast.Or)
    assert all(isinstance(node, allowed) for node in ast.walk(tree)), text
    return compile(tree, "<restricted Boogie formula>", "eval")


def statements(body):
    """Decode each emitted statement without importing the Toolchain lowerer."""
    parsed = []
    for source in body.splitlines():
        line = source.strip()
        if not line:
            continue
        if line == "} else {":
            parsed.append(("else", None))
        elif line == "}":
            parsed.append(("end", None))
        elif line in ("return;", "assert false;"):
            parsed.append((line, None))
        elif re.fullmatch(r"var tmp_\d+: int;", line):
            continue
        elif match := re.fullmatch(r"if \((.+)\) \{ result_error := 1; return; \}", line):
            parsed.append(("overflow-if", formula(match[1])))
        elif match := re.fullmatch(r"if \((.+)\) \{", line):
            parsed.append(("if", formula(match[1])))
        elif match := re.fullmatch(r"(result_value|result_error|tmp_\d+) := (.+);", line):
            parsed.append(("set", (match[1], formula(match[2]))))
        else:
            raise AssertionError(("unknown body statement", line))
    return parsed


def execute_model(program, n, d):
    """Evaluate the captured control flow and retain separate language error and value slots."""
    env = {"arg_0": n, "arg_1": d}
    active = [True]
    for operation, argument in program:
        if operation == "if":
            active.append(active[-1] and eval(argument, {"__builtins__": {}}, env))
        elif operation == "else":
            active[-1] = active[-2] and not active[-1]
        elif operation == "end":
            active.pop()
        elif active[-1]:
            if operation == "set":
                target, expression = argument
                env[target] = eval(expression, {"__builtins__": {}}, env)
            elif operation == "overflow-if":
                if eval(argument, {"__builtins__": {}}, env):
                    return env["result_value"], 1
            elif operation == "return;":
                return env["result_value"], env["result_error"]
            else:
                raise AssertionError(("unreachable end", n, d))
    raise AssertionError(("no return", n, d))




def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def expected(key, length, number):
    """Define the writer record and select the reader policy on independent Python bytes."""
    full = number.to_bytes(2, "little")
    if any(full[length:]):
        return -1
    packet = full[:length]
    old = key.endswith("_old")
    if old and len(packet) != 1:
        return -1
    if key == "read_old":
        return 4 + packet[0]
    if key == "read_new":
        enabled = bool(packet[1]) if len(packet) == 2 else True
        return 2 * packet[0] + enabled
    if key == "materialize" and len(packet) == 1:
        packet += b"\x01"
    return 512 * len(packet) + int.from_bytes(packet, "little")


def domain_rules():
    return ["1 <= len <= 2", "(raw == 0 or raw == 1 or raw == 256 or raw == 257)"]


def make_contract(key, guarantee):
    return {"op": "put_contract", "id": key, "rules": [
        *({"kind": "requires", "predicate": term} for term in domain_rules()),
        {"kind": "ensures", "predicate": guarantee},
    ]}


def provider_rule(key):
    return " or ".join(f"(len == {length} and raw == {wire} and result == {expected(key, length, wire)})"
                       for length, wire in INPUTS)


def binding(api, implementation, previous=None):
    return {"op": "bind", "interface": api, "implementation": local(implementation), "expected_implementation": previous}


def functions(label, key, api=None, previous=None, existing_contract=None):
    implementation = label + "_impl"
    public = label + "_public"
    provider = label + "_provided"
    # Strong body relations are exact per reader version. The public range is shared across revisions.
    operations = []
    if not existing_contract:
        operations.append(make_contract(provider, provider_rule(key)))
    operations.append({"op": "put_function", "id": implementation, "signature": SIGNATURE,
                       "canonical_body": BODIES["truthiness" if existing_contract else key],
                       "provided_contract": existing_contract or local(provider)})
    if api:
        operations.append(binding(api, implementation, previous))
    else:
        maximum = 5 if label == "read" else 1281
        operations.extend([
            make_contract(public, f"-1 <= result <= {maximum}"),
            {"op": "put_interface", "id": label + "_api", "name": label, "public_contract": local(public)},
            binding(local(label + "_api"), implementation),
            {"op": "put_export", "interface": local(label + "_api"),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob021_" + label}},
        ])
    return operations


def set_version(value, prior):
    return {"op": "set_version", "version": value, "expected_version": prior}


def apply(client, workspace, label, ops):
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"], label, ops))


def author_old(client):
    workspace = client.call("create_package", {"name": "pob021_reader", "language_version": "2.5.8.1.1"})
    return apply(client, workspace, "old-reader", [set_version("1", None), *functions("read", "read_old"),
                                                   *functions("relay", "relay_old")])


def author_new(client, snapshot, ids):
    workspace = client.call("open_workspace", {"snapshot_id": snapshot["snapshot_id"]})
    return apply(client, workspace, "new-reader", [set_version("2", "1"),
        *(row for name in ("read", "relay") for row in functions(name, NEW[name], ids[name + "_api"], ids[name + "_impl"])),
        *functions("materialize", "materialize"),
    ])


def inspect(client, address, ids, shapes, mutant=False):
    tables = client.call("inspect_spg", address)["tables"]
    selected = {}
    for label, key in shapes.items():
        implementation = ids[label + "_impl"]
        public = ids[label + "_public"]
        provider = ids[label + "_provided"]
        interface = ids[label + "_api"]
        function = tables["functions"][implementation]
        changed = mutant and label == "read"
        assert function["canonicalBody"] == BODIES["truthiness" if changed else key]
        assert function["providedContractHash"] == provider
        assert tables["interfaces"][interface]["publicContractHash"] == public
        binding_row, = [row for row in tables["bindings"].values() if row["interfaceHash"] == interface]
        assert binding_row["implHash"] == implementation
        observed = {row["predicate"]["expression"] for row in tables["contract_rules"].values()
                    if row["contractHash"] == provider}
        assert observed == {*domain_rules(), provider_rule(key)}
        maximum = 5 if label == "read" else 1281
        public_rules = {row["predicate"]["expression"] for row in tables["contract_rules"].values()
                        if row["contractHash"] == public}
        assert public_rules == {*domain_rules(), f"-1 <= result <= {maximum}"}
        selected[label] = {"implementation": implementation, "interface": interface, "provider": provider,
                           "public": public, "program": function["canonicalBody"]}
    return selected


def capture_route(client, change, subjects, shapes, scratch, destination, label):
    verification = client.call("verify_workspace", scope(change))["report"]
    report = verification["report"]
    witness = report["boogie_source_sha256"]
    wire = scratch / (witness + ".bpl")
    assert digest(wire) == witness
    text = wire.read_text()
    (destination / (label + ".bpl")).write_bytes(wire.read_bytes())
    outcomes = {}
    for name, key in shapes.items():
        subject = subjects[name]
        contexts = report["identities"]
        check, = [item for item in report["checks"] if contexts[item["function"]]["implementation_hash"] == subject["implementation"]
                  and contexts[item["function"]]["required_or_public_contract_hash"] == subject["public"]]
        assert contexts[check["function"]]["provided_contract_hash"] == subject["provider"]
        assert contexts[check["function"]]["required_or_public_contract_hash"] == subject["public"]
        raw_body = text.split("procedure " + check["body_procedure"] + "(", 1)[1]
        header, procedure = raw_body.split("\n{\n", 1)
        body = procedure.split("\n}\n", 1)[0]
        ensures = [line.strip()[8:-1] for line in header.splitlines() if line.strip().startswith("ensures ")]
        assert len(ensures) == 2
        relation = formula(ensures[1])
        preconditions = [formula(line.strip()[9:-1]) for line in header.splitlines()
                         if line.strip().startswith("requires ")]
        assert len(preconditions) == 2
        refinement = text.split("procedure " + check["refinement_procedure"] + "(", 1)[1].split("\n}\n", 1)[0]
        public_match, = re.findall(r'assert \{:msg "provider weakens public guarantees"\} (.+);', refinement)
        required_match, = re.findall(r'assert \{:msg "provider strengthens public preconditions"\} (.+);', refinement)
        public_predicate = formula(public_match)
        required_predicate = formula(required_match)
        for length, number in product(range(4), (-1, 0, 1, 2, 255, 256, 257, 258)):
            args = {"arg_0": length, "arg_1": number}
            assert all(eval(test, {"__builtins__": {}}, args) for test in preconditions) == ((length, number) in INPUTS)
            assert eval(required_predicate, {"__builtins__": {}}, args) == ((length, number) in INPUTS)
        program = statements(body)
        values = []
        for length, number in INPUTS:
            value, error = execute_model(program, length, number)
            want = expected(key, length, number)
            arg = {"arg_0": length, "arg_1": number, "result_error": 0}
            assert eval(public_predicate, {"__builtins__": {}}, dict(arg, result_value=want))
            assert all(eval(relation, {"__builtins__": {}}, dict(arg, result_value=v)) == (v == want)
                       for v in range(-1, 1282))
            violates = name == "read" and label == "truthiness" and length == 2 and number < 256
            assert error == 0 and (value != want) == violates
            if violates:
                assert value == want + 1
            values.append([length, number, want, value])
        assert check["refinement"] == "verified"
        outcomes[name] = {"body": check["body"], "refinement": check["refinement"],
                          "body_procedure": check["body_procedure"], "rows": values}
        if name == "read" and label == "truthiness":
            counter, = check["body_counterexamples"]
            assert counter["arguments"]["len"] == 2 and counter["arguments"]["raw"] in (0, 1)
            assert counter["status"] == "confirmed-source"
            assert counter["observed_outcome"] == {"error": None, "value": 2 * counter["arguments"]["raw"] + 1}
            outcomes[name]["witness"] = counter
    return {"body_observations": len(shapes) * len(INPUTS),
            "ok": verification["ok"], "status": report["status"], "wire_sha256": witness, "checked": outcomes}


def unpack(result):
    size, wire = divmod(result, 512)
    return wire.to_bytes(size, "little")


def native(client, snapshots):
    """Exercise both immutable readers and their round trips through ordinary C exports."""
    observed = []
    for optimize in PLAN["optimize"]:
        options = {"target": PLAN["target"], "artifact_kind": "c_shared", "optimize": optimize}
        migrated = {}
        pair = {}
        for tag, shapes, snapshot in (("new", NEW, snapshots[1]), ("old", OLD, snapshots[0])):
            built = client.call("build_package", options | {"snapshot_id": snapshot["snapshot_id"]})
            assert built["verification_status"] == "unchecked"
            artifact = Path(built["artifact"])
            try:
                dll = CDLL(str(artifact))
                entry = {name: getattr(dll, "llmlang_c_pob021_" + name) for name in shapes}
                assert (getattr(dll, "llmlang_c_pob021_materialize", None) is not None) == (tag == "new")
                for fn in entry.values():
                    fn.argtypes, fn.restype = (c_int64, c_int64), c_int64
                rows = []
                for length, number in INPUTS:
                    want = {name: expected(rules, length, number) for name, rules in shapes.items()}
                    result = {name: fn(length, number) for name, fn in entry.items()}
                    assert result == want, (tag, result, want)
                    row = {"input": [length, number], "results": result}
                    if result["relay"] != -1:
                        packet = unpack(result["relay"])
                        assert packet == number.to_bytes(2, "little")[:length]
                        assert entry["read"](len(packet), int.from_bytes(packet, "little")) == result["read"]
                        row["relay_bytes"] = packet.hex()
                    if tag == "new" and result["materialize"] != -1:
                        canonical = unpack(result["materialize"])
                        assert len(canonical) == 2
                        assert entry["read"](2, int.from_bytes(canonical, "little")) == result["read"]
                        assert unpack(entry["materialize"](2, int.from_bytes(canonical, "little"))) == canonical
                        migrated[(length, number)] = canonical
                        row["materialized_bytes"] = canonical.hex()
                    rows.append(row)
                if tag == "old":
                    for packet in migrated.values():
                        assert entry["read"](len(packet), int.from_bytes(packet, "little")) == -1
                pair[tag] = {"artifact_sha256": digest(artifact), "rows": rows,
                             "materialized_packets_refused": len(migrated) if tag == "old" else 0}
            finally:
                artifact.unlink()
        observed.append({"optimize": optimize, "readers": pair})
    return observed


def study(client, scratch, output):
    old = author_old(client)
    old_ids = old["identities"]
    old_subjects = inspect(client, {"workspace_id": old["workspace_id"]}, old_ids, OLD)
    old_route = capture_route(client, old, old_subjects, OLD, scratch, output, "v1")
    assert old_route["ok"] and old_route["status"] == "VERIFIED"
    prior = client.call("commit_workspace", scope(old))

    new = author_new(client, prior, old_ids)
    new_ids = old_ids | new["identities"]
    new_subjects = inspect(client, {"workspace_id": new["workspace_id"]}, new_ids, NEW)
    assert all(old_subjects[key]["interface"] == new_subjects[key]["interface"]
               and old_subjects[key]["public"] == new_subjects[key]["public"]
               and old_subjects[key]["implementation"] != new_subjects[key]["implementation"] for key in OLD)
    new_route = capture_route(client, new, new_subjects, NEW, scratch, output, "v2")
    assert new_route["ok"] and new_route["status"] == "VERIFIED"
    current = client.call("commit_workspace", scope(new))

    next_ws = client.call("open_workspace", {"snapshot_id": current["snapshot_id"]})
    mutant = apply(client, next_ws, "truthiness", [set_version("3", "2"),
                   *functions("read", "read_new", new_ids["read_api"], new_ids["read_impl"], new_ids["read_provided"])])
    changed = inspect(client, {"workspace_id": mutant["workspace_id"]}, new_ids | mutant["identities"], NEW, mutant=True)
    fault_route = capture_route(client, mutant, changed, NEW, scratch, output, "truthiness")
    refused = client.call("commit_workspace", scope(mutant), succeeds=False)
    assert not fault_route["ok"] and fault_route["status"] == "REJECTED" and refused["code"] == "VerificationFailed"
    for saved, selected, ids, policies in ((prior, old_subjects, old_ids, OLD), (current, new_subjects, new_ids, NEW)):
        loaded = client.call("import_package", {"path": saved["package_path"]})
        assert loaded["snapshot_id"] == saved["snapshot_id"]
        assert inspect(client, {"snapshot_id": saved["snapshot_id"]}, ids, policies) == selected
    return {"earlier": {"snapshot": prior["snapshot_id"], "subjects": old_subjects, "proof": old_route},
            "revised": {"snapshot": current["snapshot_id"], "subjects": new_subjects, "proof": new_route},
            "control": {"subjects": changed, "proof": fault_route, "disposition": refused["code"]},
            "native": native(client, (prior, current))}


def main():
    output = Path(sys.argv[1]).resolve()
    output.mkdir(exist_ok=True)
    binary = Path(os.environ["LLMLANG_SERVER_RESEARCH"])
    assert digest(binary) == PLAN["server_sha256"]
    paths = (SOURCE.relative_to(ROOT).as_posix(), CAPTURE, f"{SUITE}/mcp_e2e.py", f"{SUITE}/mcp_test_daemon.py",
             "draft/build/server/mcp_client.py")
    for path in paths:
        assert (ROOT / path).read_bytes() == subprocess.check_output(
            ["git", "-C", ROOT, "show", f"{PLAN['baseline']}:{path}"])
    assert not subprocess.check_output(["git", "-C", ROOT, "diff", "--name-only", PLAN["server_source"], PLAN["baseline"],
                                       "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    tools = {name: digest(Path(os.environ[name])) for name in ("BOOGIE", "Z3")}
    with TemporaryDirectory(prefix="llmlang-pob021-") as folder:
        scratch = Path(folder)
        try:
            with patch.dict(os.environ, {"BOOGIE": str(ROOT / CAPTURE), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
                                         "LLMLANG_BPL_CAPTURE": folder, "TMPDIR": folder}):
                with server(binary, scratch / "catalog") as client:
                    evidence = study(client, scratch, output)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"case_sha256": digest(SOURCE), "server_sha256": digest(binary),
                      "verifiers": tools, "python": sys.version.split()[0], "result": evidence}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
