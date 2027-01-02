"""Compare two real Outlines indexes on archived staged proposal tokens."""

import argparse
import ast
import base64
from collections import Counter
from copy import deepcopy
from hashlib import sha256
from importlib.metadata import distribution, version
import itertools
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile
from typing import Literal
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
STUDY = "research/language-design/RT-01/BAML-INHERITED-LIVE-01/"
SCOPES = ("held-rebind-04", "held-pin-06", "held-order-07")


def compact(value):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False)


def closed(properties):
    return {"type": "object", "properties": properties, "required": list(properties), "additionalProperties": False}


def handwritten():
    stages = closed({"binding": {"enum": ["primary", "alternate"], "type": "string"},
                     "source": {"type": "string"}})
    return closed({
        "task": {"enum": list(SCOPES), "type": "string"},
        "profile": {"const": "infix/1", "type": "string"},
        "stages": {"type": "array", "items": stages, "minItems": 2, "maxItems": 2},
    })


def archive(filename):
    command = ["git", "-C", str(ROOT)]
    path = f"{PROTOCOL['baseline']}:{STUDY}{filename}"
    assert subprocess.check_output([*command, "rev-parse", path], text=True).strip() == PROTOCOL["inputs"][filename]
    return json.loads(subprocess.check_output([*command, "show", path]))


def unique_fields(entries):
    value = dict(entries)
    if len(value) != len(entries):
        raise ValueError("duplicate")
    return value


def digest(data):
    return sha256(data).hexdigest()


def rows_from_live():
    raw = archive("live-replies.json")
    rows = [{"family": "live", "case": item["case"], "attempt": item["attempt"], "text": item["text"]}
            for item in raw["replies"]]
    assert len(rows) == 9
    for row in rows[:3]:
        assert row["case"].endswith("/bare") and row["attempt"] == 1
    for row in rows[:3]:
        source = json.loads(row["text"], object_pairs_hook=unique_fields)
        family = {"compact": source, "property_order": dict(reversed(list(source.items())))}
        family["wrong_issued_task"] = source | {"task": next(scope for scope in SCOPES if scope != source["task"])}
        family["wrong_binding"] = deepcopy(source)
        first = family["wrong_binding"]["stages"][0]
        first["binding"] = "primary" if first["binding"] == "alternate" else "alternate"
        family["missing_stage"] = source | {"stages": source["stages"][:1]}
        family["extra_field"] = source | {"extra": True}
        if source["task"] == "held-order-07":
            wrong = family["wrong_effect_order"] = deepcopy(source)
            before = wrong["stages"][0]["source"]
            assert 'emit("right", (x + 0)), emit("left", x)' in before
            wrong["stages"][0]["source"] = before.replace(
                'emit("right", (x + 0)), emit("left", x)', 'emit("left", x), emit("right", (x + 0))')
        rows.extend({"family": label, "case": row["case"], "text": compact(value)}
                    for label, value in family.items())
    return rows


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


def match(index, tokens, eos):
    state = index.get_initial_state()
    transitions = 0
    for token in tokens:
        state = index.get_next_state(state, token)
        if state is None:
            return {"admitted": False, "successful_transitions": transitions, "attempted_tokens": transitions + 1}
        transitions += 1
    return {"admitted": index.is_final_state(state) and eos in index.get_allowed_tokens(state),
            "successful_transitions": transitions, "attempted_tokens": transitions}


def independent_tokenizer(directory, rows):
    for relative in ("js-tiktoken-1.0.21.tgz", "base64-js-1.5.1.tgz",
                     "node_modules/js-tiktoken/dist/ranks/o200k_base.cjs"):
        artifact = directory / relative
        assert digest(artifact.read_bytes()) == PROTOCOL["artifacts"][artifact.name]
    for package, files in {"js-tiktoken-1.0.21": ["dist/index.cjs", "dist/ranks/o200k_base.cjs"],
                           "base64-js-1.5.1": ["index.js"]}.items():
        module, _ = package.rsplit("-", 1)
        with tarfile.open(directory / (package + ".tgz")) as sources:
            for suffix in files:
                assert sources.extractfile("package/" + suffix).read() == (
                    directory / "node_modules" / module / suffix).read_bytes()
    with tempfile.TemporaryDirectory() as runtime:
        texts = Path(runtime) / "texts.json"
        texts.write_text(compact([row["text"] for row in rows]))
        return json.loads(subprocess.check_output(["node", str(HERE / "tokenizer.cjs"), str(directory), str(texts)]))


def main():
    from outlines.types import JsonSchema
    from outlines_core import Index, Vocabulary
    from outlines_core.json_schema import build_regex_from_schema
    from pydantic import BaseModel, ConfigDict, Field

    class Stage(BaseModel):
        model_config = ConfigDict(extra="forbid", strict=True)
        binding: Literal["primary", "alternate"]
        source: str


    class StagedEdit(BaseModel):
        model_config = ConfigDict(extra="forbid", strict=True)
        task: Literal["held-rebind-04", "held-pin-06", "held-order-07"]
        profile: Literal["infix/1"]
        stages: list[Stage] = Field(min_length=2, max_length=2)

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tokenizer-tools", type=Path, required=True)
    parser.add_argument("--outlines-wheels", type=Path, required=True)
    args = parser.parse_args()
    packages = {name: version(name) for name in ("outlines", "outlines-core", "pydantic", "pydantic-core")}
    for name, installed in packages.items():
        wheel, = args.outlines_wheels.glob(name.replace("-", "_") + f"-{installed}-*.whl")
        assert digest(wheel.read_bytes()) == PROTOCOL["artifacts"][wheel.name]
        runtime = distribution(name)
        with ZipFile(wheel) as source:
            for path in source.namelist():
                if path.endswith((".py", ".so", ".pyi")) and ".data/" not in path:
                    assert source.read(path) == runtime.locate_file(path).read_bytes()
    rows = rows_from_live()
    tasks_blob = archive("tasks.json")
    tasks = {task["id"]: task for task in tasks_blob["tasks"]}
    data = independent_tokenizer(args.tokenizer_tools.resolve(), rows)
    eos = data["eos"]
    entries = {token: base64.b64decode(text, validate=True) for token, text in data["vocab"]}
    ids_by_bytes = {raw: token for token, raw in entries.items()}
    assert len(entries) == len(ids_by_bytes) == 199998 and eos not in entries
    assert all(bytes([value]) in ids_by_bytes for value in range(256))
    vocab = Vocabulary(eos, {raw: [token] for token, raw in entries.items()})
    schemas = {"handwritten": JsonSchema(compact(handwritten())), "typed": JsonSchema(StagedEdit)}
    regex = {name: build_regex_from_schema(schema.schema, schema.whitespace_pattern) for name, schema in schemas.items()}
    matchers = {name: Index(pattern, vocab) for name, pattern in regex.items()}
    outcomes = []
    by_cohort = {}
    for row, tokens in zip(rows, data["tokens"], strict=True):
        original = row["text"].encode()
        assert b"".join(entries[token] for token in tokens) == original
        alternate = [ids_by_bytes[bytes([value])] for value in original]
        scope = row["case"].split("/")[0]
        verdict = semantic(scope, parse(row["text"]), tasks, tasks_blob["integer_inputs"])
        verdicts = {name: {"canonical": match(index, tokens, eos), "byte_rank_path": match(index, alternate, eos)}
                    for name, index in matchers.items()}
        assert all(value == verdicts["typed"] for value in verdicts.values())
        assert all(value["canonical"]["admitted"] == value["byte_rank_path"]["admitted"]
                   for value in verdicts.values())
        labels = ("all", "live" if row["family"] == "live" else "controls")
        for label in labels:
            counts = by_cohort.setdefault(label, Counter())
            accepted = verdict == "accepted"
            admitted = verdicts["typed"]["canonical"]["admitted"]
            counts.update({"replies": 1, "independent_accepted": accepted, "grammar_admitted": admitted,
                           "grammar_and_independent_accepted": accepted and admitted,
                           "canonical_tokens": len(tokens), "response_bytes": len(original),
                           "canonical_examined_tokens": verdicts["typed"]["canonical"]["attempted_tokens"]})
        outcomes.append(row | {"canonical_tokens": tokens, "response_bytes": len(original),
                               "independent": verdict, "constraints": verdicts})
    assert by_cohort["live"]["independent_accepted"] == 6
    assert any(row["independent"] == "ordered-effects-refused" for row in outcomes if row["family"] == "wrong_effect_order")
    return {"packages": packages, "regular_vocabulary_size": len(entries), "eos": eos,
            "node": subprocess.check_output(["node", "--version"], text=True).strip(),
            "schema": {name: json.loads(value.schema) for name, value in schemas.items()},
            "regex_sha256": {name: digest(pattern.encode()) for name, pattern in regex.items()},
            "counts": by_cohort,
            "per_joint_accepted": {
                cohort: {key: tally[key] / tally["grammar_and_independent_accepted"]
                         for key in ("canonical_tokens", "canonical_examined_tokens", "response_bytes")}
                for cohort, tally in by_cohort.items()
            },
            "rows": outcomes}


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))
