"""Reproduce the frozen development ranking using the released COPRO."""
from argparse import ArgumentParser
from contextlib import redirect_stdout
from importlib.metadata import version
from io import StringIO
import json
from pathlib import Path
import runpy

import dspy
from dspy.teleprompt import COPRO
from dspy.utils import DummyLM

HERE = Path(__file__).resolve().parent


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("repo", type=Path)
    parser.add_argument("freeze", type=Path)
    args = parser.parse_args()
    prior = args.repo / "research/language-design/RT-01/DSPY-INHERITED-LIVE-01/oracle.py"
    grader = runpy.run_path(str(prior))["grade"]
    dev = json.loads((HERE / "development.json").read_bytes())
    frozen = json.loads(args.freeze.read_bytes())
    arms = json.loads((HERE / "arms.json").read_bytes())
    assert arms == frozen["arms"]
    signature = dspy.Signature("task -> edit, sampled_positions", instructions=arms["original"])
    program = dspy.Predict(signature)
    prefix = signature.fields["edit"].json_schema_extra["prefix"]
    proposer = DummyLM([{"proposed_instruction": arms["alternative"], "proposed_prefix_for_output_field": prefix}])
    raw = frozen["development"]
    responses = []
    for arm in ("alternative", "original"):
        for task in dev:
            row = raw[arm][task["id"]]
            responses.append({"edit": row["visible_text"],
                              "sampled_positions": str(len(row["generated"]) + (row["stop_token"] is not None))})
    replay = DummyLM(responses)
    train = [dspy.Example(task=f'{item["id"]}: {item["source"]}. {item["instruction"]}',
                          case=item["id"]).with_inputs("task") for item in dev]
    by_id = {task["id"]: task for task in dev}
    unit = 1 + len(dev) * 64

    def metric(example, prediction):
        task = by_id[example.case]
        got = grader(prediction.edit, [task])[task["id"]] == "accepted"
        count = int(prediction.sampled_positions)
        assert 0 <= count <= 64
        return (got * unit + 64 - count) / (unit + 64)

    with dspy.context(lm=replay, adapter=dspy.ChatAdapter()), redirect_stdout(StringIO()):
        selected = COPRO(prompt_model=proposer, metric=metric, breadth=2, depth=1).compile(
            program, trainset=train, eval_kwargs={"num_threads": 1})
    assert len(proposer.history) == 1 and len(replay.history) == 2 * len(dev)
    scores = {row["instruction"]: row["score"] for row in selected.candidate_programs}
    assert set(scores) == set(arms.values())
    for arm, expected in frozen["scores"].items():
        value = 100 * (expected["accepted"] * unit + 64 * len(dev) - expected["sampled_tokens"]) / (
            (unit + 64) * len(dev)
        )
        assert abs(scores[arms[arm]] - value) < 0.011
    equal = scores[arms["alternative"]] == scores[arms["original"]]
    assert equal or selected.signature.instructions == arms[frozen["selected"]]
    print(json.dumps({"dspy": version("dspy"), "scores": scores, "proposer_replay_calls": len(proposer.history),
                      "development_replay_calls": len(replay.history),
                      "copro_winner": selected.signature.instructions, "scores_tied": equal,
                      "predeclared_winner": frozen["selected"]}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
