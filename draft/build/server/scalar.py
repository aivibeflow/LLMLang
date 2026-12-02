"""Bridge the server's scalar package rows to the existing frontend and verifier."""

from collections import defaultdict
from hashlib import sha256
import json
import keyword
import os
from pathlib import Path
import sys

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from draft.build.server import run_timing
from draft.build.server.scalar_verification import contract, frontend, proof_cache, verify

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

    aliases = {
        pair: "function_" + sha256(":".join(pair).encode()).hexdigest()
        for pair in sorted(pairs)
    }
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


def scalar_handle(request, cache=None):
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
        z3=os.environ.get("Z3"), timeout=30, cache=cache,
    )
    report["scalar_status"] = report["status"]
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


def local_cache(request):
    settings = request.get("proof_cache")
    if settings is None or request["action"] != "verify":
        return None
    manifest = request["package"]["manifest"]
    scope = [
        settings["server_digest"], settings["target"],
        manifest["language_version"], manifest["language_component_registry_digest"],
    ]
    sources = [Path(__file__), *sorted(Path(verify.__file__).parent.glob("*.py"))]
    try:
        return proof_cache.ProofCache(settings["directory"], scope, sources)
    except OSError:
        return None


def handle_function_checks(request, cache):
    jobs = request.get("floating_jobs", [])
    if not jobs:
        return scalar_handle(request, cache)
    try:
        from draft.build.server.scalar_verification import floating
    except ImportError as error:
        return {"ok": False, "code": "ToolError",
                "message": f"floating-point contracts require the z3-solver Python package: {error}"}
    action = request["action"]
    if action == "validate":
        floating.run(jobs, action)
        return scalar_handle(request)
    if action != "verify":
        return scalar_handle(request)

    if request["package"]["tables"]["functions"]:
        reply = scalar_handle(request, cache)
        if "report" not in reply:
            return reply
        report = reply["report"]
    else:
        report = {"status": "NO_OBLIGATIONS", "checks": []}
    checks = floating.run(jobs, action, cache=cache)
    report["floating_checks"] = checks
    report["floating_solver"] = {"name": "Z3", "version": floating.z3.get_version_string()}
    statuses = {report["status"], *(row["status"] for row in checks)}
    order = ("REJECTED", "ERROR", "UNKNOWN", "UNSUPPORTED", "VERIFIED")
    report["status"] = next((status for status in order if status in statuses), "ERROR")
    if report["status"] == "VERIFIED":
        return {"ok": True, "report": report}
    return {"ok": False, "code": "VerificationFailed",
            "message": f"verification returned {report['status']}", "report": report}


def handle(request):
    with run_timing.step("backend-detail", "initialize proof cache"):
        cache = local_cache(request)
    jobs = request.get("state_compatibility_jobs", [])
    composition = request.get("state_composition")
    construction_jobs = request.get("state_construction_jobs", [])
    mutation_jobs = request.get("state_mutation_jobs", [])
    if not (jobs or composition or construction_jobs or mutation_jobs) or request["action"] != "verify":
        return handle_function_checks(request, cache)
    try:
        from draft.build.server.scalar_verification import state
    except ImportError as error:
        return {"ok": False, "code": "ToolError",
                "message": f"state verification requires the z3-solver Python package: {error}"}

    tables = request["package"]["tables"]
    if tables["functions"] or request.get("floating_jobs"):
        reply = handle_function_checks(request, cache)
        if "report" not in reply:
            return reply
    else:
        reply = {"ok": True, "report": {"status": "NO_OBLIGATIONS", "checks": []}}
    report = reply["report"]
    toolchain = proof_cache.z3_toolchain(state.z3) if cache is not None else None
    proofs = proof_cache.VerifiedRows(cache, toolchain)
    checks = state.run(jobs, tables["structures"], proofs) if jobs else []
    report["state_compatibility_checks"] = checks
    compounds = state.compositions(composition, tables["structures"], proofs) if composition else []
    report["state_composition_checks"] = compounds
    construction = state.constructions(construction_jobs, tables["structures"], proofs)
    report["state_construction_checks"] = construction
    mutations = state.mutations(mutation_jobs, tables["structures"], proofs) if mutation_jobs else []
    report["state_mutation_checks"] = mutations
    report["reused_state_checks"] = proofs.reused
    report["state_solver"] = {"name": "Z3", "version": state.z3.get_version_string()}
    statuses = {row["status"] for row in [*checks, *compounds, *construction, *mutations]}
    if any(row["status"] == "REJECTED" for row in construction):
        report["status"] = "REJECTED"
        reply["message"] = "record construction violates a state invariant"
        reply["ok"] = False
    elif any(row["status"] == "REJECTED" for row in mutations):
        report["status"] = "REJECTED"
        reply["message"] = "record mutation does not satisfy its state contract"
        reply["ok"] = False
    elif any(row["status"] == "REJECTED" for row in compounds):
        report["status"] = "REJECTED"
        reply["message"] = "composed structure invariants are incompatible"
        reply["ok"] = False
    elif "REJECTED" in statuses:
        report["status"] = "REJECTED"
        reply["message"] = "state contract invariants are incompatible"
        reply["ok"] = False
    elif "UNKNOWN" in statuses and reply["ok"]:
        report["status"] = "UNKNOWN"
        reply["message"] = "required state verification was inconclusive"
        reply["ok"] = False
    elif report["status"] == "NO_OBLIGATIONS" and "VERIFIED" in statuses:
        report["status"] = "VERIFIED"
    return reply


def handle_request(request):
    jobs = request.get("concurrency_jobs", [])
    if request["action"] != "verify" or not jobs:
        return handle(request)
    has_state = any(request.get(name) for name in (
        "state_compatibility_jobs", "state_construction_jobs", "state_mutation_jobs", "state_composition",
    ))
    if request["package"]["tables"]["functions"] or request.get("floating_jobs") or has_state:
        reply = handle(request)
        if "report" not in reply:
            return reply
    else:
        reply = {"ok": True, "report": {"status": "NO_OBLIGATIONS", "checks": []}}
    with run_timing.step("backend-detail", "initialize proof cache"):
        cache = local_cache(request)
    from draft.build.server import concurrency_verification

    checks, reused = concurrency_verification.verify(jobs, cache)
    report = reply["report"]
    report["concurrency_checks"] = checks
    report["reused_concurrency_checks"] = reused
    if any(row["status"] == "REJECTED" for row in checks):
        report["status"] = "REJECTED"
        reply.update(ok=False, message="a concurrent execution violates the function contract")
    elif reply["ok"] and any(row["status"] != "VERIFIED" for row in checks):
        report["status"] = "UNSUPPORTED"
        reply.update(ok=False, message="required concurrency verification is unsupported")
    elif report["status"] == "NO_OBLIGATIONS":
        report["status"] = "VERIFIED"
    return reply


def main():
    try:
        result = handle_request(json.load(sys.stdin))
    except (TypeError, ValueError, KeyError, RecursionError) as error:
        result = {"ok": False, "code": "ValidationFailed", "message": str(error)}
    print(json.dumps(result, allow_nan=False, separators=(",", ":")))


if __name__ == "__main__":
    main()
