"""Replay finite typed interpretations from two solver model transports on QF_AX cases."""

import argparse
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = HERE.parent / "SMT-ARRAY-FRAME-01/evidence.json"
PARSER = HERE.parent / "NATIVE-VCG-INDEPENDENT-01/check.py"
PIN = "4e63e65768fc1eed2af67e199652d58c23005ab2"
SORTS = {"m": ("Array", "Addr", "Value"), "i": "Addr", "j": "Addr", "v": "Value", "w": "Value"}
CASES = ("alias_frame_witness", "alias_order_witness", "restored_trace_witness")


class Refusal(ValueError):
    """The candidate is outside the exact finite model transport."""


def require(condition, message):
    """Assign a stable refusal for incomplete or inapplicable evidence."""
    if not condition:
        raise Refusal(message)


def identity(symbol, sort, known):
    """Read one typed abstract atom without conflating address and value namespaces."""
    if isinstance(symbol, str):
        require(known.get(symbol, sort) == sort and re.fullmatch(rf"{sort}!val!\d+", symbol), "atom-sort")
        return symbol
    require(len(symbol) == 3 and symbol[0] == "as" and symbol[2] == sort, "atom-sort")
    name = symbol[1]
    require(isinstance(name, str) and re.fullmatch(rf"@{sort}_\d+", name), "atom-sort")
    return name


def array_model(tree, known):
    """Read a constant array with an ordered chain of explicit overrides."""
    if len(tree) == 4 and tree[0] == "store":
        default, overrides = array_model(tree[1], known)
        overrides[identity(tree[2], "Addr", known)] = identity(tree[3], "Value", known)
        return default, overrides
    require(len(tree) == 2 and tree[0] == ("as", "const", SORTS["m"]), "unsupported-array-body")
    return identity(tree[1], "Value", known), {}


def decode(raw, parse):
    """Parse the selected solver syntax and project into a complete finite interpretation."""
    require(len(raw.encode()) <= 16384, "model-size")
    status, _, rest = raw.partition("\n")
    require(status == "sat", "model-status")
    try:
        trees = parse("\n".join(line.split(";", 1)[0] for line in rest.splitlines()))
    except ValueError as error:
        raise Refusal("model-syntax") from error
    require(len(trees) == 1 and isinstance(trees[0], tuple), "model-envelope")
    known, formulas = {}, {}
    for form in trees[0]:
        require(isinstance(form, tuple) and bool(form), "model-declaration")
        match form:
            case ("declare-fun", symbol, (), sort):
                require(sort in ("Addr", "Value") and symbol not in known
                        and re.fullmatch(rf"{sort}!val!\d+", symbol), "model-declaration")
                known[symbol] = sort
            case ("define-fun", symbol, (), sort, body):
                require(symbol in SORTS and SORTS[symbol] == sort and symbol not in formulas, "model-declaration")
                formulas[symbol] = body
            case ("forall", (("x", sort),), expression):
                # Z3 enumerates the uninterpreted domains. Verify each alternative below.
                require(sort in ("Addr", "Value"), "model-universe")
                alternatives = expression[1:] if expression[0] == "or" else (expression,)
                named = set()
                for alternative in alternatives:
                    require(len(alternative) == 3 and alternative[:2] == ("=", "x"), "model-universe")
                    named.add(identity(alternative[2], sort, known))
                require(named == {item for item in known if known[item] == sort}, "model-universe")
            case _:
                raise Refusal("model-declaration")
    require(formulas.keys() == SORTS.keys(), "missing-symbol")
    atoms = {key: identity(formulas[key], SORTS[key], known) for key in ("i", "j", "v", "w")}
    default, overrides = array_model(formulas["m"], known)
    addresses = set(overrides) | {atoms["i"], atoms["j"]} | {name for name in known if known[name] == "Addr"}
    values = set(overrides.values()) | {default, atoms["v"], atoms["w"]} | {name for name in known if known[name] == "Value"}
    memory = {address: overrides.get(address, default) for address in sorted(addresses)}
    require(len(addresses) <= 16 and len(values) <= 16, "domain-size")
    return {"addresses": sorted(addresses), "values": sorted(values), "model": atoms | {"m": memory}}


def evaluate(expr, symbols):
    """Interpret only the exact equality, negation, select and store fragment."""
    if isinstance(expr, str):
        return symbols[expr]
    match expr:
        case ("not", body):
            result = evaluate(body, symbols)
            assert type(result) is bool
            return not result
        case ("=", left, right):
            return evaluate(left, symbols) == evaluate(right, symbols)
        case ("select", array, address):
            return evaluate(array, symbols)[evaluate(address, symbols)]
        case ("store", array, address, value):
            return evaluate(array, symbols) | {evaluate(address, symbols): evaluate(value, symbols)}
        case _:
            raise Refusal("unsupported-term")


def witness(formulas, model):
    """Accept only when the complete finite interpretation satisfies every exact assertion."""
    symbols = model["model"]
    require(set(symbols["m"]) == set(model["addresses"]) and bool(model["values"]), "incomplete-array")
    require(symbols["i"] in model["addresses"] and symbols["j"] in model["addresses"], "atom-sort")
    require(all(value in model["values"] for value in (symbols["v"], symbols["w"], *symbols["m"].values())),
            "atom-sort")
    require(all(evaluate(term, symbols) is True for term in formulas), "assertion-failed")


def rejected(fn, expected):
    """Distinguish unsupported model structure from a falsified assertion."""
    try:
        fn()
    except Refusal as result:
        assert str(result) == expected
        return str(result)
    raise AssertionError(expected)


def print_form(node):
    """Render the already parsed fixture tree for one missing-definition control."""
    return node if isinstance(node, str) else "(" + " ".join(map(print_form, node)) + ")"


def pinned(path):
    """Check archived evidence and the reused parser source against Git."""
    raw = path.read_bytes()
    assert raw == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return raw


def main():
    """Request and check full finite model interpretations for the three recorded SAT cases."""
    cli = argparse.ArgumentParser(description=__doc__)
    for tool in ("z3", "cvc5"):
        cli.add_argument(tool, type=lambda raw: Path(raw).resolve(strict=True))
    args = cli.parse_args()
    earlier = pinned(BASE)
    parser_source = pinned(PARSER)
    parse = runpy.run_path(str(PARSER))["sexps"]
    cases = json.loads(earlier)["solver_results"]
    outcomes = {}
    controls = {}
    for name in CASES:
        record = cases[name]
        assert all(row["stdout"] == "sat\n" for row in record["engines"].values())
        statements = [node[1] for node in parse(record["wire"]) if node[0] == "assert"]
        wire = "(set-option :produce-models true)\n" + record["wire"].replace("(exit)", "(get-model)\n(exit)")
        assert record["sha256"] == sha256(record["wire"].encode()).hexdigest()
        outcomes[name] = {"wire": wire, "source_query_sha256": record["sha256"], "models": {}}
        for engine, flags in (("z3", ["-in", "-smt2"]), ("cvc5", ["--lang=smt2"])):
            tool = getattr(args, engine)
            response = subprocess.run([tool, *flags], input=wire, text=True, env=environ | {"LC_ALL": "C"},
                                      capture_output=True, check=True, timeout=20)
            assert not response.stderr
            decoded = decode(response.stdout, parse)
            witness(statements, decoded)
            outcomes[name]["models"][engine] = {"stdout": response.stdout, "interpretation": decoded}
            if name == "alias_frame_witness":
                symbols = decoded["model"]
                absent = decoded | {"model": symbols | {"m": {}}}
                equal = decoded | {"model": symbols | {"v": symbols["m"][symbols["i"]]}}
                model_text = "\n".join(line.split(";", 1)[0] for line in response.stdout.splitlines()[1:])
                raw_model, = parse(model_text)
                shortened = "sat\n" + print_form(tuple(form for form in raw_model if form[:2] != ("define-fun", "i"))) + "\n"
                controls[engine] = {
                    "missing_array_entries": rejected(lambda: witness(statements, absent), "incomplete-array"),
                    "erased_written_value_difference": rejected(lambda: witness(statements, equal), "assertion-failed"),
                    "missing_model_definition": rejected(lambda: decode(shortened, parse), "missing-symbol"),
                    "truncated_model": rejected(lambda: decode(response.stdout.rstrip()[:-1], parse), "model-syntax"),
                }
    print(json.dumps({
        "source_revision": PIN, "python": platform.python_version(),
        "base_receipt_sha256": sha256(earlier).hexdigest(), "parser_sha256": sha256(parser_source).hexdigest(),
        "tools_sha256": {name: sha256(tool.read_bytes()).hexdigest() for name, tool in vars(args).items()},
        "cases": outcomes, "controls": controls,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
