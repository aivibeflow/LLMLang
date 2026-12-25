NAME = "checked_replace"
PACKAGE = {"package_name": NAME}
CREATE = {"name": NAME, "unified": True, "language_version": "2.5.8.1.1"}
SIG = "(n: I64) -> I64"
OLD = "{ let value = n + 1; return value; }"
NEW = "{ return n + 1; }"
WRONG = "{ return n + 2; }"
RULES = [
    dict(kind="ensures", predicate="result == n + 1"),
    dict(kind="error_declaration", error_label="ArithmeticOverflow"),
    dict(kind="error_guard", error_label="ArithmeticOverflow", predicate="n == 9223372036854775807"),
]
SAMPLES = [-(2**63), -1, 0, 1, 2**63 - 2, 2**63 - 1]


def function(body, contract):
    return dict(op="put_function", id="f", signature=SIG, provided_contract=contract, canonical_body=body)


def bind(api, previous):
    return dict(op="bind", interface=api, implementation={"local": "f"}, expected_implementation=previous)


def original(body=OLD):
    goal = {"local": "goal"}
    return [
        dict(op="put_contract", id="goal", rules=RULES),
        function(body, goal),
        dict(op="put_interface", id="api", name=NAME + ".f", signature=SIG, public_contract=goal),
        bind({"local": "api"}, None),
    ]


def change(ids, body=NEW):
    return [function(body, ids["goal"]), bind(ids["api"], ids["f"])]
