"""Extract a closed parsed call graph and check explicit effect-row constraints."""

import ast
from dataclasses import dataclass
from hashlib import sha256
from itertools import combinations, product
import json
from pathlib import Path
import platform

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "fixture.effect.py"
ENTRY = "task"
UNIVERSE = ("acquire", "release", "write", "net")
VISIBLE_BOUNDARY = frozenset({"acquire", "release"})
ALLOWED_LABELS = frozenset(UNIVERSE)


class Unsupported(ValueError):
    """A construct outside the admitted source grammar."""


class Stop(Exception):
    """The fixture's terminal error outcome."""


@dataclass
class Trace:
    effects: list
    calls: list
    predicates: list


def parse(source):
    """Validate function declarations and extract typed call edges and branch sites."""
    tree = ast.parse(source)
    functions = {}
    for item in tree.body:
        if not isinstance(item, ast.FunctionDef) or item.name in functions:
            raise Unsupported("expected distinct function declarations")
        args = item.args
        if (args.defaults or args.posonlyargs or args.kwonlyargs or args.vararg or args.kwarg or item.decorator_list
                or any(arg.annotation is None for arg in args.args)
                or [(arg.arg, ast.unparse(arg.annotation)) for arg in args.args] != [("flag", "bool"), ("depth", "int")]):
            raise Unsupported("expected the closed Boolean and bounded natural signature")
        functions[item.name] = item.body
    if set(functions) != {"task", "service"}:
        raise Unsupported("fixture entrypoints are fixed")

    def inventory(name, body, under_handler=None):
        for statement in body:
            if isinstance(statement, ast.If):
                test = ast.unparse(statement.test)
                if test not in {"flag", "not flag", "depth"}:
                    raise Unsupported("unadmitted condition")
                predicates.append((name, statement.lineno, test))
                inventory(name, statement.body, under_handler)
                inventory(name, statement.orelse, under_handler)
            elif isinstance(statement, ast.Try):
                if statement.handlers or statement.orelse or not statement.finalbody:
                    raise Unsupported("only restricted try/finally is admitted")
                inventory(name, statement.body, under_handler)
                inventory(name, statement.finalbody, under_handler)
            elif isinstance(statement, ast.With):
                if len(statement.items) != 1 or statement.items[0].optional_vars is not None:
                    raise Unsupported("expected one lexical handler")
                match ast.unparse(statement.items[0].context_expr):
                    case "handle('write')":
                        inventory(name, statement.body, "write")
                    case _:
                        raise Unsupported("handler is outside the supported vocabulary")
            elif isinstance(statement, ast.Expr) and isinstance(statement.value, ast.Call):
                call = statement.value
                if not isinstance(call.func, ast.Name) or call.keywords:
                    raise Unsupported("only closed direct calls are admitted")
                target = call.func.id
                args = tuple(ast.unparse(arg) for arg in call.args)
                if target == "emit":
                    if len(args) != 2 or any(not isinstance(arg, ast.Constant) for arg in call.args):
                        raise Unsupported("effect labels and payloads must be literal")
                    label, value = (arg.value for arg in call.args)
                    if type(label) is not str or label not in ALLOWED_LABELS or type(value) is not int:
                        raise Unsupported("effect literal is outside the admitted universe")
                    effects.append((name, statement.lineno, label, value, under_handler))
                elif target == "stop" and not args:
                    continue
                elif target == "service" and args in {("flag", "depth"), ("flag", "depth - 1")}:
                    if name == target and args[-1] != "depth - 1":
                        raise Unsupported("recursive calls have to decrease the budget")
                    calls.append((name, statement.lineno, target, args[-1]))
                else:
                    raise Unsupported("unresolved or incompatible direct call")
            else:
                raise Unsupported("syntax outside the closed fixture")

    calls, effects, predicates = [], [], []
    for name, body in functions.items():
        inventory(name, body)
    return functions, {"calls": calls, "effects": effects, "predicates": predicates}


def execute(functions, flag, depth):
    """Evaluate parsed statements with lexical handlers, ordered effects and bounded recursion."""
    trace = Trace([], [], [])
    if type(flag) is not bool or type(depth) is not int or not 0 <= depth <= 3:
        raise Unsupported("input outside the admitted finite domain")

    def block(name, body, flag, depth, handlers):
        for statement in body:
            if isinstance(statement, ast.If):
                test = ast.unparse(statement.test)
                actual = {"flag": flag, "not flag": not flag, "depth": depth > 0}[test]
                trace.predicates.append((name, statement.lineno, test, actual))
                block(name, statement.body if actual else statement.orelse, flag, depth, handlers)
            elif isinstance(statement, ast.Try):
                try:
                    block(name, statement.body, flag, depth, handlers)
                finally:
                    block(name, statement.finalbody, flag, depth, handlers)
            elif isinstance(statement, ast.With):
                block(name, statement.body, flag, depth, ("write", *handlers))
            else:
                call = statement.value
                target = call.func.id
                if target == "stop":
                    raise Stop
                if target == "emit":
                    label, value = (arg.value for arg in call.args)
                    trace.effects.append((label, value, label in handlers))
                else:
                    argument = ast.unparse(call.args[-1])
                    used = depth - 1 if argument == "depth - 1" else depth
                    if used < 0:
                        raise Unsupported("a feasible recursive call exceeded its depth budget")
                    trace.calls.append((name, statement.lineno, target, argument))
                    block(target, functions[target], flag, used, handlers)

    try:
        block(ENTRY, functions[ENTRY], flag, depth, ())
    except Stop:
        status = "error"
    else:
        status = "success"
    return status, trace


def reference(flag, depth, handled):
    """Compute paths and resource observations without the parser or interpreter."""
    effects = [("acquire", 1, False)]
    if flag:
        effects.extend(("write", 7, handled) for _ in range(depth + 1))
    effects.append(("release", 1, False))
    condition_trace = []
    for current in range(depth, -1, -1):
        condition_trace.append(("flag", flag))
        condition_trace.append(("depth", current > 0))
    condition_trace.extend(("not flag", not flag) for _ in range(depth + 1 if flag else 1))
    return ("success" if flag else "error"), effects, condition_trace


def rows(observed, exported):
    """Enumerate effect-row substitutions for a closed finite label universe."""
    tails = [frozenset(part) for length in range(len(UNIVERSE) + 1)
             for part in combinations(UNIVERSE, length)]
    solutions = [tail for tail in tails if not tail & VISIBLE_BOUNDARY
                 and VISIBLE_BOUNDARY | tail == observed and tail <= exported]
    return [sorted(tail) for tail in solutions]


def audit(source):
    """Check parsed completeness, observe all feasible branches and solve both row contracts."""
    output = {}
    scenarios = {"handled": (source, True), "handler-removed": (
        source.replace('        with handle("write"):\n            service(flag, depth)',
                       "        service(flag, depth)"), False
    )}
    for name, (text, handled) in scenarios.items():
        functions, graph = parse(text)
        controls = []
        observed = set()
        call_sites = set()
        branches = set()
        for flag, depth in product((False, True), range(4)):
            status, actual = execute(functions, flag, depth)
            expected, effects, predicates = reference(flag, depth, handled)
            assert status == expected and actual.effects == effects
            assert [(test, outcome) for _, _, test, outcome in actual.predicates] == predicates
            assert len(actual.calls) == depth + 1
            observed.update(label for label, _, hid in actual.effects if not hid)
            call_sites.update(actual.calls)
            branches.update(actual.predicates)
            controls.append({"input": (flag, depth), "status": status, "trace": vars(actual)})
        assert call_sites == set(graph["calls"])
        assert branches == {(*predicate, outcome) for predicate in graph["predicates"] for outcome in (False, True)}
        strict = rows(frozenset(observed), frozenset())
        open_row = rows(frozenset(observed), frozenset({"write"}))
        assert strict == ([[]] if handled else [])
        assert open_row == ([[]] if handled else [["write"]])
        output[name] = {"graph": graph, "executions": controls, "visible_effects": sorted(observed),
                        "closed_scope_substitutions": strict, "write_extended_substitutions": open_row}
    return output


def main():
    """Reject incomplete source profiles and preserve all model observations."""
    source = SOURCE.read_text()
    evidence = audit(source)
    rejected = {}
    for name, mutant in (
        ("unsupported_handler", source.replace('handle("write")', 'handle("net")')),
        ("wrong_call_signature", source.replace("service(flag, depth)", "service(depth, flag)")),
        ("nondecreasing_recursion", source.replace("service(flag, depth - 1)", "service(flag, depth)")),
    ):
        try:
            parse(mutant)
        except Unsupported as error:
            rejected[name] = str(error)
        else:
            raise AssertionError(name)
    print(json.dumps({
        "python": platform.python_version(),
        "source_sha256": {path.name: sha256(path.read_bytes()).hexdigest() for path in (SOURCE, Path(__file__))},
        "effect_universe": UNIVERSE, "observations": evidence, "unsupported": rejected,
    }, indent=2))


if __name__ == "__main__":
    main()
