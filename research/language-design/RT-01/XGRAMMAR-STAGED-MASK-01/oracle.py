"""Independent closed JSON, scoped edit, and ordered event checks."""

import ast
import itertools
import json

SCOPES = ("held-rebind-04", "held-pin-06", "held-order-07")


def unique_fields(entries):
    value = dict(entries)
    if len(value) != len(entries):
        raise ValueError("duplicate")
    return value


def parse(text):
    try:
        row = json.loads(text, object_pairs_hook=unique_fields)
    except ValueError:
        return None
    if type(row) is not dict or set(row) != {"task", "profile", "stages"}:
        return None
    if row["task"] not in SCOPES or row["profile"] != "infix/1" or type(row["stages"]) is not list or len(row["stages"]) != 2:
        return None
    for stage in row["stages"]:
        if type(stage) is not dict or set(stage) != {"binding", "source"}:
            return None
        if (type(stage["binding"]) is not str or stage["binding"] not in ("primary", "alternate")
                or type(stage["source"]) is not str):
            return None
    return row


def sample(source, binding, x, choose):
    events = []
    def execute(node):
        match node:
            case ast.Name(id="x"):
                return x
            case ast.Name(id="choose"):
                return choose
            case ast.Constant(value=value) if type(value) is int:
                return value
            case ast.UnaryOp(op=ast.USub(), operand=operand):
                return -execute(operand)
            case ast.BinOp(left=left, op=ast.Add(), right=right):
                return execute(left) + execute(right)
            case ast.IfExp(test=test, body=yes, orelse=no):
                return execute(yes if execute(test) else no)
            case ast.Call(func=ast.Name(id="emit"), args=[ast.Constant(value=label), child], keywords=[]):
                emitted = execute(child)
                events.append(label)
                return emitted
            case ast.Call(func=ast.Name(id=mode), args=[ast.Constant(value=label), left, right], keywords=[]) if (
                (mode, label) in {("op", "provider"), ("pin", "primary")}
            ):
                a, b = execute(left), execute(right)
                events.append("compute")
                return a - b if mode == "pin" or binding == "primary" else 5 + b - a
            case _:
                raise ValueError("outside held-out expression grammar")
    value = execute(ast.parse(source, mode="eval").body)
    return value, events


def required_source(state):
    a = 'emit("left", x)'
    b = f'emit("right", (x + {state["delta"]}))'
    if state["reverse"]:
        a, b = b, a
    call = 'op("provider", ' if state["mode"] == "op" else 'pin("primary", '
    return f'({call}{a}, {b}) if choose else emit("fallback", (x + {state["fallback"]})))'


def semantic(issued, value, tasks, inputs):
    if value is None:
        return "strict-shape-refused"
    if value["task"] != issued:
        return "issued-scope-refused"
    task = tasks[issued]
    expected = dict(task["initial"])
    for stage, step in zip(value["stages"], task["steps"], strict=True):
        expected.update(step["changes"])
        try:
            actual = [sample(stage["source"], stage["binding"], x, flag)
                      for x, flag in itertools.product(inputs, (False, True))]
        except (SyntaxError, ValueError, TypeError):
            return "expression-refused"
        trace = ["right", "left", "compute"] if expected["reverse"] else ["left", "right", "compute"]
        delta = expected["delta"]
        true_value = -delta if expected["mode"] == "pin" or expected["binding"] == "primary" else delta + 5
        oracle = [(true_value, trace) if flag else (x + expected["fallback"], ["fallback"])
                  for x, flag in itertools.product(inputs, (False, True))]
        if [v[0] for v in actual] != [v[0] for v in oracle]:
            return "value-refused"
        if actual != oracle:
            return "ordered-effects-refused"
        if stage["binding"] != expected["binding"] or (
            ast.dump(ast.parse(stage["source"], mode="eval")) != ast.dump(ast.parse(required_source(expected), mode="eval"))
        ):
            return "edit-scope-refused"
    return "accepted"
