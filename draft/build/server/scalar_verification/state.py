"""Compatibility and operation proofs for typed state contracts."""

import time

import z3

from draft.build.server import run_timing


OPERATORS = {
    "and": z3.And,
    "or": z3.Or,
    "eq": lambda left, right: left == right,
    "ne": lambda left, right: left != right,
    "lt": lambda left, right: left < right,
    "le": lambda left, right: left <= right,
    "gt": lambda left, right: left > right,
    "ge": lambda left, right: left >= right,
    "add": lambda left, right: left + right,
    "sub": lambda left, right: left - right,
}


def members(declaration):
    for parent in declaration.get("parents", ()):
        yield parent["name"], {"struct_impl_hash": parent["struct_impl_hash"]}
    for field in declaration["fields"]:
        yield field["name"], field["type"]


def dependency_declarations(roots, structures):
    declarations = {}
    pending = list(roots)
    while pending:
        revision = pending.pop()
        if revision in declarations:
            continue
        declaration = structures[revision]["canonical_declaration"]
        declarations[revision] = declaration
        pending.extend(kind["struct_impl_hash"] for _, kind in members(declaration) if isinstance(kind, dict) and "struct_impl_hash" in kind)
    return declarations


def checked_job(kind, job, structures, proofs, check):
    if proofs is None or proofs.toolchain is None:
        return check()
    roots = [role["shape"]["struct_impl_hash"] for role in job["signature"]["roles"]
             if "struct_impl_hash" in role["shape"]]
    if "struct_impl_hash" in job:
        roots.append(job["struct_impl_hash"])
    declarations = dependency_declarations(roots, structures)
    return proofs.run(f"state-{kind}", [job, declarations], check)


def field_type(shape, path, structures):
    if "fields" in shape:
        return next(field["type"] for field in shape["fields"] if field["path"] == path)
    for member in path:
        declaration = structures[shape["struct_impl_hash"]]["canonical_declaration"]
        shape = next(kind for name, kind in members(declaration) if name == member)
    return shape


def symbolic_value(solver, name, kind):
    if kind == "Bool":
        return z3.Bool(name)
    width = int(kind[1:])
    if kind.startswith("I"):
        low, high = -(1 << (width - 1)), (1 << (width - 1)) - 1
    else:
        low, high = 0, (1 << width) - 1
    value = z3.Int(name)
    solver.add(value >= low, value <= high)
    return value


def constant(value):
    return z3.BoolVal(value) if isinstance(value, bool) else z3.IntVal(value)


def term(predicate, read_field):
    operation = predicate["op"]
    if operation in ("bool", "int"):
        return constant(predicate["value"])
    if operation == "field":
        return read_field(predicate)
    if operation == "not":
        return z3.Not(term(predicate["operand"], read_field))
    return OPERATORS[predicate["operator"]](
        term(predicate["left"], read_field), term(predicate["right"], read_field)
    )


class Invariants:
    def __init__(self, roles, structures, solver):
        self.roles = {role["name"]: role["shape"] for role in roles}
        self.structures = structures
        self.solver = solver
        self.fields = {}

    def field(self, role, path):
        key = (role, tuple(path))
        if key in self.fields:
            return self.fields[key]
        kind = field_type(self.roles[role], path, self.structures)
        name = f"field_{len(self.fields)}"
        value = symbolic_value(self.solver, name, kind)
        self.fields[key] = value
        return value

    def term(self, predicate):
        return term(predicate, lambda field: self.field(field["role"], field["path"]))


def check(job, structures, deadline):
    result = {
        "kind": "state_compatibility",
        "contract_hash": job["contract_hash"],
        "mode": job["signature"]["compatibility"],
        "rule_hashes": [rule["rule_hash"] for rule in job["rules"]],
    }
    if result["mode"] == "disabled":
        return {**result, "status": "DISABLED"}
    if result["mode"] == "runtime":
        return {**result, "status": "DEFERRED"}
    remaining = int((deadline - time.monotonic()) * 1000)
    if remaining <= 0:
        return {**result, "status": "UNKNOWN", "reason": "verification time limit"}
    solver = z3.Solver()
    solver.set(timeout=min(remaining, 5000))
    invariants = Invariants(job["signature"]["roles"], structures, solver)
    for index, rule in enumerate(job["rules"]):
        solver.assert_and_track(invariants.term(rule["predicate"]), f"rule_{index}")
    with run_timing.step("solver", "Z3"):
        outcome = solver.check()
    if outcome == z3.unsat:
        core = {str(label) for label in solver.unsat_core()}
        conflict = [rule["rule_hash"] for index, rule in enumerate(job["rules"])
                    if f"rule_{index}" in core]
        return {**result, "status": "REJECTED", "conflicting_rule_hashes": conflict}
    if outcome == z3.unknown:
        return {**result, "status": "UNKNOWN", "reason": solver.reason_unknown()}
    model = solver.model()
    witness = [
        {"role": role, "path": list(path),
         "value": str(model.eval(value, model_completion=True))}
        for (role, path), value in sorted(invariants.fields.items())
    ]
    return {**result, "status": "VERIFIED", "witness": witness}


def run(jobs, structures, proofs=None):
    deadline = time.monotonic() + 30
    return [result for job in jobs for result in checked_job(
        "compatibility", job, structures, proofs, lambda: [check(job, structures, deadline)]
    )]


def composition_check(root, declarations, contracts, structures, deadline):
    result = {"struct_impl_hash": root}
    expired = [dict(result, status="UNKNOWN", reason="verification time limit")]
    pending = [((), root)]
    scopes = []
    while pending:
        if time.monotonic() >= deadline:
            return expired
        path, revision = pending.pop()
        if revision in contracts:
            scopes.append((path, revision, contracts[revision]))
        pending.extend(
            ((*path, name), kind["struct_impl_hash"])
            for name, kind in reversed(list(members(declarations[revision]))) if isinstance(kind, dict) and "struct_impl_hash" in kind
        )
    if len(scopes) < 2:
        return []

    solver = z3.Solver()
    invariants = Invariants([{"name": "self", "shape": {"struct_impl_hash": root}}],
                            structures, solver)
    provenance = []
    for path, revision, contract in scopes:
        if time.monotonic() >= deadline:
            return expired
        for rule in contract["rules"]:
            predicate = term(
                rule["predicate"], lambda field: invariants.field("self", (*path, *field["path"]))
            )
            solver.assert_and_track(predicate, f"rule_{len(provenance)}")
            provenance.append({
                "component_path": list(path), "struct_impl_hash": revision,
                "contract_hash": contract["contract_hash"], "rule_hash": rule["rule_hash"],
            })

    result["rules"] = provenance
    outcome, reason = bounded_check(solver, deadline)
    if outcome == z3.unsat:
        core = {str(label) for label in solver.unsat_core()}
        result.update(status="REJECTED", conflicts=[
            rule for index, rule in enumerate(provenance) if f"rule_{index}" in core
        ])
    elif outcome == z3.unknown:
        result.update(status="UNKNOWN", reason=reason)
    else:
        witness = {}
        values = {path: value for (_, path), value in invariants.fields.items()}
        for (*prefix, name), value in model_values(solver.model(), values).items():
            record = witness
            for member in prefix:
                record = record.setdefault(member, {})
            record[name] = value
        result.update(status="VERIFIED", witness=witness)
    return [result]


def compositions(composition, structures, proofs=None):
    deadline = time.monotonic() + 30
    results = []
    for root in composition["roots"]:
        declarations = dependency_declarations([root], structures)
        contracts = {pin: composition["contracts"][pin]
                     for pin in declarations if pin in composition["contracts"]}
        if not contracts:
            continue

        def check():
            return composition_check(root, declarations, contracts, structures, deadline)
        if proofs is None:
            results.extend(check())
        else:
            results.extend(proofs.run("state-composition", [root, declarations, contracts], check))
    return results


def construction_checks(job, deadline):
    construction = job["construction"]
    fields = construction["fields"]
    solver = z3.Solver()
    arguments = {
        name: symbolic_value(solver, f"arg_{index}", kind)
        for index, (name, kind) in enumerate(construction["parameters"].items())
    }
    values = {name: constant(value) for name, value in fields.items()}
    values.update((name, arguments[argument])
                  for name, argument in construction["field_arguments"].items())
    for rule in job["rules"]:
        if rule["kind"] != "invariant":
            continue
        holds = z3.simplify(term(rule["predicate"], lambda field: values[field["path"][0]]))
        result = {
            "kind": "structure_construction",
            "implementation_hash": job["implementation_hash"],
            "struct_impl_hash": job["struct_impl_hash"],
            "contract_hash": job["contract_hash"],
            "rule_hash": rule["rule_hash"],
            "check_boundary": rule["check_boundary"],
            "status": "VERIFIED",
        }
        if not construction["field_arguments"]:
            result["state"] = fields
        if not z3.is_true(holds):
            solver.push()
            solver.add(z3.Not(holds))
            outcome, reason = bounded_check(solver, deadline)
            if outcome == z3.sat:
                model = solver.model()
                result.update(status="REJECTED", state=model_values(model, values))
                if construction["field_arguments"]:
                    result["arguments"] = model_values(model, arguments)
            elif outcome == z3.unknown:
                result.update(status="UNKNOWN", reason=reason)
            solver.pop()
        yield result


def constructions(jobs, structures, proofs=None):
    if not jobs:
        return []
    deadline = time.monotonic() + 30
    return [result for job in jobs for result in checked_job(
        "construction", job, structures, proofs, lambda: construction_checks(job, deadline)
    )]


def bounded_check(solver, deadline):
    remaining = int((deadline - time.monotonic()) * 1000)
    if remaining <= 0:
        return z3.unknown, "verification time limit"
    solver.set(timeout=min(remaining, 5000))
    with run_timing.step("solver", "Z3"):
        outcome = solver.check()
    return outcome, solver.reason_unknown() if outcome == z3.unknown else None


def model_values(model, values):
    result = {}
    for name, value in values.items():
        evaluated = model.eval(value, model_completion=True)
        result[name] = z3.is_true(evaluated) if z3.is_bool(evaluated) else evaluated.as_long()
    return result


def verify_mutation(job, structure, deadline):
    solver = z3.Solver()
    mutation = job["mutation"]
    before = {field["name"]: symbolic_value(solver, f"before_{index}", field["type"])
              for index, field in enumerate(structure["fields"])}
    arguments = {name: symbolic_value(solver, f"arg_{index}", kind)
                 for index, (name, kind) in enumerate(mutation["parameters"].items())}
    for rule in job["rules"]:
        if rule["kind"] == "invariant":
            solver.add(term(rule["predicate"], lambda item: before[item["path"][0]]))
    entry, entry_reason = z3.sat, None
    if job["signature"]["compatibility"] == "static":
        entry, entry_reason = bounded_check(solver, deadline)

    def verify_boundary(boundary, old, new, writes, reads, step=None, context=None):
        for rule in job["rules"]:
            if rule["check_boundary"] == boundary:
                yield verify_rule(rule, old, new, writes, reads, step, context)

    def verify_rule(rule, old, new, writes, reads, step, context=None):
        result = {
            "kind": "structure_mutation",
            "implementation_hash": job["implementation_hash"],
            "struct_impl_hash": job["struct_impl_hash"],
            "contract_hash": job["contract_hash"],
            "rule_hash": rule["rule_hash"],
            "rule_kind": rule["kind"],
            "write": writes[0] if len(writes) == 1 else None,
            "writes": writes,
            "check_boundary": rule["check_boundary"],
            "reads": reads,
        }
        if step is not None:
            result["step"] = step
        if context is not None:
            result.update(context)
        if entry == z3.unknown:
            return {**result, "status": "UNKNOWN", "reason": entry_reason}
        if entry == z3.unsat:
            return {**result, "status": "REJECTED", "reason": "entry invariants admit no state"}
        guarantee = term(rule["predicate"], lambda item: (
            old if item["state"] == "before" else new
        )[item["path"][0]])
        solver.push()
        solver.add(z3.Not(guarantee))
        outcome, reason = bounded_check(solver, deadline)
        if outcome == z3.unsat:
            result["status"] = "VERIFIED"
        elif outcome == z3.unknown:
            result.update(status="UNKNOWN", reason=reason)
        else:
            model = solver.model()
            result.update(status="REJECTED", before=model_values(model, old),
                          after=model_values(model, new), arguments=model_values(model, arguments))
        solver.pop()
        return result

    def verify_observation(current, reads, step, context):
        for rule in job["rules"]:
            if rule["kind"] == "invariant":
                details = {**context, "check_boundary": "observation",
                           "declared_boundary": rule["check_boundary"]}
                yield verify_rule(rule, current, current, [], reads, step, details)

    def call_pins(call):
        return {pin: call[pin] for pin in ("callee_impl_hash", "required_contract_hash") if pin in call}

    def write_field(current, assignment):
        old = current.copy()
        field, = assignment["write"]
        value = assignment["value"]
        if "literal" in value:
            current[field] = constant(value["literal"])
        elif "field" in value:
            current[field] = old[value["field"]]
        else:
            current[field] = arguments[value["parameter"]]
        return old

    after = before.copy()
    locals_ = {}
    writes = []
    reads = []
    for step, assignment in enumerate(mutation["steps"], start=1):
        if "observe" in assignment:
            observation = assignment["observe"]
            reads.extend(observation["reads"])
            yield from verify_observation(after, observation["reads"], step, call_pins(observation))
            continue
        if "exclusive_call" in assignment:
            call = assignment["exclusive_call"]
            pins = call_pins(call)
            call_entry = after.copy()
            yield from verify_observation(call_entry, [], step, pins)
            call_writes = []
            call_reads = []
            for callee_step, nested in enumerate(call["steps"], start=1):
                old = write_field(after, nested)
                call_writes.append(nested["write"])
                call_reads.extend(nested["reads"])
                yield from verify_boundary(
                    "write", old, after, [nested["write"]], nested["reads"], step,
                    {**pins, "callee_step": callee_step},
                )
            yield from verify_boundary("operation_exit", call_entry, after, call_writes, call_reads, step, pins)
            writes.extend(call_writes)
            reads.extend(call_reads)
            continue
        value = assignment["value"]
        if "literal" in value:
            assigned = constant(value["literal"])
        elif "field" in value:
            assigned = after[value["field"]]
        elif "local" in value:
            assigned = locals_[value["local"]]
        else:
            assigned = arguments[value["parameter"]]
        reads.extend(assignment["reads"])
        if "bind_local" in assignment:
            locals_[assignment["bind_local"]] = assigned
            continue
        old = after.copy()
        field, = assignment["write"]
        after[field] = assigned
        writes.append(assignment["write"])
        yield from verify_boundary("write", old, after, [assignment["write"]], assignment["reads"], step)
    if writes:
        yield from verify_boundary("operation_exit", before, after, writes, reads)


def mutations(jobs, structures, proofs=None):
    deadline = time.monotonic() + 30
    return [result for job in jobs for result in checked_job(
        "mutation", job, structures, proofs, lambda: verify_mutation(
            job, structures[job["struct_impl_hash"]]["canonical_declaration"], deadline,
        )
    )]
