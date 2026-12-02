"""Generate scalar LLMLang obligations and check them with Boogie and Z3."""

from dataclasses import asdict
from hashlib import sha256
from pathlib import Path
import os
import re
import shutil
import signal
import subprocess
from tempfile import TemporaryDirectory

from draft.build.server import run_timing

from . import runtime
from .proof_cache import file_digest, tool_files
from .contract import admits_outcome, contract_hash, holds
from .frontend import IDENTIFIER, INTEGER_TYPES, _digest


COMPARISONS = frozenset({"==", "!=", "<", "<=", ">", ">="})
ARITHMETIC = frozenset({"+", "-", "*"})
BPL_TYPES = {kind: "int" for kind in INTEGER_TYPES} | {"bool": "bool"}
NARROW_REQUIREMENT = "integer conversion range: "
CALL_REQUIREMENT = "callee public precondition: "
PROVIDER_REQUIREMENT = "provider strengthens public preconditions"
PROVIDER_GUARANTEE = "provider weakens public guarantees"
SUPPORT = """\
function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}
"""


class Unsupported(ValueError):
    """A construct outside the verifier's supported scalar profile."""


def conjunction(clauses):
    return "(" + " && ".join(clauses) + ")" if clauses else "true"


def bounded(value, kind):
    low, high = INTEGER_TYPES[kind]
    return f"({low} <= {value} && {value} <= {high})"


def contract_expr(expr, names):
    op = expr["op"]
    if op == "literal":
        value = expr["value"]
        return str(value).lower() if expr["type"] == "Bool" else value
    if op == "variable":
        return names[expr["name"]]
    args = [contract_expr(arg, names) for arg in expr["args"]]
    if op in {"not", "negate"}:
        operator = "!" if op == "not" else "-"
        return f"({operator}{args[0]})"
    if op in {"and", "or"}:
        operator = " && " if op == "and" else " || "
        return "(" + operator.join(args) + ")"
    if op in ARITHMETIC or op in COMPARISONS:
        return f"({args[0]} {op} {args[1]})"
    if op == "quotient":
        return f"quotient({', '.join(args)})"
    raise Unsupported(f"unsupported Contract IR operator {op!r}")


def condition(clauses, names):
    return conjunction([contract_expr(expr, names) for expr in clauses])


def precondition(ir, args):
    names = dict(zip((param["name"] for param in ir["parameters"]), args, strict=True))
    return condition(ir["requires"], names)


def outcome(ir, args, errors):
    names = dict(zip((param["name"] for param in ir["parameters"]), args, strict=True))
    success = condition(ir["ensures"], dict(names, result="result_value"))
    alternatives = [f"(result_error == 0 && {success})"]
    alternatives.extend(
        f"(result_error == {errors[name]} && {condition(guards, names)})"
        for name, guards in ir["errors"].items()
    )
    return "(" + " || ".join(alternatives) + ")"


def reachable_callees(node):
    if isinstance(node, list):
        if node and node[0] == "call":
            yield node[1]
        for part in node:
            yield from reachable_callees(part)


def check_call_graph(functions):
    checked = set()
    visiting = set()

    def visit(name):
        if name in checked:
            return
        if name in visiting:
            raise Unsupported(f"recursive proof dependency from {name}")
        visiting.add(name)
        fn = functions[name]
        payload = {key: value for key, value in fn.items() if key != "impl_hash"}
        if _digest(payload) != fn["impl_hash"]:
            raise Unsupported(f"SPG implementation hash does not match body of {name}")
        for callee in reachable_callees(fn["body"]):
            visit(callee)
        visiting.remove(name)
        checked.add(name)

    for name in functions:
        visit(name)


def error_names(body):
    for stmt in body:
        if stmt[0] == "fail":
            yield stmt[1]
        elif stmt[0] == "if":
            yield from error_names(stmt[2])
            yield from error_names(stmt[3])


class Procedure:
    def __init__(self, functions, contracts, procedure_names, errors):
        self.functions = functions
        self.contracts = contracts
        self.procedure_names = procedure_names
        self.errors = errors
        self.locals = []

    def local(self, typ):
        name = f"tmp_{len(self.locals)}"
        self.locals.append(f"  var {name}: {BPL_TYPES[typ]};")
        return name

    def emit_expr(self, expr, names, statements):
        kind, *parts = expr
        if kind in INTEGER_TYPES:
            low, high = INTEGER_TYPES[kind]
            if type(parts[0]) is not int or not low <= parts[0] <= high:
                sign = "signed" if kind.startswith("i") else "unsigned"
                width = kind.lstrip("ui")
                raise Unsupported(f"invalid {sign} {width}-bit SPG literal")
            return str(parts[0]), kind
        if kind == "bool":
            if type(parts[0]) is not bool:
                raise Unsupported("invalid Bool SPG literal")
            return str(parts[0]).lower(), "bool"
        if kind == "var":
            return names[parts[0]]
        if kind == "call":
            callee, inputs, pin = parts
            target = self.functions[callee]
            if pin != target["impl_hash"]:
                raise Unsupported(f"mismatched implementation pin for {callee}")
            args = [self.emit_expr(arg, names, statements)[0] for arg in inputs]
            value = self.local(target["result"])
            error = self.local("i64")
            statements.append(
                f'assert {{:msg "{CALL_REQUIREMENT}{callee}"}} '
                f"{precondition(self.contracts[callee]['public'], args)};"
            )
            statements.append(
                f"call {value}, {error} := required_{self.procedure_names[callee]}({', '.join(args)});"
            )
            statements.append(f"if ({error} != 0) {{ result_error := {error}; return; }}")
            return value, target["result"]
        if kind == "integer_conversion":
            target, mode, line, column, operand = parts
            value, source = self.emit_expr(operand, names, statements)
            if source not in INTEGER_TYPES or target not in INTEGER_TYPES:
                raise Unsupported("expected fixed-width integers at conversion")
            if mode == "proof":
                source_low, source_high = INTEGER_TYPES[source]
                low, high = INTEGER_TYPES[target]
                if low <= source_low and source_high <= high:
                    return value, target
                temporary = self.local(source)
                statements.extend([
                    f"{temporary} := {value};",
                    f'assume {{:captureState "narrow_{line}_{column}"}} true;',
                    f'assert {{:msg "{NARROW_REQUIREMENT}{line}:{column}:{temporary}:{source}:{target}"}} '
                    f"{bounded(temporary, target)};",
                ])
                return temporary, target
            if mode == "runtime":
                self.fail_if(f"!{bounded(value, target)}", "ArithmeticOverflow", statements)
                return value, target
            if mode == "disable":
                low, high = INTEGER_TYPES[target]
                return f"((({value} - ({low})) mod {high - low + 1}) + ({low}))", target
            raise Unsupported("unknown integer conversion mode")
        if kind == "bin":
            operator, lhs, rhs = parts
            left, left_type = self.emit_expr(lhs, names, statements)
            right, right_type = self.emit_expr(rhs, names, statements)
            if left_type != right_type:
                raise Unsupported("inconsistent operand types")
            if operator in COMPARISONS:
                return f"({left} {operator} {right})", "bool"
            if operator == "/":
                self.fail_if(f"{right} == 0", "DivisionByZero", statements)
                term = f"quotient({left}, {right})"
            elif operator in ARITHMETIC:
                term = f"({left} {operator} {right})"
            else:
                raise Unsupported(f"unsupported operator {operator}")
            value = self.local(left_type)
            statements.append(f"{value} := {term};")
            self.fail_if(f"!{bounded(value, left_type)}", "ArithmeticOverflow", statements)
            return value, left_type
        raise Unsupported(f"unsupported program expression {kind}")

    def fail_if(self, predicate, error, statements):
        statements.append(
            f"if ({predicate}) {{ result_error := {self.errors[error]}; return; }}"
        )

    def emit_block(self, body, names, statements):
        names = names.copy()
        for kind, *parts in body:
            if kind == "let":
                name, expr = parts
                value, typ = self.emit_expr(expr, names, statements)
                target = self.local(typ)
                statements.append(f"{target} := {value};")
                names[name] = (target, typ)
            elif kind == "return":
                result, _ = self.emit_expr(parts[0], names, statements)
                statements.extend([f"result_value := {result};", "return;"])
            elif kind == "fail":
                statements.extend([f"result_error := {self.errors[parts[0]]};", "return;"])
            elif kind == "if":
                expr, yes, no = parts
                test, _ = self.emit_expr(expr, names, statements)
                statements.append(f"if ({test}) {{")
                for branch in (yes, no):
                    items = []
                    self.emit_block(branch, names, items)
                    statements.extend(f"  {line}" for line in items)
                    if branch is yes:
                        statements.append("} else {")
                statements.append("}")
            else:
                raise Unsupported(f"unsupported program statement {kind}")


def error_codes(functions, contracts):
    encountered = {"ArithmeticOverflow", "DivisionByZero"}
    for name, fn in functions.items():
        encountered.update(error_names(fn["body"]))
        for contract in contracts[name].values():
            encountered.update(contract.errors)
    return {name: index for index, name in enumerate(sorted(encountered), start=1)}


def build_obligations(program, contracts, proof_inputs=None):
    """Return Boogie source and the exact expected proof checks."""
    if program.get("schema") != "llmlang-spg/v1":
        raise Unsupported("unsupported program schema")
    functions = program["functions"]
    if not functions or functions.keys() != contracts.keys():
        raise Unsupported("every function must have an exact public/provided contract pair")
    if any(not IDENTIFIER.fullmatch(name) for name in functions):
        raise Unsupported("invalid SPG function name")
    check_call_graph(functions)
    checked_ir = {
        name: {role: contract.to_ir() for role, contract in pair.items()}
        for name, pair in contracts.items()
    }
    names = {name: f"body_{name}" for name in sorted(functions)}
    errors = error_codes(functions, contracts)
    declarations = [SUPPORT]
    checks = []
    local_declarations, required_declarations = {}, {}
    for name, procedure_name in names.items():
        start = len(declarations)
        fn = functions[name]
        public, provided = (contracts[name][kind] for kind in ("public", "provided"))
        if fn["provided_contract_hash"] != contract_hash(provided):
            raise Unsupported(f"{name}: provided contract hash does not match SPG")
        parameters = tuple((param, typ.lower()) for param, typ in fn["params"])
        for kind, contract in (("public", public), ("provided", provided)):
            contract_parameters = tuple((key, typ.lower()) for key, typ in contract.parameters)
            if parameters != contract_parameters or fn["result"] != contract.returns.lower():
                raise Unsupported(f"{name}: {kind} contract signature does not match SPG")
        arguments = [f"arg_{index}" for index in range(len(parameters))]
        args = ", ".join(
            f"{symbol}: {BPL_TYPES[typ]}" for symbol, (_, typ)
            in zip(arguments, parameters, strict=True)
        )
        ranges = [
            bounded(symbol, typ) for symbol, (_, typ) in zip(arguments, parameters, strict=True)
            if typ in INTEGER_TYPES
        ]
        names_in_body = {
            param: (symbol, typ)
            for symbol, (param, typ) in zip(arguments, parameters, strict=True)
        }
        public_ir, provided_ir = (checked_ir[name][role] for role in ("public", "provided"))
        pre_public = precondition(public_ir, arguments)
        pre_provided = precondition(provided_ir, arguments)
        post_public = outcome(public_ir, arguments, errors)
        post_provided = outcome(provided_ir, arguments, errors)
        return_type = BPL_TYPES[fn["result"]]
        result_range = bounded("result_value", fn["result"]) if return_type == "int" else "true"
        proc = Procedure(functions, checked_ir, names, errors)
        default = "0" if return_type == "int" else "false"
        statements = [f"result_value := {default};", "result_error := 0;"]
        proc.emit_block(fn["body"], names_in_body, statements)
        # A front end bug admitting a fallthrough cannot lead to a proof of conformance.
        statements.append("assert false;")
        declarations.append("\n".join([
            f"procedure {procedure_name}({args}) returns (result_value: {return_type}, result_error: int)",
            f"  requires {conjunction(ranges)};",
            f"  requires {pre_provided};",
            f"  ensures {result_range};",
            f"  ensures {post_provided};",
            "{",
            *proc.locals,
            *(f"  {line}" for line in statements),
            "}",
        ]))
        # Callers may rely only on the exact required contract. Its
        # refinement and the provider body are proved as separate obligations.
        required_declarations[name] = "\n".join([
            f"procedure required_{procedure_name}({args}) returns (result_value: {return_type}, result_error: int);",
            f"  requires {conjunction(ranges)};",
            f"  requires {pre_public};",
            f"  ensures {result_range};",
            f"  ensures {post_public};",
        ])
        declarations.append(required_declarations[name])
        refinement_name = procedure_name.replace("body_", "refinement_", 1)
        declarations.append("\n".join([
            f"procedure {refinement_name}({args})",
            f"  requires {conjunction(ranges)};",
            f"  requires {pre_public};",
            "{",
            f"  var result_value: {return_type};",
            "  var result_error: int;",
            f'  assert {{:msg "{PROVIDER_REQUIREMENT}"}} {pre_provided};',
            "  havoc result_value, result_error;",
            f"  assume {result_range};",
            f"  assume {post_provided};",
            '  assume {:captureState "refinement_outcome"} true;',
            f'  assert {{:msg "{PROVIDER_GUARANTEE}"}} {post_public};',
            "}",
        ]))
        domains = {}
        defaults = {param: False if typ == "bool" else 0 for param, typ in parameters}
        for role, definition, predicate in (
            ("public", public, pre_public), ("provided", provided, pre_provided),
        ):
            if holds(definition.requires, defaults):
                domains[role] = {"status": "inhabited", "arguments": defaults}
                continue
            probe = procedure_name.replace("body_", f"domain_{role}_", 1)
            declarations.append("\n".join([
                f"procedure {probe}({args})",
                f"  requires {conjunction(ranges)};",
                f"  requires {predicate};",
                "{",
                '  assert {:msg "input-domain witness requested"} false;',
                "}",
            ]))
            domains[role] = {"status": "unconfirmed", "procedure": probe}
        checks.append({
            "function": name,
            "impl_hash": fn["impl_hash"],
            "public_contract_hash": contract_hash(public),
            "provided_contract_hash": contract_hash(provided),
            "body_procedure": procedure_name,
            "refinement_procedure": refinement_name,
            "domains": domains,
        })
        local_declarations[name] = declarations[start:]
    if proof_inputs is not None:
        # An implementation can call only the emitted required-contract declarations.
        # Neither other bodies nor their refinements enter its verification conditions.
        for check in checks:
            name = check["function"]
            callees = sorted(set(reachable_callees(functions[name]["body"])))
            proof_inputs[name] = [
                SUPPORT, errors, check["impl_hash"], local_declarations[name],
                [required_declarations[callee] for callee in callees],
            ]
    return "\n\n".join(declarations) + "\n", checks


_PROCEDURE_OUTPUT = re.compile(
    r"(?ms)^Verifying (\w+) \.\.\.\n(.*?)(?=^Verifying |\Z)"
)
_MODEL = re.compile(r"(?ms)^\*\*\* MODEL\n(.*?)^\*\*\* END_MODEL\n?")
_DISPOSITION = re.compile(r"(?m)^  \[[^\n]*\]  (\w+)$")


def _state(model, name):
    """Return scalar bindings from a single Boogie 3.5 model state."""
    start = f"*** STATE {name}\n"
    body = model.partition(start)[2]
    if not body:
        return {}
    state, end, _ = body.partition("*** END_STATE\n")
    if not end:
        raise ValueError(f"incomplete model state {name}")
    assignments = {}
    for line in state.splitlines():
        binding = re.fullmatch(r"  ([a-zA-Z0-9_]+) ->[ \t]*(.*)", line)
        if not binding or binding[1] in assignments:
            raise ValueError(f"invalid model state {name}")
        assignments[binding[1]] = binding[2].strip()
    return assignments


def _scalar(state, name, kind, completed):
    value = state.get(name)
    if value == "":
        # Boogie leaves unconstrained scalar symbols blank. A concrete completion is
        # only a candidate and must still satisfy all replayed premises.
        completed.append(name)
        return False if kind == "bool" else 0
    if kind == "bool":
        if value in ("true", "false"):
            return value == "true"
    elif value is not None:
        negative = re.fullmatch(r"\(- ([0-9]+)\)", value)
        if negative or re.fullmatch(r"-?[0-9]+", value):
            number = -int(negative[1]) if negative else int(value)
            if INTEGER_TYPES[kind][0] <= number <= INTEGER_TYPES[kind][1]:
                return number
    raise ValueError(f"missing or invalid {kind} model value for {name}")


def _model_arguments(model, function, completed):
    initial = _state(model, "<initial>")
    return {
        name: _scalar(initial, f"arg_{index}", kind, completed)
        for index, (name, kind) in enumerate(function["params"])
    }


def _replay(program, contracts, error_tags, function, obligation, messages, model):
    completed = []
    row = {"status": "unconfirmed"}
    fn = program["functions"][function]
    public, provided = (contracts[function][role] for role in ("public", "provided"))
    try:
        arguments = _model_arguments(model, fn, completed)
        row["arguments"] = arguments
        if obligation == "refinement":
            if not holds(public.requires, arguments):
                raise ValueError("model inputs violate the public precondition")
            if PROVIDER_REQUIREMENT in messages:
                row["kind"] = "provider-precondition"
                if not holds(provided.requires, arguments):
                    row["status"] = "confirmed-contract"
            elif PROVIDER_GUARANTEE in messages:
                row["kind"] = "provider-guarantee"
                if not holds(provided.requires, arguments):
                    raise ValueError("model inputs violate the provided precondition")
                state = _state(model, "refinement_outcome")
                tag = _scalar(state, "result_error", "i64", completed)
                if tag == 0:
                    candidate = runtime.Outcome(
                        value=_scalar(state, "result_value", fn["result"], completed)
                    )
                elif tag in error_tags:
                    candidate = runtime.Outcome(error=error_tags[tag])
                else:
                    raise ValueError("unknown model outcome tag")
                row["model_outcome"] = asdict(candidate)
                if (admits_outcome(provided, arguments, candidate)
                        and not admits_outcome(public, arguments, candidate)):
                    row["status"] = "confirmed-contract"
                    observed = runtime.evaluate(program, function, tuple(arguments.values()))
                    row["observed_outcome"] = asdict(observed)
                    if (admits_outcome(provided, arguments, observed)
                            and not admits_outcome(public, arguments, observed)):
                        row["status"] = "confirmed-source"
        else:
            if not holds(provided.requires, arguments):
                raise ValueError("model inputs violate the provided precondition")
            narrowing = next(
                (re.fullmatch(r"([0-9]+):([0-9]+):(tmp_[0-9]+):([ui0-9]+):([ui0-9]+)", line.removeprefix(NARROW_REQUIREMENT))
                 for line in messages if line.startswith(NARROW_REQUIREMENT)),
                None,
            )
            if narrowing is not None:
                line, column, symbol, source, target = narrowing.groups()
                row.update(kind="narrowing-range", line=int(line), column=int(column))
                state = _state(model, f"narrow_{line}_{column}")
                value = _scalar(state, symbol, source, completed)
                low, high = INTEGER_TYPES[target]
                if not low <= value <= high:
                    row.update(status="confirmed-contract", value=value, source_type=source.upper(), target=target.upper())
                    try:
                        runtime.evaluate(program, function, tuple(arguments.values()))
                    except runtime.NarrowingViolation as exc:
                        if (exc.function, exc.line, exc.column) == (function, int(line), int(column)):
                            row.update(status="confirmed-source", observed_value=exc.value)
                return row
            expected_callee = next(
                (line.removeprefix(CALL_REQUIREMENT) for line in messages
                 if line.startswith(CALL_REQUIREMENT)),
                None,
            )

            def observe_call(caller, callee, values):
                if caller == function and callee == expected_callee:
                    callee_public = contracts[callee]["public"]
                    bindings = dict(zip((name for name, _ in callee_public.parameters),
                                        values, strict=True))
                    if not holds(callee_public.requires, bindings):
                        row["invalid_call"] = {"callee": callee, "arguments": bindings}

            observed = runtime.evaluate(
                program, function, tuple(arguments.values()), observe_call=observe_call,
            )
            row["observed_outcome"] = asdict(observed)
            if expected_callee is not None:
                row["kind"] = "callee-precondition"
                if "invalid_call" in row:
                    row["status"] = "confirmed-source"
            else:
                row["kind"] = "body-postcondition"
                if not admits_outcome(provided, arguments, observed):
                    row["status"] = "confirmed-source"
    except (ValueError, KeyError, RecursionError) as exc:
        row["status"] = "unconfirmed"
        row["diagnostic"] = str(exc)
    if completed:
        row["completed_model_symbols"] = completed
    return row


def _record_domain(domain, section, function, definition):
    disposition = _DISPOSITION.search(section)
    if disposition and disposition[1] == "verified":
        domain["status"] = "empty"
        domain["diagnostic"] = "typed preconditions admit no input"
        return 0
    if not disposition or disposition[1] != "error":
        domain["diagnostic"] = "Boogie did not resolve the input-domain probe"
        return 0

    try:
        model = _MODEL.search(section)
        if not model:
            raise ValueError("Boogie did not report a complete input-domain model")
        completed = []
        arguments = _model_arguments(model[1], function, completed)
        if not holds(definition.requires, arguments):
            raise ValueError("model inputs do not satisfy the precondition")
        domain.update(status="inhabited", arguments=arguments)
        if completed:
            domain["completed_model_symbols"] = completed
    except (ValueError, KeyError, RecursionError) as exc:
        domain["diagnostic"] = str(exc)
    # A successful probe produces an expected error for its one false assertion.
    return 1


def _record_dispositions(output, checks, program, contracts, reused=()):
    sections = dict(_PROCEDURE_OUTPUT.findall(output))
    error_tags = {tag: name for name, tag in error_codes(program["functions"], contracts).items()}
    probe_errors = 0
    for check in checks:
        function = check["function"]
        for role, domain in check["domains"].items():
            if "procedure" in domain and domain["procedure"] not in reused:
                probe_errors += _record_domain(
                    domain, sections.get(domain["procedure"], ""),
                    program["functions"][function], contracts[function][role],
                )
        for obligation in ("body", "refinement"):
            procedure = check[f"{obligation}_procedure"]
            if procedure in reused:
                continue
            section = sections.get(procedure, "")
            disposition = _DISPOSITION.search(section)
            check[obligation] = disposition[1] if disposition else "unreported"
            if check[obligation] != "error":
                continue
            witnesses = []
            previous = 0
            for model in _MODEL.finditer(section):
                messages = section[previous:model.start()].splitlines()
                witnesses.append(_replay(
                    program, contracts, error_tags, function, obligation, messages, model[1],
                ))
                previous = model.end()
            check[f"{obligation}_counterexamples"] = witnesses or [
                {"status": "unconfirmed", "diagnostic": "Boogie did not report a complete model"}
            ]
    return probe_errors


def verify(program, contracts, *, boogie="boogie", z3=None, timeout=30, cache=None, tools_runner=None, prepared=None):
    """Verify the input snapshot under the Boogie + Z3 scalar evidence policy."""
    try:
        proof_inputs = {} if cache is not None else None
        if prepared is None:
            source, checks = build_obligations(program, contracts, proof_inputs)
        elif "unsupported" in prepared:
            raise Unsupported(prepared["unsupported"])
        else:
            source, checks = prepared["source"], prepared["checks"]
            if proof_inputs is not None:
                proof_inputs = prepared["proof_inputs"]
    except (Unsupported, ValueError, KeyError) as exc:
        return {"status": "UNSUPPORTED", "diagnostic": str(exc), "checks": []}
    boogie_path = shutil.which(boogie)
    z3_path = shutil.which(z3 or "z3")
    report = {
        "checks": checks,
        "boogie_source_sha256": sha256(source.encode()).hexdigest(),
        "timeout_seconds": timeout,
    }
    if not boogie_path or not z3_path:
        return dict(report, status="ERROR", diagnostic="Boogie and Z3 executables are required")
    try:
        tools = {}
        for label, executable, flag in (("Boogie", boogie_path, "/version"), ("Z3", z3_path, "--version")):
            if tools_runner is None:
                with run_timing.step("backend-detail", f"{label} version"):
                    version = subprocess.run(
                        [executable, flag], capture_output=True, text=True, check=True, timeout=timeout,
                    )
                version_text = version.stdout
            else:
                status, version_text, _ = tools_runner("version", tool=label)
                if status:
                    raise subprocess.CalledProcessError(status, [executable, flag])
            tools[label] = {
                "version": version_text.strip(),
                "executable_sha256": file_digest(executable),
            }
        report["tools"] = tools
        keys = {}
        reused = set()
        reused_verified = 0
        reused_probe_errors = 0
        if cache is not None:
            try:
                toolchain = [tools, tool_files(boogie_path, managed=True), tool_files(z3_path), timeout]
                keys = {
                    name: cache.key("boogie", toolchain, inputs)
                    for name, inputs in proof_inputs.items()
                }
            except OSError:
                pass
        for check in checks:
            key = keys.get(check["function"])
            proof = cache.read(key) if key is not None else None
            if proof is None:
                continue
            restored = _restore_proof(check, proof)
            reused.update(restored)
            verified = sum(check.get(part) == "verified" for part in ("body", "refinement"))
            reused_verified += verified
            reused_probe_errors += len(restored) - verified
        fresh = [
            name for check in checks
            for name in (
                check["body_procedure"], check["refinement_procedure"],
                *(row["procedure"] for row in check["domains"].values() if "procedure" in row),
            )
            if name not in reused
        ]
        if reused:
            report["reused_obligations"] = len(reused)
            report["reused_checks"] = sum(
                check.get("body") == check.get("refinement") == "verified" for check in checks
            )
        if not fresh:
            report["boogie_summary"] = {
                "verified": reused_verified, "errors": reused_probe_errors,
                "expected_input_domain_probe_errors": reused_probe_errors,
            }
            return dict(report, status="VERIFIED", diagnostic="")
        procedures = []
        if reused:
            procedures = (
                [f"/proc:{name}" for name in fresh] if len(fresh) < len(reused)
                else [f"/noProc:{name}" for name in sorted(reused)]
            )
        if tools_runner is None:
            with TemporaryDirectory(prefix="llmlang-proof-") as directory:
                p = Path(directory, "obligations.bpl")
                p.write_text(source, encoding="utf-8")
                with run_timing.step("solver", "Boogie and Z3"), subprocess.Popen(
                    [boogie_path, "/proverOpt:SOLVER=z3",
                     f"/proverOpt:PROVER_PATH={Path(z3_path).resolve()}",
                     "/proverWarnings:1", "/trace", "/printModel:1",
                     *procedures, p.name],
                    cwd=directory, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                    text=True, start_new_session=True,
                ) as verifier:
                    try:
                        stdout, stderr = verifier.communicate(timeout=timeout)
                    except subprocess.TimeoutExpired:
                        try:
                            os.killpg(verifier.pid, signal.SIGKILL)
                        except ProcessLookupError:
                            pass
                        verifier.communicate()
                        raise
                    returncode = verifier.returncode
        else:
            returncode, stdout, stderr = tools_runner("prove", source=source, procedures=procedures)
    except subprocess.TimeoutExpired:
        return dict(report, status="UNKNOWN", diagnostic="verification deadline exceeded")
    except (OSError, subprocess.CalledProcessError) as exc:
        return dict(report, status="ERROR", diagnostic=str(exc))
    output = stdout + stderr
    expected_probe_errors = _record_dispositions(output, checks, program, contracts, reused)
    summary = re.search(r"finished with (\d+) verified, (\d+) errors?([^\n]*)", output)
    domains = [domain for check in checks for domain in check["domains"].values()]
    if summary:
        report["boogie_summary"] = {
            "verified": int(summary[1]) + reused_verified,
            "errors": int(summary[2]) + reused_probe_errors,
            "expected_input_domain_probe_errors": expected_probe_errors + reused_probe_errors,
        }
    if re.search(r"timed out|out of (?:resources?|memory)|inconclusive", output, re.I):
        status = "UNKNOWN"
    elif re.search(r"prover (?:error|warning)|fatal error|internal error", output, re.I) or not summary:
        status = "ERROR"
    elif any(domain["status"] == "empty" for domain in domains):
        status = "REJECTED"
    elif int(summary[2]) > expected_probe_errors:
        confirmed = any(
            witness["status"] in {"confirmed-source", "confirmed-contract"}
            for check in checks
            for obligation in ("body", "refinement")
            for witness in check.get(f"{obligation}_counterexamples", ())
        )
        status = "REJECTED" if confirmed else "UNKNOWN"
    elif any(domain["status"] != "inhabited" for domain in domains):
        status = "UNKNOWN"
    elif (returncode == 0 and int(summary[1]) + reused_verified == 2 * len(checks)
          and int(summary[2]) == expected_probe_errors
          and all(check["body"] == check["refinement"] == "verified" for check in checks)):
        status = "VERIFIED"
    else:
        status = "ERROR"
    if keys and status != "ERROR" and summary and not re.search(
        r"timed out|out of (?:resources?|memory)|inconclusive", output, re.I,
    ):
        for check in checks:
            if proof := _successful_parts(check):
                cache.save(keys[check["function"]], proof)
    # Keep the solver's diagnostic but omit trace performance and local tool paths.
    diagnostic = "\n".join(
        line for line in _MODEL.sub("", output).splitlines()
        if not line.startswith(("  [", "[TRACE]", "Parsing "))
    ).strip()
    return dict(report, status=status, diagnostic=diagnostic)


def _successful_parts(check):
    domains = {
        role: row for role, row in check["domains"].items() if row["status"] == "inhabited"
    }
    proof = {"domains": domains} if domains else {}
    if "provided" in domains and check.get("body") == "verified":
        proof["body"] = "verified"
    if len(domains) == 2 and check.get("refinement") == "verified":
        proof["refinement"] = "verified"
    return proof


def _restore_proof(check, proof):
    restored = []
    domains = proof.get("domains", {})
    if not isinstance(domains, dict):
        return restored
    for role, row in check["domains"].items():
        receipt = domains.get(role)
        if ("procedure" in row and isinstance(receipt, dict)
            and receipt.get("procedure") == row["procedure"] and receipt.get("status") == "inhabited"):
            check["domains"][role] = receipt
            restored.append(row["procedure"])
    for part, roles in (("body", ("provided",)), ("refinement", ("provided", "public"))):
        if proof.get(part) == "verified" and all(
            check["domains"][role]["status"] == "inhabited" for role in roles
        ):
            check[part] = "verified"
            restored.append(check[f"{part}_procedure"])
    if restored:
        check["reused_procedures"] = restored
    return restored
