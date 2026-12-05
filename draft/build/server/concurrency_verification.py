"""Verify the finite straight-line hosted atomic publication profile."""

from dataclasses import asdict
from hashlib import sha256
from pathlib import Path

from draft.build.server import memory_model as model, run_timing
from draft.build.server.scalar_verification.contract import ContractError, holds, parse_contract
from draft.build.server.scalar_verification.proof_cache import VerifiedRows, digest


I64_MODULUS = 1 << 64
MAX_SOURCE_EVENTS = 6


def signed(bits, modulus=I64_MODULUS):
    return bits if bits < modulus // 2 else bits - modulus


def comparison_condition(condition, comparisons):
    if "not" in condition:
        return not comparison_condition(condition["not"], comparisons)
    return comparisons[condition["comparison"]]


def evaluate(expression, observations, comparisons, modulus, unsigned):
    if "constant" in expression:
        return expression["constant"]
    if "read" in expression:
        bits = observations[expression["read"]]
        return bits if unsigned else signed(bits, modulus)
    if "condition" in expression:
        branch = "then" if comparison_condition(expression["condition"], comparisons) else "else"
        return evaluate(expression[branch], observations, comparisons, modulus, unsigned)
    left = evaluate(expression["left"], observations, comparisons, modulus, unsigned)
    right = evaluate(expression["right"], observations, comparisons, modulus, unsigned)
    result = left + right if expression["op"] == "add" else left * right
    if not -(I64_MODULUS // 2) <= result < I64_MODULUS // 2:
        raise model.UnsupportedFixture("the worker result arithmetic can overflow I64")
    return result


def event(row, modulus, unsigned):
    kind = row["kind"]
    if unsigned and kind == "fence":
        if row.get("order") not in ("acquire", "release"):
            raise model.UnsupportedFixture(f"invalid access order for {row['name']}")
        return model.Fence(row["name"], model.Order(row["order"]))
    if unsigned and kind != "load":
        if kind not in ("store", "fetch_add") or type(row["value"]) is not int:
            raise model.UnsupportedFixture("U32 profile admits only named loads, literal stores, literal fetch-add, and fences")
        if kind == "fetch_add" and row.get("order") not in tuple(model.Order):
            raise model.UnsupportedFixture(f"invalid access order for {row['name']}")
        if not 0 <= row["value"] < modulus:
            operand = "fetch-add delta" if kind == "fetch_add" else "store literal"
            raise model.UnsupportedFixture(f"U32 {operand} out of range: {row['name']}")
    elif modulus != I64_MODULUS and kind != "load":
        if kind not in ("store", "fetch_add") or type(row["value"]) is not int:
            raise model.UnsupportedFixture("I32 profile admits only named loads, literal stores, and literal fetch-add")
        if not -(1 << 31) <= row["value"] < 1 << 31:
            operand = "fetch-add delta" if kind == "fetch_add" else "store literal"
            raise model.UnsupportedFixture(f"I32 {operand} out of range: {row['name']}")
    if kind == "fence":
        return model.Fence(row["name"], model.Order(row["order"]))
    args = (row["name"], row["location"])
    if kind == "compare_exchange":
        return model.CompareExchange(
            *args, row["expected"] % I64_MODULUS, row["desired"] % I64_MODULUS,
            model.Order(row["success"]), model.Order(row["failure"]), weak=row["weak"],
        )
    order = model.Order(row["order"])
    if kind == "load":
        return model.Load(*args, order)
    if kind == "fetch_add":
        return model.FetchAdd(*args, row["value"] % modulus, order)
    if kind == "store":
        value = row["value"]
        if isinstance(value, dict):
            operation = "add" if "add" in value else "subtract"
            if (set(value) != {"read", operation} or type(value[operation]) is not int
                    or not -(I64_MODULUS // 2) <= value[operation] < I64_MODULUS // 2):
                raise model.UnsupportedFixture("computed store requires a signed I64 offset")
            literal = value[operation]
            # Python integers preserve the exact offset even for subtraction of I64::MIN.
            offset = literal if operation == "add" else -literal
            return model.Store(*args, model.Observed(value["read"], offset), order)
        return model.Store(*args, value % modulus, order)
    raise model.UnsupportedFixture(f"unsupported source event {kind}")


def widened_read(expression):
    return isinstance(expression, dict) and set(expression) == {"read"} and isinstance(expression["read"], str)


def outcomes(execution):
    if sum(map(len, execution["threads"])) > MAX_SOURCE_EVENTS:
        raise model.UnsupportedFixture("the straight-line source profile admits at most six atomic events")
    cell_bits = execution.get("cell_bits", 64)
    unsigned = execution.get("cell_unsigned", False)
    if (type(cell_bits) is not int or cell_bits not in (32, 64)
            or type(unsigned) is not bool or (unsigned and cell_bits != 32)):
        raise model.UnsupportedFixture("unsupported atomic cell width")
    if cell_bits == 32:
        cell_type = "U32" if unsigned else "I32"
        result = execution["result"]
        sum_of_reads = (set(result) == {"op", "left", "right"} and result["op"] == "add"
                        and widened_read(result["left"]) and widened_read(result["right"]))
        if not (widened_read(result) or sum_of_reads):
            raise model.UnsupportedFixture(f"{cell_type} profile requires a widened read or the sum of two widened reads")
        lower, upper = (0, 1 << 32) if unsigned else (-(1 << 31), 1 << 31)
        for name, value in execution["locations"].items():
            if type(value) is not int or not lower <= value < upper:
                raise model.UnsupportedFixture(f"{cell_type} initial value out of range: {name}")
    modulus = 1 << cell_bits
    locations = tuple(model.Location(name, name, 0, cell_bits // 8, initial % modulus)
                      for name, initial in execution["locations"].items())
    threads = tuple(tuple(event(row, modulus, unsigned) for row in rows) for rows in execution["threads"])
    computed = [op.value for thread in threads for op in thread
                if isinstance(op, model.Store) and isinstance(op.value, model.Observed)]
    witnesses = model.explore(model.Fixture(locations, threads))
    if not witnesses:
        raise model.UnsupportedFixture("the extracted execution has no modeled schedule")
    results = {execution["start_failure_result"]: None}
    for witness in witnesses:
        observations = dict(witness.observations)
        for operand in computed:
            value = signed(observations[operand.read]) + operand.add
            if not -(I64_MODULUS // 2) <= value < I64_MODULUS // 2:
                raise model.UnsupportedFixture("the computed store operand can overflow I64")
        result = evaluate(execution["result"], observations, dict(witness.comparisons), modulus, unsigned)
        results.setdefault(result, witness)
    return results


def check(job, executions):
    row = {**job, "model": model.MODEL_PROFILE}
    try:
        execution = job["execution"]
        identity = digest(execution)
        if identity not in executions:
            executions[identity] = outcomes(execution)
        results = executions[identity]
        allowed = sorted(results)
        for rule in job["rules"]:
            contract = parse_contract({
                "parameters": {}, "returns": "I64", "requires": [],
                "ensures": [rule["predicate"]], "errors": {},
            })
            for result in allowed:
                if holds(contract.ensures, {"result": result}):
                    continue
                witness = results[result]
                evidence = {"kind": "thread_start_failure"} if witness is None else {
                    **asdict(witness), "sb": sorted(witness.sb), "sw": sorted(witness.sw),
                    "hb": sorted(witness.hb),
                }
                return {**row, "status": "REJECTED", "possible_results": allowed,
                        "rule_hash": rule["rule_hash"], "result": result, "witness": evidence}
        return {**row, "status": "VERIFIED", "possible_results": allowed}
    except (ContractError, model.InvalidFixture, model.UnsupportedFixture) as error:
        return {**row, "status": "UNSUPPORTED", "reason": str(error)}


def verify(jobs, cache):
    toolchain = None
    if cache is not None:
        try:
            toolchain = [model.MODEL_PROFILE, *(
                sha256(Path(module).read_bytes()).hexdigest() for module in (__file__, model.__file__)
            )]
        except OSError:
            pass
    proofs = VerifiedRows(cache, toolchain)
    executions = {}
    checks = []
    with run_timing.step("solver", "bounded memory model"):
        for job in jobs:
            checks.extend(proofs.run("bounded-concurrency", job, lambda: [check(job, executions)]))
    return checks, proofs.reused
