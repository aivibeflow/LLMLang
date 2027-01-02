"""Validate synthetic scalar expression edits without evaluating Python code."""

import ast
import json
import operator


INPUTS = range(-12, 13)
ARITHMETIC = {ast.Add: operator.add, ast.Sub: operator.sub, ast.Mult: operator.mul}
COMPARISONS = {ast.Lt: operator.lt, ast.LtE: operator.le}
EXPECTED = {
    "d1": lambda x: x + 4,
    "d2": lambda x: -2 * x,
    "d3": lambda x: x - 1 if x < 0 else x + 3,
    "h1": lambda x: 2 * (x - 4),
    "h2": lambda x: (x + 2) * (x - 5),
    "h3": lambda x: -(x + 1) * 4,
    "h4": lambda x: x + 1 if x <= 0 else 2 * x,
    "h5": lambda x: x - 2 if x < 0 else x + 6 if x < 4 else x,
    "h6": lambda x: 3 * x if x < -2 else x * x - 2,
}


def value(node, x):
    match node:
        case ast.Name(id="x"):
            return x
        case ast.Constant(value=literal) if type(literal) is int and -100 <= literal <= 100:
            return literal
        case ast.UnaryOp(op=ast.USub(), operand=arg):
            return -value(arg, x)
        case ast.BinOp(left=a, op=op, right=b) if type(op) in ARITHMETIC:
            return ARITHMETIC[type(op)](value(a, x), value(b, x))
        case ast.Compare(left=a, ops=[op], comparators=[b]) if type(op) in COMPARISONS:
            return COMPARISONS[type(op)](value(a, x), value(b, x))
        case ast.IfExp(test=test, body=yes, orelse=no):
            return value(yes if value(test, x) else no, x)
        case _:
            raise ValueError("unsupported expression")


def unique_pairs(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("duplicate key")
    return result


def grade(reply, tasks):
    try:
        decoded = json.loads(reply, object_pairs_hook=unique_pairs)
    except ValueError:
        decoded = None
    identifiers = {task["id"] for task in tasks}
    if (type(decoded) is not dict or set(decoded) != identifiers):
        return {task["id"]: "outer-shape-refused" for task in tasks}
    results = {}
    for task in tasks:
        ident = task["id"]
        row = decoded[ident]
        if (type(row) is not dict or set(row) != {"revision", "body"} or
                any(type(field) is not str for field in row.values())):
            results[ident] = "edit-shape-refused"
            continue
        if row["revision"] != task["revision"]:
            results[ident] = "stale-revision"
            continue
        expected_ast = ast.parse(task["expected"], mode="eval").body
        assert [value(expected_ast, x) for x in INPUTS] == [EXPECTED[ident](x) for x in INPUTS]
        try:
            candidate = ast.parse(row["body"], mode="eval").body
            observations = [value(candidate, x) for x in INPUTS]
        except (SyntaxError, ValueError, RecursionError):
            results[ident] = "unsupported-source"
            continue
        if observations != [EXPECTED[ident](x) for x in INPUTS]:
            results[ident] = "value-refused"
        elif ast.dump(candidate) != ast.dump(expected_ast):
            results[ident] = "outside-edit-scope"
        else:
            results[ident] = "accepted"
    return results
