"""Offline SAT transport for a separately authenticated inspection slot.

No workspace or solver access. The caller must independently validate the
manifest, inspection and process record before supplying the expected pins.
"""
from hashlib import sha256
import re

from .joint_model import Invalid, Missing, Observation, _eval, _value
from .obligation_ir import Array, MAX_INDEX, UnsupportedConstruct, decode
from .sequence_inspection import forms, lift

_SORT = {"Int": "Int", "Bool": "Bool", "BV8": ["_", "BitVec", "8"]}
_MAXIMUM = ["define-fun", "max_usize", [], "Int", str(MAX_INDEX)]


def _sort(name):
    if name.startswith("Array:"):
        return ["Array", "Int", _SORT[name[6:]]]
    return _SORT[name]


def _decimal(atom):
    if not isinstance(atom, str) or not re.fullmatch("0|[1-9][0-9]*", atom):
        raise Invalid
    if len(atom) > 256:
        raise UnsupportedConstruct("integer transport limit")
    return int(atom)


def _literal(sort, node):
    if (isinstance(node, str) and node not in ("true", "false")
            and re.fullmatch("[a-zA-Z_][a-zA-Z_0-9]*", node)):
        raise UnsupportedConstruct("symbolic model value")
    if sort == "Int":
        match node:
            case ["-", magnitude]:
                value = _decimal(magnitude)
                if not value:
                    raise Invalid
                return -value
            case str():
                return _decimal(node)
    if sort == "Bool" and node in ("true", "false"):
        return node == "true"
    if sort == "BV8":
        match node:
            case str(s) if re.fullmatch("#x[0-9A-Fa-f]{2}", s):
                return bytes.fromhex(s[2:])
            case str(s) if re.fullmatch("#b[01]{8}", s):
                return bytes([int(s[2:], 2)])
            case ["_", str(token), "8"] if token.startswith("bv"):
                value = _decimal(token[2:])
                if value <= 255:
                    return bytes([value])
                raise Invalid
    if isinstance(node, list) and node and node[0] not in ("_", "-"):
        raise UnsupportedConstruct("nonliteral model expression")
    raise Invalid


def _array(sort, node):
    element = sort[6:]
    cells = {}
    # Traverse outermost first. The raw reply preserves every shadowed
    # write. Validate even those writes before discarding duplicates.
    while isinstance(node, list) and node and node[0] == "store":
        if len(node) != 4:
            raise Invalid
        _, node, key, item = node
        cells.setdefault(_literal("Int", key), _literal(element, item))
    if not node:
        raise Missing
    if not isinstance(node, list) or node[0] != ["as", "const", _sort(sort)]:
        if isinstance(node, list) and isinstance(node[0], list) and node[0][:1] == ["as"]:
            raise Invalid
        raise UnsupportedConstruct("expected a typed constant array")
    if len(node) == 1:
        raise Missing
    if len(node) != 2:
        raise Invalid
    return Array(_literal(element, node[1]), tuple(sorted(cells.items())))


def decode_model(raw, query):
    """Decode one get-model reply against every declaration, including unused ones."""
    if type(raw) is not bytes:
        raise Invalid
    if len(raw) > 65536:
        raise UnsupportedConstruct("model transport limit")
    if not raw.strip(b" \t\r\n"):
        raise Missing
    if re.search(rb"[^\x20-\x7e\t\n\r]", raw):
        raise Invalid
    try:
        parsed = forms(raw.decode("ascii"))
    except UnsupportedConstruct as exc:
        if str(exc) == "nested input":
            raise
        raise Invalid from exc
    if len(parsed) != 1 or not isinstance(parsed[0], list):
        raise Invalid
    symbols = query.symbols()
    seen, values = set(), {}
    for definition in parsed[0]:
        match definition:
            case ["define-fun", str(name), [], declared, value] if name not in seen:
                seen.add(name)
                if definition == _MAXIMUM and name not in symbols:
                    continue
                if name not in symbols or declared != _sort(symbols[name]):
                    raise Invalid
                sort = symbols[name]
                values[name] = (_array if sort.startswith("Array:") else _literal)(sort, value)
            case _:
                raise Invalid
    if values.keys() != symbols.keys():
        raise Missing
    return values


def session_digest(slot, stdin, stdout):
    """Bind exact transcript bytes to the validated case/role receipt bytes."""
    digest = sha256(b"llmlang.scan-model-session/1\x00")
    for field in (slot, stdin, stdout):
        digest.update(len(field).to_bytes(8, "big"))
        digest.update(field)
    return digest.digest()


def replay_sat(expected_slot, canonical, conditions, expected_digest, slot, stdin, stdout):
    """Check one clean SAT session against external pins. Never infer UNSAT."""
    fields = expected_slot, canonical, conditions, expected_digest, slot, stdin, stdout
    if any(type(field) is not bytes or not field for field in fields):
        return Observation("invalid")
    if (slot != expected_slot or stdin != conditions + b"\n(check-sat)\n(get-model)\n(exit)\n"
            or session_digest(slot, stdin, stdout) != expected_digest):
        return Observation("identity")
    try:
        query = decode(canonical)
        if (re.search(rb"[^\x20-\x7e\t\n\r]", conditions)
                or lift(conditions.decode("ascii")) != query):
            return Observation("identity")
        status, newline, raw = stdout.partition(b"\n")
        if status != b"sat" or not newline:
            return Observation("invalid")
        values = decode_model(raw, query)
        env = {k: _value(sort, values[k]) for k, sort in query.symbols().items()}
        premises = tuple(_eval(p, env) for p in query.premises)
        violation = _eval(query.violation, env)
    except Missing:
        return Observation("missing")
    except Invalid:
        return Observation("invalid")
    except UnsupportedConstruct:
        return Observation("unsupported")
    if not all(premises):
        return Observation("premise_failed", premises, violation)
    return Observation("witness" if violation else "non_witness", premises, violation)
