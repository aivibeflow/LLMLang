"""Offline evidence inspection for the sequence verifier's Boolean fragment."""

from dataclasses import dataclass
import hashlib
import json
import re
from typing import Union

PROFILE = "sequence-bool/v1"
PROOF = "llmlang-bool-enumeration/v1"
MODEL = "bool-assignment/v1"
CAPABILITIES = {"profile": PROFILE, "evidence": (PROOF, MODEL),
                "commands": ("declare-const", "assert"), "max_bytes": 8192,
                "max_variables": 8, "max_assertions": 256, "max_depth": 64,
                "max_rows": 256}
Term = Union[str, tuple["Term", ...]]


class Unsupported(ValueError):
    pass


class Limit(ValueError):
    pass


def require(test):
    if not test:
        raise Unsupported()


def bound(test):
    if not test:
        raise Limit()


def parse(wire: str):
    """Read only the assertion stream used by boolean_certificates.rs."""
    require(type(wire) is str and wire.isascii())
    bound(len(wire) <= 8192)
    stack, commands = [], []
    for token in re.findall(r"[()]|[^() \t\r\n\f]+", wire):
        if token == "(":
            bound(len(stack) < 66)
            stack.append([])
        elif token == ")":
            require(stack and stack[-1])
            term = tuple(stack.pop())
            (stack[-1] if stack else commands).append(term)
        else:
            require(stack)
            stack[-1].append(token)
    require(not stack)
    names, assertions = [], []
    for cmd in commands:
        if len(cmd) == 3 and cmd[0] == "declare-const" and cmd[2] == "Bool":
            require(not assertions)
            names.append(cmd[1])
        elif len(cmd) == 2 and cmd[0] == "assert":
            assertions.append(cmd[1])
        else:
            raise Unsupported()
    return Query(tuple(names), tuple(assertions))


@dataclass(frozen=True)
class Query:
    names: tuple[str, ...]
    assertions: tuple[Term, ...]

    def __post_init__(self):
        require(type(self.names) is tuple and type(self.assertions) is tuple and self.assertions)
        bound(len(self.names) <= 8 and len(self.assertions) <= 256)
        for name in self.names:
            require(type(name) is str and re.fullmatch("[A-Za-z][A-Za-z0-9_]*", name)
                    and name not in ("true", "false"))
        require(len(set(self.names)) == len(self.names))
        remaining = 8192 - sum(len(name) + 22 for name in self.names)

        def validate(term, depth):
            nonlocal remaining
            bound(depth <= 64 and remaining > 0)
            if type(term) is str:
                require(term in self.names or term in ("true", "false"))
                remaining -= len(term)
            else:
                require(type(term) is tuple and term and type(term[0]) is str)
                op = term[0]
                require((op == "not" and len(term) == 2)
                        or (op in ("=", "=>") and len(term) == 3)
                        or (op in ("or", "and") and len(term) >= 3))
                remaining -= len(op) + len(term) + 1
                bound(remaining > 0)
                for child in term[1:]:
                    validate(child, depth + 1)
        for assertion in self.assertions:
            remaining -= 10
            validate(assertion, 0)
        bound(remaining >= -1)

    def export(self):
        def render(term):
            return term if isinstance(term, str) else "(" + " ".join(map(render, term)) + ")"
        return "\n".join([f"(declare-const {n} Bool)" for n in self.names]
                         + [f"(assert {render(a)})" for a in self.assertions])

    def value(self, term, row):
        if isinstance(term, str):
            if term in ("true", "false"):
                return term == "true"
            return bool(row & (1 << self.names.index(term)))
        values = [self.value(child, row) for child in term[1:]]
        if term[0] == "and":
            return all(values)
        if term[0] == "or":
            return any(values)
        if term[0] == "not":
            return not values[0]
        if term[0] == "=":
            return values[0] == values[1]
        return not values[0] or values[1]


@dataclass(frozen=True)
class Subject:
    language_version: str
    language_component_registry_digest: str
    run_id: str
    obligation_hash: str
    verification_context_hash: str
    implementation: str

    def __post_init__(self):
        require(type(self.language_version) is str and
                re.fullmatch(r"[0-9]+(?:\.[0-9]+)*", self.language_version))
        for item in (self.language_component_registry_digest, self.run_id,
                     self.obligation_hash, self.verification_context_hash, self.implementation):
            require(type(item) is str and re.fullmatch("[a-f0-9]{64}", item))


def inspect(query: Query, expected: Subject, actual: Subject, evidence: str,
            payload: Union[bytes, dict[str, bool]], *, profile=PROFILE, wire=None,
            rows=256, cancelled=lambda: False):
    """Check a pinned subject. Never grant workspace admission or fall back to solving."""
    try:
        require(type(expected) is Subject and type(actual) is Subject and type(query) is Query)
        require(profile == PROFILE and evidence in (PROOF, MODEL))
        require(type(rows) is int and 0 <= rows <= 256)
        if actual != expected:
            return {"status": "stale"}
        if wire is not None and parse(wire) != query:
            return {"status": "stale"}
        if wire is None:
            wire = query.export()
        encoded = json.dumps([PROOF, actual.language_version,
                              actual.language_component_registry_digest, wire],
                             separators=(",", ":")).encode()
        key = hashlib.sha256(encoded).hexdigest()
        count = 1 << len(query.names)
        if evidence == PROOF:
            if type(payload) is not bytes or len(payload) != 64 + count or payload[:64] != key.encode():
                return {"status": "invalid"}
            work = range(count)
        else:
            if (type(payload) is not dict or set(payload) != set(query.names)
                    or any(type(v) is not bool for v in payload.values())):
                return {"status": "invalid"}
            work = [sum(int(payload[n]) << i for i, n in enumerate(query.names))]
        for index, row in enumerate(work):
            if cancelled():
                return {"status": "cancelled"}
            bound(index < rows)
            if evidence == PROOF:
                choice = payload[64 + row]
                if choice >= len(query.assertions) or query.value(query.assertions[choice], row):
                    return {"status": "invalid"}
            elif not all(query.value(a, row) for a in query.assertions):
                return {"status": "invalid"}
        if cancelled():
            return {"status": "cancelled"}
        return {"status": "unsat" if evidence == PROOF else "sat", "key": key,
                "evidence": evidence, "canonical": query.export(), "rows": len(work)}
    except Limit:
        return {"status": "limit"}
    except Unsupported:
        return {"status": "unsupported"}


def unique(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs))
    return obj


def request(raw):
    try:
        bound(len(raw) <= 65536)
        data = json.loads(raw, object_pairs_hook=unique)
        require(type(data) is dict and set(data) ==
                {"profile", "evidence", "expected", "subject", "wire", "payload", "rows"})
        payload = data["payload"]
        if data["evidence"] == PROOF:
            require(type(payload) is list and len(payload) <= 320 and
                    all(type(x) is int and 0 <= x <= 255 for x in payload))
            payload = bytes(payload)
        return inspect(parse(data["wire"]), Subject(**data["expected"]), Subject(**data["subject"]),
                       data["evidence"], payload, profile=data["profile"],
                       wire=data["wire"], rows=data["rows"])
    except Limit:
        return {"status": "limit"}
    except (TypeError, ValueError, RecursionError):
        return {"status": "unsupported"}
