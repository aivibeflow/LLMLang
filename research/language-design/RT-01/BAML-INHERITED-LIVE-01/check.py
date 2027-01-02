"""Replay both parsers on the same recorded live assistant text and verify staged semantics."""

import argparse
from collections import Counter
from hashlib import sha256
from importlib.metadata import version
from itertools import product
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
BASE = json.loads((HERE / "protocol.json").read_bytes())["baseline"]
OLD = Path("research/language-design/RT-01/BAML-STAGED-PARSER-01")
STAGED = Path("research/language-design/RT-31/STAGED-AUTHORING-CORPUS-01")


def digest(raw):
    """Identify the exact shared reply and configuration bytes."""
    return sha256(raw).hexdigest()


def bind(root):
    """Check parser, schema and semantic frontend sources against Git."""
    archive = json.loads((root / STAGED / "evidence.json").read_bytes())
    paths = [OLD / "check.py", OLD / "baml_src/main.baml", STAGED / "run.py", STAGED / "tasks.json"]
    paths.extend(Path(name) for name in archive["source_sha256"])
    result = {}
    for path in dict.fromkeys(paths):
        raw = subprocess.check_output(["git", "-C", root, "show", f"{BASE}:{path}"])
        assert raw == (root / path).read_bytes()
        result[str(path)] = digest(raw)
    return result


def independent_plan(root, api, cases):
    """Check disjoint intermediate states and negative controls before evaluating any reply."""
    profile = cases["profile"]
    inputs = tuple(product(cases["integer_inputs"], (False, True)))
    prior = json.loads((root / STAGED / "tasks.json").read_bytes())
    prior_states = [state for task in prior["tasks"] for state in api["stages"](task)]
    by_task = {task["id"]: task for task in cases["tasks"]}
    for task in by_task.values():
        assert all(state not in prior_states for state in api["stages"](task))
        reference = api["reference_submissions"](profile, task)
        assert api["check"](profile, task, reference, inputs) == ("accepted", None)
    order = by_task["held-order-07"]
    order_ref = api["reference_submissions"](profile, order)
    wrong_source = api["source"](profile, api["stages"](order)[1] | {"reverse": False})
    order_fail = api["check"](profile, order, [(wrong_source, order_ref[0][1]), order_ref[1]], inputs)
    pin = by_task["held-pin-06"]
    pin_ref = api["reference_submissions"](profile, pin)
    pin_fail = api["check"](profile, pin, [(pin_ref[0][0], "primary"), pin_ref[1]], inputs)
    assert order_fail == ("trace-mismatch", 1) and pin_fail == ("semantic-edit-scope", 1)
    return by_task, inputs, {"wrong_order_same_value": order_fail, "wrong_binding_with_pin": pin_fail}


def judged(api, profile, task, inputs, projection):
    """Reject parsing or issued stage scope failure before comparing actual graph observations."""
    if projection is None:
        return "outer-parse-refused", None
    if (projection["task"], projection["profile"]) != (task["id"], profile):
        return "issued-envelope-scope", None
    steps = [(stage["source"], stage["binding"]) for stage in projection["stages"]]
    return api["check"](profile, task, steps, inputs)


def compare(root, oracle, by_task, inputs, profile, live):
    """Dispatch the same assistant text to both client paths and retain paired verdicts."""
    parsers = runpy.run_path(str(root / OLD / "check.py"))
    prompts = json.loads((HERE / "prompts.json").read_bytes())
    with TemporaryDirectory(prefix="baml-live-parser-") as scratch_name:
        scratch = Path(scratch_name)
        shutil.copytree(root / OLD / "baml_src", scratch / "baml_src")
        subprocess.run([sys.executable, "-B", "-c", "from baml_py import invoke_runtime_cli; invoke_runtime_cli()",
                        "generate", "--from", str(scratch / "baml_src")], check=True, stdout=sys.stderr)
        sys.path.insert(0, str(scratch))
        from baml_client.sync_client import b
        from baml_py import baml_py
        from baml_py.errors import BamlValidationError

        native_sha256 = digest(Path(baml_py.__file__).read_bytes())
        generated = {path.name: digest(path.read_bytes()) for path in sorted((scratch / "baml_client").glob("*.py"))}
        rows = []
        for row in live["replies"]:
            case, attempt, reply = row["case"], row["attempt"], row["text"]
            task_name, _ = case.split("/")
            task = by_task[task_name]
            strict = parsers["strict"](reply)
            typed = parsers["typed"](b.parse, reply, BamlValidationError)
            rows.append({"case": case, "attempt": attempt, "agent": row["agent"],
                         "prompt_sha256": digest(prompts[case].encode()) if attempt == 1 else digest(row["issued_retry_text"].encode()),
                         "shared_text_sha256": digest(reply.encode()), "shared_text_bytes": len(reply.encode()),
                         "strict": strict, "generated": typed,
                         "strict_gate": judged(oracle, profile, task, inputs, strict),
                         "generated_gate": judged(oracle, profile, task, inputs, typed),
                         "paired_projections_equal": strict == typed})
    return rows, {"native_runtime_sha256": native_sha256, "generated_client_sha256": generated}


def totals(rows, cases):
    """Count first passes and stop-on-accept consumption inside the shared reply pool."""
    output = {}
    for route in ("strict", "generated"):
        decisions = Counter()
        first_pass = 0
        replies_used = bytes_used = accepted = 0
        for key in cases:
            ordered = sorted((row for row in rows if row["case"] == key), key=lambda row: row["attempt"])
            assert [row["attempt"] for row in ordered] == list(range(1, len(ordered) + 1))
            first_pass += ordered[0][route + "_gate"][0] == "accepted"
            for row in ordered:
                state = row[route + "_gate"][0]
                decisions[state] += 1
                replies_used += 1
                bytes_used += row["shared_text_bytes"]
                if state == "accepted":
                    accepted += 1
                    break
        output[route] = {"first_pass": first_pass, "accepted": accepted,
                         "stop_on_accept_replies": replies_used, "stop_on_accept_bytes": bytes_used,
                         "gate_counts_with_stop": decisions}
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    args = parser.parse_args()
    root = args.checkout.resolve()
    case_data = json.loads((HERE / "tasks.json").read_bytes())
    live = json.loads((HERE / "live-replies.json").read_bytes())
    scope = bind(root)
    api = runpy.run_path(str(root / STAGED / "run.py"))
    by_task, inputs, controls = independent_plan(root, api, case_data)
    rows, runtime = compare(root, api, by_task, inputs, case_data["profile"], live)
    cells = json.loads((HERE / "prompts.json").read_bytes())
    assert {row["case"] for row in rows} == set(cells)
    for key in cells:
        group = [row for row in rows if row["case"] == key]
        first = next(row for row in group if row["attempt"] == 1)
        required = any(first[route + "_gate"][0] != "accepted" for route in ("strict", "generated"))
        assert len(group) == (2 if required else 1)
    print(json.dumps({"baseline": BASE, "identity": scope, "runtime": runtime,
                      "versions": {name: version(name) for name in ("baml-py", "pydantic", "pydantic-core")},
                      "inputs": [list(row) for row in inputs], "negative_controls": controls, "rows": rows,
                      "live_paired_attempts": len(rows), "protocol_deviation_calls": 1,
                      "all_delivered_utf8_bytes": sum(row["shared_text_bytes"] for row in rows) +
                      len(live["protocol_deviation"]["assistant_text"].encode()),
                      "paired_first_attempts": len(cells), "stop_on_accept": totals(rows, cells)},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
