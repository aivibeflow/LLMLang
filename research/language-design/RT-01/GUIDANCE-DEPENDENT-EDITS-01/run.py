"""Compare operation-dependent constraints in Guidance on fixed local model preferences."""

import argparse
from collections import Counter
from hashlib import sha256
from importlib.metadata import version
from itertools import product
import json
from pathlib import Path
import platform
import runpy
from tempfile import TemporaryDirectory
from unittest.mock import patch

from guidance import gen, select
from guidance.models import Mock

HERE = Path(__file__).resolve().parent
REPLAY = HERE.parent / "XGRAMMAR-SCALAR-REPLAY-01/verify_scalar.py"
BODY = ("41", "42")
PROVIDER = ("left", "right")
REVISIONS = ("r0", "r1")
OPS = ("replace_body", "pin_provider")
ROUTES = ("whole_independent_fields", "whole_dependent_fields", "staged")
SHAPES = {OPS[0]: ("body", BODY), OPS[1]: ("provider", PROVIDER)}
INDEPENDENT = r"(replace_body|pin_provider)\|(body|provider)\|(41|42|left|right)\|(r0|r1)"
DEPENDENT = r"(replace_body\|body\|(41|42)|pin_provider\|provider\|(left|right))\|(r0|r1)"


def reader(text):
    """Check the decoded proposal by explicit independent operation rules."""
    fields = text.split("|")
    if len(fields) != 4:
        return None
    operation, key, value, revision = fields
    if revision not in ("r0", "r1"):
        return None
    if operation == "replace_body":
        valid = key == "body" and value in ("41", "42")
    elif operation == "pin_provider":
        valid = key == "provider" and value in ("left", "right")
    else:
        valid = False
    return {"operation": operation, "key": key, "value": value, "revision": revision} if valid else None


def controls():
    """Supply one preferred mock completion and one field-compatible alternative."""
    for op, revision, ordinal, variant in product(OPS, REVISIONS, (0, 1),
                                                 ("valid", "wrong_field", "wrong_value", "both_wrong")):
        key, values = SHAPES[op]
        other_key, other_values = SHAPES[next(candidate for candidate in OPS if candidate != op)]
        preferred = (op, other_key if variant in ("wrong_field", "both_wrong") else key,
                     other_values[ordinal] if variant in ("wrong_value", "both_wrong") else values[ordinal], revision)
        yield variant, "|".join(preferred), "|".join((op, key, values[ordinal], revision))


def observe(route, preference, fallback):
    """Execute a complete Guidance route and count local mock engine interactions."""
    patterns = [f"<s>EDIT {part}<s>" for part in dict.fromkeys((preference, fallback))]
    state = Mock(byte_patterns=patterns, force=False) + "EDIT "
    engine = state._interpreter.engine
    with patch.object(engine, "get_logits", wraps=engine.get_logits) as calls:
        if route == "staged":
            state += select(list(OPS), name="operation")
            operation = state["operation"]
            key, values = SHAPES[operation]
            state += f"|{key}|"
            state += select(list(values), name="value")
            state += "|"
            state += select(list(REVISIONS), name="revision")
            raw = "|".join((operation, key, state["value"], state["revision"]))
            assert str(state).endswith(raw), str(state)
            segments = 3
        else:
            regex = INDEPENDENT if route == "whole_independent_fields" else DEPENDENT
            state += gen("edit", regex=regex, max_tokens=40)
            raw = state["edit"]
            segments = 1
    return {"reply": raw, "reader": reader(raw), "generation_segments": segments, "mock_logits_calls": calls.call_count}


def verify(binary, rows):
    """Send three admitted replacement bodies to the exact Toolchain authoring gate."""
    helpers = runpy.run_path(str(REPLAY))
    result = {}
    with TemporaryDirectory(prefix="llmlang-guidance-scalar-") as scratch:
        try:
            with helpers["server"](binary, Path(scratch) / "state") as client:
                for label, expected in (("correct", "replace_body|body|42|r1"),
                                        ("wrong", "replace_body|body|41|r1"),
                                        ("stale", "replace_body|body|42|r0")):
                    row = next(row for row in rows if row["variant"] == "valid" and row["preferred"] == expected)
                    actual = row["routes"]["staged"]["reader"]
                    assert all(result["reply"] == expected for result in row["routes"].values())
                    body = f"{{ return {actual['value']}; }}"
                    result[label] = helpers["validate"](client, f"guidance_{label}", body, actual["revision"] == "r0")
        finally:
            helpers["shutdown_suite_daemons"]()
    return result


def content(path):
    """Pin a test input byte-for-byte."""
    return sha256(path.read_bytes()).hexdigest()


def main():
    """Execute a seeded, local fixture with a common mock preference for all arms."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda arg: Path(arg).resolve(strict=True))
    args = parser.parse_args()
    rows = []
    for variant, preferred, fallback in controls():
        result = {route: observe(route, preferred, fallback) for route in ROUTES}
        rows.append({"variant": variant, "preferred": preferred, "fallback": fallback, "routes": result})
    totals = {}
    for route in ROUTES:
        counts = Counter()
        for row in rows:
            result = row["routes"][route]
            counts["emitted"] += 1
            counts["reader_refusals"] += result["reader"] is None
            counts["preferred_retained"] += result["reply"] == row["preferred"]
            counts["compatible_alternative"] += result["reply"] == row["fallback"]
            counts["generation_segments"] += result["generation_segments"]
            counts["mock_logits_calls"] += result["mock_logits_calls"]
        totals[route] = dict(counts)
    assert totals["staged"]["reader_refusals"] == totals["whole_dependent_fields"]["reader_refusals"] == 0
    print(json.dumps({
        "python": platform.python_version(),
        "packages": {name: version(name) for name in ("guidance", "llguidance", "numpy", "guidance-stitch")},
        "sources": {"runner": content(Path(__file__)), "server": content(args.server), "scalar_fixture": content(REPLAY)},
        "totals": totals, "rows": rows, "server": verify(args.server, rows),
    }, indent=2))


if __name__ == "__main__":
    main()
