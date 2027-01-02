"""Compare Outlines runtime constraints for typed and handwritten scalar edits."""

from collections import Counter
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
from typing import Literal

from outlines.types import JsonSchema
from outlines_core import Index, Vocabulary
from outlines_core.json_schema import build_regex_from_schema
from pydantic import BaseModel, ConfigDict, ValidationError

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PRIOR = HERE.parent / "XGRAMMAR-SCALAR-REPLAY-01"
SCHEMA = PRIOR / "edit.schema.json"
CORPUS = PRIOR / "evidence.json"
STOP = 128


class ScalarEdit(BaseModel):
    """A closed scalar reply shape for use as an Outlines output constraint."""

    model_config = ConfigDict(extra="forbid", strict=True)
    op: Literal["replace_body"]
    expected_revision: Literal["r0", "r1"]
    body: str


def unique_pairs(pairs):
    """Reject duplicate decoded keys before comparing the closed field set."""
    result = {}
    for name, value in pairs:
        if name in result:
            raise ValueError("duplicate key")
        result[name] = value
    return result


def reference(text):
    """Check JSON decoding and the exact shape independently of the two schemas."""
    try:
        value = json.loads(text, object_pairs_hook=unique_pairs)
    except ValueError:
        return False
    return (type(value) is dict and set(value) == {"op", "expected_revision", "body"}
            and value["op"] == "replace_body" and value["expected_revision"] in ("r0", "r1")
            and type(value["body"]) is str)


def typed_parser(text):
    """Observe standalone Pydantic admission independently of constraint compilation."""
    try:
        ScalarEdit.model_validate_json(text)
    except ValidationError:
        return False
    return True


def admission(index, text):
    """Require every byte to transition and an explicit stop token to be allowed."""
    state = index.get_initial_state()
    for token in text.encode("ascii"):
        state = index.get_next_state(state, token)
        if state is None:
            return False
    return index.is_final_state(state) and STOP in index.get_allowed_tokens(state)


def digest(value):
    """Hash the exact UTF-8 or binary encoding of a pinned input."""
    return sha256(value).hexdigest()


def main():
    """Replay both equivalent edit shapes under the same vocabulary and workload."""
    variants = {
        "handwritten": JsonSchema(SCHEMA.read_text()),
        "model": JsonSchema(ScalarEdit),
    }
    vocab = Vocabulary(STOP, {bytes([i]): [i] for i in range(STOP)})
    schemas = {name: json.loads(value.schema) for name, value in variants.items()}
    regexes = {name: build_regex_from_schema(schema.schema, schema.whitespace_pattern)
               for name, schema in variants.items()}
    indexes = {name: Index(regex, vocab) for name, regex in regexes.items()}
    counts = {name: {} for name in (*indexes, "typed_parser", "archived_xgrammar")}
    records = []
    for case in json.loads(CORPUS.read_text())["rows"]:
        text = case["payload"]
        target = reference(text)
        assert target == case["reference"], case
        answers = {name: admission(index, text) for name, index in indexes.items()}
        answers.update(typed_parser=typed_parser(text), archived_xgrammar=case["grammar"])
        for name, actual in answers.items():
            tally = counts[name].setdefault(case["family"], Counter())
            outcome = ("same_accept" if target else "same_reject") if actual == target else (
                "extra_accept" if actual else "extra_reject")
            tally[outcome] += 1
        records.append({"family": case["family"], "payload": text, "reference": target, **answers})
    assert len(records) == 350 and len({row["payload"] for row in records}) == 346
    print(json.dumps({
        "python": platform.python_version(),
        "packages": {name: version(name) for name in ("outlines", "outlines-core", "pydantic", "pydantic-core")},
        "source_sha256": {item.relative_to(ROOT).as_posix(): digest(item.read_bytes())
                          for item in (SCHEMA, CORPUS, Path(__file__))},
        "stop": STOP, "schemas": schemas, "regex_sha256": {name: digest(regex.encode()) for name, regex in regexes.items()},
        "by_family": counts, "records": records,
    }, indent=2))


if __name__ == "__main__":
    main()
