"""Type and interpret the closed source subset used by the resource-policy comparison."""

import ast
from dataclasses import dataclass


@dataclass(frozen=True)
class Signature:
    """Ordered parameter types and one result type."""

    parameters: tuple
    result: str


TYPES = {"Role", "Int", "Bool", "Outcome", "Settlement"}
OUTCOMES = {"cancelled", "denied", "underflow", "committed"}
PRIMITIVES = {name: Signature(("Role",), "Bool") for name in (
    "is_cancelled", "has_grant", "can_update", "request_cancel",
)}
PRIMITIVES.update(update=Signature(("Role",), "Outcome"), settle=Signature(("Role", "Outcome"), "Settlement"))


def location(node):
    """Return a stable occurrence coordinate within the pinned source file."""
    return f"{node.lineno}:{node.col_offset}"


def read(source):
    """Parse declared signatures, then validate all bodies and their exact call sites."""
    module = ast.parse(source, mode="exec")
    declarations = {}
    signatures = dict(PRIMITIVES)
    for node in module.body:
        assert isinstance(node, ast.FunctionDef) and not node.decorator_list and node.name not in signatures
        assert not (node.args.posonlyargs or node.args.defaults or node.args.kwonlyargs or node.args.kwarg or node.args.vararg)
        parameters = tuple(arg.annotation.id for arg in node.args.args)
        result = node.returns.id
        assert set(parameters) | {result} <= TYPES
        declarations[node.name] = node
        signatures[node.name] = Signature(parameters, result)
    calls = {}
    branches = {}

    def type_of(node, environment, owner):
        match node:
            case ast.Name(id=name):
                return environment[name]
            case ast.Constant(value=value) if type(value) is int:
                return "Int"
            case ast.Constant(value=value) if type(value) is str and value in OUTCOMES:
                return "Outcome"
            case ast.UnaryOp(op=ast.Not(), operand=child):
                assert type_of(child, environment, owner) == "Bool"
                return "Bool"
            case ast.Compare(left=left, ops=[ast.Eq()], comparators=[right]):
                assert type_of(left, environment, owner) == type_of(right, environment, owner) == "Int"
                return "Bool"
            case ast.BinOp(left=left, op=ast.Sub(), right=right):
                assert type_of(left, environment, owner) == type_of(right, environment, owner) == "Int"
                return "Int"
            case ast.Call(func=ast.Name(id=name), args=args, keywords=[]):
                target = signatures[name]
                assert tuple(type_of(arg, environment, owner) for arg in args) == target.parameters
                calls[location(node)] = {
                    "owner": owner, "callee": name, "arguments": target.parameters, "result": target.result,
                }
                if name == owner:
                    assert name == "cleanup" and ast.unparse(args[-1]) == "hops - 1", node
                return target.result
        raise ValueError(f"Unsupported expression at {location(node)}: {ast.dump(node)}")

    def block(statements, environment, owner):
        for offset, node in enumerate(statements):
            match node:
                case ast.If(test=test, body=yes, orelse=[]):
                    assert type_of(test, environment, owner) == "Bool"
                    branches[location(node)] = {"owner": owner, "guard": ast.unparse(test)}
                    assert block(yes, environment, owner)
                case ast.Return(value=value):
                    assert offset == len(statements) - 1
                    assert type_of(value, environment, owner) == signatures[owner].result
                    return True
                case _:
                    raise ValueError(f"Unsupported statement at {location(node)}")
        return False

    for name, node in declarations.items():
        environment = dict(zip((arg.arg for arg in node.args.args), signatures[name].parameters, strict=True))
        assert block(node.body, environment, name), name
    assert set(declarations) == {"request", "cleanup", "cancel"}
    guard = declarations["cleanup"].body[0]
    assert isinstance(guard, ast.If) and ast.unparse(guard.test) == "hops == 0"
    return declarations, {"calls": calls, "branches": branches}


def interpret(declarations, entry, values, effects, journal, budget):
    """Interpret one admitted entry with ordered calls and bounded decreasing cleanup."""
    def run(name, arguments):
        nonlocal budget
        assert budget > 0, "function entry budget exhausted"
        budget -= 1
        node = declarations[name]
        bindings = dict(zip((arg.arg for arg in node.args.args), arguments, strict=True))
        if name == "cleanup":
            journal.append(("cleanup", bindings["hops"]))

        def evaluate(expression):
            match expression:
                case ast.Name(id=variable):
                    return bindings[variable]
                case ast.Constant(value=value):
                    return value
                case ast.UnaryOp(operand=operand):
                    return not evaluate(operand)
                case ast.Compare(left=left, comparators=[right]):
                    return evaluate(left) == evaluate(right)
                case ast.BinOp(left=left, right=right):
                    return evaluate(left) - evaluate(right)
                case ast.Call(func=ast.Name(id=callee), args=args):
                    operands = tuple(evaluate(arg) for arg in args)
                    journal.append(("call", location(expression), callee))
                    if callee in declarations:
                        return run(callee, operands)
                    return effects(callee, operands)
            raise AssertionError(ast.dump(expression))

        def block(statements):
            for statement in statements:
                if isinstance(statement, ast.Return):
                    return evaluate(statement.value)
                result = evaluate(statement.test)
                journal.append(("branch", location(statement), result))
                if result:
                    return block(statement.body)
            raise AssertionError("missing return")

        return block(node.body)

    if entry == "request" and not 0 <= values[-1] <= 2:
        raise ValueError("cleanup depth outside admitted domain")
    return run(entry, values)
