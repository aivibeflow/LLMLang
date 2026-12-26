"""Finite replay of pinned projection ASTs. No source text or generated code is evaluated."""

from collections import Counter
import operator


class Return(Exception):
    pass


class Continue(Exception):
    pass


class Break(Exception):
    pass


class Buffer(bytearray):
    def __init__(self, capacity, fail=None):
        super().__init__()
        self.capacity = capacity
        self.fail = fail
        self.chunks = []

    def append_bytes(self, src):
        assert len(self) + len(src) <= self.capacity
        if self.fail == len(self.chunks):
            return False
        self.chunks.append(bytes(src))
        self.extend(src)
        return True


def word(value, ty, cast=False):
    bits = {"u8": 8, "u32": 32, "i32": 32, "i64": 64, "usize": 64, "u64": 64}[ty]
    lower = -(1 << (bits - 1)) if ty.startswith("i") else 0
    if cast:
        value = (value - lower) % (1 << bits) + lower
    assert lower <= value < lower + (1 << bits)
    return value


VECTORS = {
    "stdlib.to_vec": "2586a4057dfe353139650e34f95ac01cb28ed18d4efc279fd853a9e82444f628",
    "stdlib.extend_from_slice": "9293088e7264fc9ac352b2c2a434e5e315c3ec8c8baec69b9550939b5456e6fc",
    "stdlib.append_bytes": "c9272f7797e3d75f84560efffdd7dec6bfcd8e4295d5076bd1cf6a5bb0cfb18a",
}


COMPARE = {
    "equal": operator.eq,
    "not_equal": operator.ne,
    "greater": operator.gt,
    "less": operator.lt,
    "greater_or_equal": operator.ge,
    "less_or_equal": operator.le,
}
ARITHMETIC = {
    "add": operator.add,
    "subtract": operator.sub,
    "multiply": operator.mul,
    "divide": operator.floordiv,
}


class Trace:
    """Only entered after graph identity, typed source and ledger checks."""

    def __init__(self, table, evidence):
        self.members = evidence["members"]
        self.roles = {v["implementation"]: k for k, v in self.members.items()}
        self.bodies = {
            role: table["functions"][pin]["semanticBody"]["body"] for pin, role in self.roles.items()
        }
        self.calls = Counter()
        self.branches = Counter()
        self.windows = []
        self.edges = Counter()
        self.vectors = []

    def edge(self, caller, ref):
        pin = ref["impl_hash"]
        assert any(
            c["callee_impl_hash"] == pin
            and c["required_contract_hash"] == ref["required_contract_hash"]
            and c["obligation"]
            for c in self.members[caller]["calls"]
        )
        name = self.roles[pin]
        self.edges[caller, name] += 1
        return name

    def package(self, role, ref, args):
        # The upstream ledger fixes the selected binding, obligations and
        # linked evidence. These are conditional normal-path observations.
        interface = ref["qualified_interface"]
        assert ref["package_slot"] == "stdlib"
        assert any(
            c["owner"] == "stdlib"
            and c["callee_impl_hash"] == VECTORS[interface]
            and c["required_contract_hash"] == ref["required_contract_hash"]
            for c in self.members[role]["calls"]
        )
        self.edges[role, interface] += 1
        if interface == "stdlib.append_bytes":
            out, src = args
            assert isinstance(out, Buffer)
            return out.append_bytes(src)
        if interface == "stdlib.to_vec":
            (src,) = args
            out = bytearray(src)
            self.vectors.append((out, [bytes(src)]))
            return out
        assert interface == "stdlib.extend_from_slice"
        out, src = args
        (chunks,) = [parts for dest, parts in self.vectors if dest is out]
        chunks.append(bytes(src))
        out.extend(src)

    def call(self, role, *args):
        self.calls[role] += 1
        body = self.bodies[role]
        assert len(body["parameters"]) == len(args)
        env = dict(enumerate(args))
        types = dict(enumerate(body["parameters"]))

        def scalar(x):
            k = x["kind"]
            if k == "binding":
                return types[x["id"]]
            if k == "integer":
                return x["ty"]
            if k == "i64":
                return k
            if k in ("integer_conversion", "word_cast"):
                return x["target"]
            if k == "word_shift":
                return scalar(x["operand"])
            if k in ("slice_len", "allocation_len", "allocation_capacity"):
                return "usize"
            if k in ("bitwise_or", "checked_arithmetic"):
                return scalar(x["left"])
            if k == "index":
                return "u8"
            raise AssertionError((role, k))

        def evaluate(x):
            k = x["kind"]
            if k == "binding":
                return env[x["id"]]
            if k == "integer":
                return word(int(x["value"]), x["ty"])
            if k == "i64":
                return word(x["value"], "i64")
            if k == "bool":
                return x["value"]
            if k == "byte_string":
                return bytes(x["bytes"])
            if k == "array_literal":
                result = [evaluate(v) for v in x["elements"]]
                assert len(result) == x["length"]
                return result
            if k == "slice_len":
                return len(evaluate(x["operand"]))
            if k == "index":
                base = evaluate(x["base"])
                at = evaluate(x["index"])
                assert 0 <= at < len(base)
                return base[at]
            if k == "range_slice":
                base = evaluate(x["base"])
                start = evaluate(x["start"])
                stop = evaluate(x["end"]) if "end" in x else len(base)
                assert 0 <= start <= stop <= len(base)
                return base[start:stop]
            if k == "logical_and":
                return evaluate(x["left"]) and evaluate(x["right"])
            if k == "logical_or":
                return evaluate(x["left"]) or evaluate(x["right"])
            if k == "logical_not":
                return not evaluate(x["operand"])
            if k == "compare":
                return COMPARE[x["operator"]](evaluate(x["left"]), evaluate(x["right"]))
            if k == "checked_arithmetic":
                a, b = evaluate(x["left"]), evaluate(x["right"])
                ty = scalar(x)
                if x["operator"] == "divide":
                    assert a >= 0 and b > 0
                return word(ARITHMETIC[x["operator"]](word(a, ty), word(b, ty)), ty)
            if k in ("integer_conversion", "word_cast"):
                a = word(evaluate(x["operand"]), x["source"])
                return word(a, x["target"], k == "word_cast")
            if k == "bitwise_or":
                return evaluate(x["left"]) | evaluate(x["right"])
            if k == "word_shift":
                a = evaluate(x["operand"])
                n = x["count"]
                assert 0 <= n < 32 and a >= 0
                return word(a << n if x["left_shift"] else a >> n, scalar(x))
            if k in ("allocation_len", "allocation_capacity"):
                owner = evaluate(x["owner"])
                return len(owner) if k == "allocation_len" else owner.capacity
            if k in ("ok", "err"):
                return (k, evaluate(x["operand"]))
            if k in ("direct_call", "package_call"):
                params = [evaluate(v) for v in x["arguments"]]
                ref = x["reference"]
                if k == "package_call":
                    return self.package(role, ref, params)
                target = self.edge(role, ref)
                value = self.call(target, *params)
                if target == "field_end":
                    data, at = params
                    assert 0 <= at <= len(data) < 2**64 - 1
                    stop = at + 4 + int.from_bytes(data[at : at + 4], "little")
                    assert value == (stop if stop <= len(data) else len(data) + 1)
                    self.windows.append((at, value))
                return value
            raise AssertionError((role, k))

        def statements(seq):
            for x in seq:
                k = x["kind"]
                if k in ("let", "temp_let"):
                    types[x["id"]] = x["ty"]
                    env[x["id"]] = evaluate(x["initializer"])
                elif k == "assign":
                    place = x["place"]
                    v = evaluate(x["value"])
                    if place["kind"] == "local":
                        env[place["id"]] = v
                    else:
                        assert place["kind"] == "element"
                        base = evaluate(place["base"])
                        at = evaluate(place["index"])
                        assert 0 <= at < len(base)
                        base[at] = v
                elif k == "return":
                    raise Return(evaluate(x["value"]))
                elif k == "continue":
                    raise Continue()
                elif k == "break":
                    raise Break()
                elif k == "discard":
                    evaluate(x["value"])
                elif k == "block":
                    statements(x["statements"])
                elif k == "if":
                    cond = evaluate(x["condition"])
                    assert type(cond) is bool
                    self.branches[role, cond] += 1
                    statements(x["then_branch" if cond else "else_branch"])
                elif k == "while":
                    try:
                        while evaluate(x["condition"]):
                            try:
                                statements(x["body"])
                            except Continue:
                                continue
                    except Break:
                        pass
                elif k == "for":
                    for v in evaluate(x["iterator"]):
                        env[x["pattern"]["id"]] = v
                        statements(x["body"])
                elif k == "match":
                    value = evaluate(x["scrutinee"])
                    for arm in x["arms"]:
                        p = arm["pattern"]
                        if p["kind"] == "byte_ranges":
                            if not any(r["start"] <= value <= r["end"] for r in p["ranges"]):
                                continue
                        elif p["kind"] == "ok":
                            # The checked stride call on this path returned
                            # an I32 without overflowing. Errors are not Ok.
                            assert "checked_scalar" in x["scrutinee"]["signature"] and type(value) is int
                            env[p["payload"]["id"]] = value
                        else:
                            assert p["kind"] == "wildcard"
                        statements(arm["statements"])
                        break
                    else:
                        raise AssertionError("missing match")
                else:
                    raise AssertionError((role, k))

        try:
            statements(body["statements"])
        except Return as r:
            return r.args[0]
        raise AssertionError(role)
