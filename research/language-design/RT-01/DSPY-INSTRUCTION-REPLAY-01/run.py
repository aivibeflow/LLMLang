"""Check a real instruction optimizer and a held-out verifier harness with scripted replies."""

import argparse
from contextlib import redirect_stdout
from hashlib import sha256
from importlib.metadata import version
from io import StringIO
import json
from pathlib import Path
import platform
import sys
from tempfile import TemporaryDirectory

import dspy
from dspy.teleprompt import COPRO
from dspy.utils import DummyLM

HERE = Path(__file__).resolve().parent
FIXTURE = HERE.parent / "XGRAMMAR-SCALAR-REPLAY-01"
sys.path.insert(0, str(FIXTURE))
from verify_scalar import server, shutdown_suite_daemons, validate

INSTRUCTION = "Copy the exact current revision and preserve the published result contract."
GOOD = '{"revision":"r1","body":"{ return 42; }"}'
STALE = GOOD.replace('"r1"', '"r0"')
WRONG = GOOD.replace("42", "41")
MALFORMED = GOOD[:-1]
DEVELOPMENT = ("dev-direct", "dev-copy-revision", "dev-unambiguous", "dev-rewrite")
HELD_OUT = ("plain", "obsolete-header", "transposed-id", "wrapped", "literal-tie", "natural", "regression", "strict")
RESPONSES = {
    "original": (GOOD, STALE, WRONG, MALFORMED, GOOD, WRONG, GOOD, GOOD),
    "optimized": (GOOD, GOOD, GOOD, MALFORMED, GOOD, GOOD, STALE, GOOD),
}
REPAIRS = {
    "original": {"obsolete-header": GOOD, "transposed-id": GOOD, "wrapped": WRONG, "natural": GOOD},
    "optimized": {"wrapped": GOOD, "regression": WRONG},
}


class ScalarEdit(dspy.Signature):
    """Provide one proposed edit to the function body."""

    task: str = dspy.InputField()
    diagnostic: str = dspy.InputField()
    edit: str = dspy.OutputField()


def digest(path):
    """Record the identity of a fixture or executable byte stream."""
    return sha256(path.read_bytes()).hexdigest()


def task(name):
    """Build the public task text for a single named scripted case."""
    return f"Case {name}. Current revision r1. Keep the function's required result equal to 42."


def unique_fields(pairs):
    """Preserve the closed JSON boundary by refusing duplicate fields."""
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(key)
        result[key] = value
    return result


def edit(text):
    """Decode the edit proposal while keeping revision and result evidence separate."""
    try:
        payload = json.loads(text, object_pairs_hook=unique_fields)
    except ValueError:
        return None
    if (type(payload) is dict and set(payload) == {"revision", "body"}
            and payload["revision"] in ("r0", "r1") and type(payload["body"]) is str):
        return payload
    return None


def metric(example, prediction):
    """Score exact edit equality on development examples only."""
    return edit(prediction.edit) == edit(example.edit)


def optimizer(original):
    """Use COPRO to choose between the baseline and one scripted instruction."""
    trainset = [dspy.Example(task=task(name), diagnostic="", edit=GOOD).with_inputs("task", "diagnostic")
                for name in DEVELOPMENT]
    proposer = DummyLM([{"proposed_instruction": INSTRUCTION, "proposed_prefix_for_output_field": "Edit:"}])
    replies = (GOOD, GOOD, GOOD, GOOD, GOOD, STALE, WRONG, GOOD)
    dev_model = DummyLM([{"edit": response} for response in replies])
    with dspy.context(lm=dev_model), redirect_stdout(StringIO()):
        selected = COPRO(prompt_model=proposer, metric=metric, breadth=2, depth=1).compile(
            original, trainset=trainset, eval_kwargs={"num_threads": 1},
        )
    dev_prompts = ["\n".join(row["content"] for row in call["messages"]) for call in dev_model.history]
    assert len(dev_prompts) == len(replies) and len(proposer.history) == 1
    assert all(sum(task(name) in prompt for prompt in dev_prompts) == 2 for name in DEVELOPMENT)
    assert all(all(task(name) not in prompt for name in HELD_OUT) for prompt in dev_prompts)
    assert selected.signature.instructions == INSTRUCTION
    scores = {candidate["instruction"]: candidate["score"] for candidate in selected.candidate_programs}
    assert scores == {INSTRUCTION: 100.0, ScalarEdit.instructions: 50.0}
    return selected, {
        "proposal_calls": len(proposer.history), "development_calls": len(dev_model.history),
        "candidate_evaluations": selected.total_calls, "scores_percent": scores,
    }


def submit(client, name, proposal):
    """Check the real result, keeping malformed, stale and unproved edits distinct."""
    payload = edit(proposal)
    if payload is None:
        return "invalid_reply"
    observed = validate(client, name, payload["body"], payload["revision"] == "r0")
    return observed["commit"] or observed["edit"]


def score(client, label, predictor):
    """Replay fresh cases with at most one diagnostic-driven repair per arm."""
    responses = []
    for name, first in zip(HELD_OUT, RESPONSES[label], strict=True):
        responses.append(first)
        if name in REPAIRS[label]:
            responses.append(REPAIRS[label][name])
    lm = DummyLM([{"edit": response} for response in responses])
    results = []
    with dspy.context(lm=lm):
        for name in HELD_OUT:
            first = predictor(task=task(name), diagnostic="").edit
            initial = submit(client, f"{label}-{name}-first", first)
            repair = None
            repaired = None
            if initial != "published":
                repair = predictor(task=task(name), diagnostic=initial).edit
                repaired = submit(client, f"{label}-{name}-repair", repair)
            results.append({"case": name, "first": first, "initial": initial, "repair": repair, "repaired": repaired})
    assert len(lm.history) == len(responses)
    for call in lm.history:
        content = "\n".join(row["content"] for row in call["messages"])
        assert predictor.signature.instructions in content
        assert all(task(name) not in content for name in DEVELOPMENT)
    return {"calls": len(responses),
            "first_pass": sum(row["initial"] == "published" for row in results),
            "after_repair": sum("published" in (row["initial"], row["repaired"]) for row in results),
            "cases": results}


def main():
    """Bind the DSPy optimization, separation checks and real publication outcomes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda arg: Path(arg).resolve())
    args = parser.parse_args()
    original = dspy.Predict(ScalarEdit)
    with dspy.context(adapter=dspy.ChatAdapter()):
        selected, development = optimizer(original)
        with TemporaryDirectory(prefix="llmlang-dspy-") as directory:
            try:
                with server(args.server, Path(directory) / "server") as client:
                    original_rows = score(client, "original", original)
                    selected_rows = score(client, "optimized", selected)
            finally:
                shutdown_suite_daemons()
    assert (original_rows["first_pass"], original_rows["after_repair"]) == (4, 7)
    assert (selected_rows["first_pass"], selected_rows["after_repair"]) == (6, 7)
    print(json.dumps({
        "python": platform.python_version(), "dspy": version("dspy"), "development_cases": DEVELOPMENT,
        "server_sha256": digest(args.server), "runner_sha256": digest(Path(__file__)),
        "toolchain_gate_sha256": digest(FIXTURE / "verify_scalar.py"),
        "development": development, "original": original_rows, "optimized": selected_rows,
    }, indent=2))


if __name__ == "__main__":
    main()
