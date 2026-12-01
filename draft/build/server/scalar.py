"""Bridge the server's scalar package rows to the existing frontend and verifier."""

from collections import defaultdict
import hashlib
import json
import keyword
import os
from pathlib import Path
import shutil
import subprocess
import sys

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from draft.build.server.scalar_verification import contract, frontend, verify

TYPES = {kind: kind for kind in frontend.INTEGER_TYPES} | {"i64": "int", "bool": "bool"}
CONTRACT_TYPES = {kind: kind.upper() for kind in TYPES} | {"bool": "Bool"}
OPERATORS = {*frontend.ARITHMETIC_OPERATORS.values(), *frontend.COMPARISON_OPERATORS.values()}
CALL_FIELDS = {"callee_impl_hash", "required_contract_hash", "arguments"}


def identifier(value):
    if (
        not isinstance(value, str)
        or not frontend.IDENTIFIER.fullmatch(value)
        or keyword.iskeyword(value)
        or value.startswith("builtin__")
    ):
        raise ValueError(f"invalid scalar identifier {value!r}")
    return value


def signature(value):
    if (
        not isinstance(value, dict)
        or value.keys() != {"params", "result"}
        or not isinstance(value["params"], list)
        or value["result"] not in TYPES
    ):
        raise ValueError("expected a scalar signature with params and result")
    parameters = []
    seen = set()
    for pair in value["params"]:
        if not isinstance(pair, list) or len(pair) != 2 or pair[1] not in TYPES:
            raise ValueError("expected [name, scalar_type] in signature")
        name = identifier(pair[0])
        if name in seen:
            raise ValueError(f"duplicate parameter {name!r}")
        seen.add(name)
        parameters.append((name, pair[1]))
    return parameters, value["result"]


def clauses(rows):
    declarations = set()
    requirements, guarantees = [], []
    error_guards = defaultdict(list)
    for row in rows:
        kind = row["kind"]
        label = row.get("error_label")
        predicate = row.get("predicate")
        if row.get("check_boundary") is not None:
            raise ValueError("state contract check boundaries are outside the scalar profile")
        if kind == "conversion_check":
            continue
        if kind == "error_declaration" and isinstance(label, str) and predicate is None:
            if label in declarations:
                raise ValueError(f"duplicate error declaration {label!r}")
            declarations.add(label)
            continue
        if type(predicate) is bool:
            predicate = str(predicate)
        if not isinstance(predicate, str):
            raise ValueError("a scalar contract predicate must be a string or Bool")
        if kind == "requires" and label is None:
            requirements.append(predicate)
        elif kind == "ensures" and label is None:
            guarantees.append(predicate)
        elif kind == "error_guard" and isinstance(label, str):
            error_guards[label].append(predicate)
        else:
            raise ValueError(f"invalid scalar contract rule {kind!r}")
    if error_guards.keys() - declarations:
        raise ValueError("error guard references an undeclared error")
    return requirements, guarantees, {
        name: sorted(error_guards[name]) for name in sorted(declarations)
    }


def by_hash(tables, table, field):
    index = {}
    for row in tables[table].values():
        key = row[field]
        if key in index:
            raise ValueError(f"duplicate {field} in {table}")
        index[key] = row
    return index


def read_contracts(tables):
    by_contract = defaultdict(list)
    for row in tables["contract_rules"].values():
        by_contract[row["contract_hash"]].append(row)
    contracts = by_hash(tables, "contracts", "contract_hash")
    if by_contract.keys() - contracts.keys():
        raise ValueError("contract rule references a missing function contract")
    return {identity: by_contract[identity] for identity in contracts}


def instantiate(contracts, identity, implementation, params, result):
    if identity not in contracts:
        raise ValueError(f"missing function contract {identity}")
    try:
        requires, ensures, errors = clauses(contracts[identity])
        return contract.parse_contract({
            "parameters": {name: CONTRACT_TYPES[kind] for name, kind in params},
            "returns": CONTRACT_TYPES[result],
            "requires": sorted(requires),
            "ensures": sorted(ensures),
            "errors": errors,
        })
    except ValueError as error:
        raise ValueError(f"contract {identity} on implementation {implementation}: {error}") from error


def call_pins(node):
    if isinstance(node, dict):
        if node.keys() != CALL_FIELDS:
            raise ValueError("a scalar call requires exact callee and contract pins and arguments")
        yield node["callee_impl_hash"], node["required_contract_hash"]
        yield from call_pins(node["arguments"])
    elif isinstance(node, list):
        for child in node:
            yield from call_pins(child)


def check_conversion_modes(body, rules):
    declared = {}
    for rule in rules:
        if rule["kind"] != "conversion_check":
            continue
        binding, level = (rule["predicate"][key] for key in ("binding", "level"))
        if binding in declared:
            raise ValueError(f"duplicate conversion_check for {binding!r}")
        declared[binding] = level

    explicit = {}
    def collect(statements):
        for statement in statements:
            match statement:
                case ["let", binding, ["integer_conversion", _, "runtime" | "disable" as level, _, _, _]]:
                    if binding in explicit:
                        raise ValueError(f"explicit conversion binding {binding!r} must be unique")
                    explicit[binding] = level
                case ["if", _, yes, no]:
                    collect(yes)
                    collect(no)
    collect(body)
    if explicit != declared:
        raise ValueError(f"explicit integer conversions must match provided conversion_check rules (code: {explicit}, contract: {declared})")
    if "runtime" in explicit.values() and not any(
        rule["kind"] == "error_declaration" and rule.get("error_label") == "ArithmeticOverflow"
        for rule in rules
    ):
        raise ValueError("a runtime integer conversion must declare ArithmeticOverflow in its provided contract")


def expression(node, aliases):
    match node:
        case {"callee_impl_hash": callee, "required_contract_hash": required,
              "arguments": list(arguments)} if node.keys() == CALL_FIELDS:
            name = aliases[callee, required]
            args = ", ".join(expression(child, aliases) for child in arguments)
            return f"{name}({args})"
        case ["integer_conversion", target, mode, int(line), int(column), value]:
            return f"integer_conversion({expression(value, aliases)}, {target!r}, {mode!r}, {line}, {column})"
        case ["i64", value] if type(value) is int and frontend.MIN_I64 <= value <= frontend.MAX_I64:
            return str(value)
        case [kind, value] if kind in frontend.INTEGER_TYPES and type(value) is int:
            low, high = frontend.INTEGER_TYPES[kind]
            if low <= value <= high:
                return f"{kind}({value})"
            raise ValueError(f"integer literal outside {kind} range")
        case ["bool", value] if type(value) is bool:
            return str(value)
        case ["var", name]:
            return identifier(name)
        case ["bin", operator, left, right] if operator in OPERATORS:
            return f"({expression(left, aliases)} {operator} {expression(right, aliases)})"
        case _:
            raise ValueError(f"invalid scalar expression {node!r}")


def block(nodes, aliases, depth=1):
    if not isinstance(nodes, list) or not nodes:
        raise ValueError("expected a nonempty scalar body or then branch")
    indent = "    " * depth
    lines = []
    for statement in nodes:
        match statement:
            case ["let", name, value]:
                lines.append(indent + f"{identifier(name)} = {expression(value, aliases)}")
            case ["return", value]:
                lines.append(indent + f"return {expression(value, aliases)}")
            case ["fail", name] if name in frontend.ERROR_NAMES:
                lines.append(indent + f"return builtin__fail({json.dumps(name)})")
            case ["if", condition, yes, list(no)]:
                lines.append(indent + f"if {expression(condition, aliases)}:")
                lines.extend(block(yes, aliases, depth + 1))
                if no:
                    lines.append(indent + "else:")
                    lines.extend(block(no, aliases, depth + 1))
            case _:
                raise ValueError(f"invalid scalar statement {statement!r}")
    return lines


def view_package(package, version_hash):
    tables = package["tables"]
    functions = by_hash(tables, "functions", "impl_hash")
    interfaces = by_hash(tables, "interfaces", "interface_hash")
    contracts = read_contracts(tables)
    pairs = {
        (identity, row["provided_contract_hash"]) for identity, row in functions.items()
    }
    calls = set()
    for caller, row in functions.items():
        provided = row["provided_contract_hash"]
        check_conversion_modes(row["canonical_body"], contracts.get(provided, ()))
        for callee, required in call_pins(row["canonical_body"]):
            pairs.add((callee, required))
            calls.add((caller, callee, required))

    for row in tables["verification_obligations"].values():
        if row["kind"] == "call_compatibility" and row["callee_impl_hash"] in functions:
            pairs.add((row["callee_impl_hash"], row["caller_required_contract_hash"]))

    export_names = {}
    for row in tables["bindings"].values():
        interface = interfaces[row["interface_hash"]]
        pair = (row["impl_hash"], interface["public_contract_hash"])
        pairs.add(pair)
        if version_hash == row["version_hash"]:
            name = interface["name"]
            if export_names.setdefault(name, row["interface_hash"]) != row["interface_hash"]:
                raise ValueError(f"multiple revisions of export {name!r} in selected version")

    aliases = {pair: f"function_{index}" for index, pair in enumerate(sorted(pairs))}
    definitions = {}
    instances = defaultdict(dict)
    provided_hashes = {}
    source = []
    for (identity, required), alias in aliases.items():
        if identity not in functions:
            raise ValueError(f"missing scalar implementation {identity}")
        row = functions[identity]
        provided = row["provided_contract_hash"]
        params, result = signature(row["typed_signature"])
        typed = instances[identity]
        for pin in (required, provided):
            if pin not in typed:
                typed[pin] = instantiate(contracts, pin, identity, params, result)
        definitions[alias] = {"provided": typed[provided], "public": typed[required]}
        provided_hashes[alias] = contract.contract_hash(typed[provided])
        formals = ", ".join(f"{name}: {TYPES[value_type]}" for name, value_type in params)
        source.append(f"def {alias}({formals}) -> {TYPES[result]}:")
        source.extend(block(row["canonical_body"], aliases))

    if source:
        program = frontend.parse(
            "\n".join(source) + "\n", provided_contract_hashes=provided_hashes,
        )
    else:
        program = {"schema": frontend.SCHEMA, "functions": {}}
    return program, definitions, aliases, functions, calls, instances


def scalar_handle(request):
    action = request["action"]
    if action not in {"validate", "verify"}:
        return {"ok": False, "code": "InvalidArguments", "message": "unknown scalar action"}
    program, definitions, aliases, functions, calls, instances = view_package(
        request["package"], request.get("version_hash"),
    )
    entry_identity = request.get("entry_impl_hash")
    if entry_identity is not None:
        target = functions.get(entry_identity)
        if target is None or signature(target["typed_signature"])[0]:
            raise ValueError("an executable entry point must be a parameterless scalar implementation")
    if action == "validate":
        return {"ok": True}
    if not functions:
        return {"ok": False, "code": "ValidationFailed", "message": "package contains no functions"}

    report = verify.verify(
        program, definitions, boogie=os.environ.get("BOOGIE", "boogie"),
        z3=os.environ.get("Z3"), timeout=30,
    )
    report["contract_ir"] = {
        implementation: {identity: value.to_ir() for identity, value in sorted(typed.items())}
        for implementation, typed in sorted(instances.items())
    }
    report["identities"] = {
        alias: {
            "implementation_hash": implementation,
            "required_or_public_contract_hash": required,
            "provided_contract_hash": functions[implementation]["provided_contract_hash"],
        }
        for (implementation, required), alias in aliases.items()
    }
    report["calls"] = [
        {
            "caller_impl_hash": caller, "callee_impl_hash": callee,
            "required_contract_hash": required,
        }
        for caller, callee, required in sorted(calls)
    ]
    for check in report["checks"]:
        for failure in check.get("body_counterexamples", ()):
            if failure.get("kind") == "narrowing-range":
                impl = report["identities"][check["function"]]["implementation_hash"]
                failure["caller_requirements"] = [
                    call for call in report["calls"] if call["caller_impl_hash"] == impl
                ]
    if report["status"] == "VERIFIED":
        return {"ok": True, "report": report}
    return {
        "ok": False, "code": "VerificationFailed",
        "message": f"scalar verification returned {report['status']}", "report": report,
    }


STATUS_ORDER = ("REJECTED", "ERROR", "UNKNOWN", "UNSUPPORTED", "VERIFIED")


def toolchain_report():
    """The verifier toolchain identity for the run cache: versions of the
    Boogie and Z3 executables and the z3-solver Python package, digested
    exactly the way the verifiers resolve them (BOOGIE/Z3 environment
    overrides, then PATH). A cached run is eligible only under the same
    digest, so a toolchain upgrade invalidates all prior evidence."""
    boogie_path = shutil.which(os.environ.get("BOOGIE", "boogie"))
    z3_path = shutil.which(os.environ.get("Z3") or "z3")
    if not boogie_path or not z3_path:
        return {"ok": False, "code": "ToolError",
                "message": "Boogie and Z3 executables are required"}
    tools = {}
    try:
        for label, executable, flag in (
            ("boogie", boogie_path, "/version"), ("z3", z3_path, "--version"),
        ):
            version = subprocess.run(
                [executable, flag], capture_output=True, text=True, check=True, timeout=30,
            )
            tools[label] = version.stdout.strip()
    except (OSError, subprocess.SubprocessError) as error:
        return {"ok": False, "code": "ToolError", "message": str(error)}
    try:
        from draft.build.server.scalar_verification import floating
        tools["z3_python"] = floating.z3.get_version_string()
    except ImportError:
        tools["z3_python"] = None
    digest = "sha256:" + hashlib.sha256(json.dumps(
        tools, sort_keys=True, separators=(",", ":"),
    ).encode()).hexdigest()
    return {"ok": True, "toolchain_digest": digest, "tools": tools}


def handle(request):
    """Verify one package snapshot: the scalar route, the floating-point
    jobs, and (C05) the state-contract program, under one status policy.
    The ``toolchain`` action reports the verifier toolchain identity for the
    run cache instead."""
    action = request["action"]
    if action == "toolchain":
        return toolchain_report()
    state_program = request.get("state_program")
    jobs = request.get("floating_jobs", [])
    if not jobs and state_program is None:
        functions = request["package"]["tables"]["functions"]
        if not functions:
            # A pure-state package sends no scalar batch. With no due state
            # batch either, the server has already attached the state
            # dispositions (including unsupported proofs), so there is
            # nothing left to run here.
            return {"ok": True, "report": {"status": "NO_OBLIGATIONS", "checks": []}}
        return scalar_handle(request)
    if action not in {"validate", "verify"}:
        return {"ok": False, "code": "InvalidArguments", "message": "unknown scalar action"}
    if action == "validate":
        if jobs:
            from draft.build.server.scalar_verification import floating
            floating.run(jobs, action)
        if state_program is not None:
            from draft.build.server.scalar_verification import state
            state.build_obligations(state_program)
        return {"ok": True}

    functions = request["package"]["tables"]["functions"]
    if functions:
        reply = scalar_handle(request)
        if "report" not in reply:
            return reply
        report = reply["report"]
    else:
        report = {"status": "NO_OBLIGATIONS", "checks": []}
    statuses = {report["status"]}
    if jobs:
        try:
            from draft.build.server.scalar_verification import floating
        except ImportError as error:
            return {"ok": False, "code": "ToolError",
                    "message": f"floating-point contracts require the z3-solver Python package: {error}"}
        checks = floating.run(jobs, action)
        report["floating_checks"] = checks
        report["floating_solver"] = {"name": "Z3", "version": floating.z3.get_version_string()}
        statuses.update(row["status"] for row in checks)
    if state_program is not None:
        try:
            from draft.build.server.scalar_verification import state
        except ImportError as error:
            return {"ok": False, "code": "ToolError",
                    "message": f"state verification requires the z3-solver Python package: {error}"}
        due = request.get("state_due") or {}
        state_report = state.verify(
            state_program, boogie=os.environ.get("BOOGIE", "boogie"),
            z3=os.environ.get("Z3"), timeout=30,
            due_functions=set(due.get("functions", ())) if due else None,
            due_contracts=set(due.get("contracts", ())) if due else None,
        )
        report["state_checks"] = state_report
        statuses.add(state_report["status"])
    report["status"] = next((status for status in STATUS_ORDER if status in statuses),
                            "ERROR")
    if report["status"] == "VERIFIED":
        return {"ok": True, "report": report}
    return {
        "ok": False, "code": "VerificationFailed",
        "message": f"verification returned {report['status']}", "report": report,
    }


def main():
    try:
        result = handle(json.load(sys.stdin))
    except (TypeError, ValueError, KeyError, RecursionError) as error:
        result = {"ok": False, "code": "ValidationFailed", "message": str(error)}
    print(json.dumps(result, allow_nan=False, separators=(",", ":")))


if __name__ == "__main__":
    main()
