"""Run real COPRO candidate scoring on responses captured by the isolated bridge."""

from contextlib import redirect_stdout
from importlib.metadata import version
from io import StringIO
import json

import dspy
from dspy.teleprompt import COPRO
from dspy.utils import DummyLM

from check import byte_size, read, verify_development
from oracle import grade
from prompts import BASE, FIXTURES, task_text


def main():
    raw = read("development-replies")
    independently = verify_development(raw)
    alternative = independently["arms"]["alternative"]
    signature = dspy.Signature("tasks -> edit", instructions=BASE)
    program = dspy.Predict(signature)
    prefix = signature.fields["edit"].json_schema_extra["prefix"]
    proposer = DummyLM([{"proposed_instruction": alternative, "proposed_prefix_for_output_field": prefix}])
    calls = [raw["dev"][name]["reply"] for name in ("alternative", "original")]
    replay = DummyLM([{"edit": text} for text in calls])
    tasks = FIXTURES["development"]
    public = "\n".join(map(task_text, tasks))
    train = [dspy.Example(tasks=public).with_inputs("tasks")]
    # One accepted edit outranks any possible byte difference in this fixed replay.
    unit = 1 + max(map(byte_size, calls))
    def metric(_, prediction):
        accepted = sum(status == "accepted" for status in grade(prediction.edit, tasks).values())
        return (accepted * unit + unit - byte_size(prediction.edit)) / (4 * unit)
    with dspy.context(lm=replay, adapter=dspy.ChatAdapter()), redirect_stdout(StringIO()):
        selected = COPRO(prompt_model=proposer, metric=metric, breadth=2, depth=1).compile(
            program, trainset=train, eval_kwargs={"num_threads": 1})
    scores = {row["instruction"]: row["score"] for row in selected.candidate_programs}
    assert len(proposer.history) == 1 and len(replay.history) == 2 and selected.total_calls == 2
    assert set(scores) == {BASE, alternative}
    for instruction in scores:
        record = independently["dev"]["original" if instruction == BASE else "alternative"]
        expected = 100 * (record["accepts"] * unit + unit - record["reply_bytes"]) / (4 * unit)
        assert abs(scores[instruction] - round(expected, 2)) < 1e-8
    if scores[BASE] != scores[alternative]:
        assert selected.signature.instructions == independently["instruction"]
    observed_prompts = ["\n".join(row["content"] for row in call["messages"]) for call in replay.history]
    assert all(public in prompt for prompt in observed_prompts)
    return {"dspy": version("dspy"), "offline_copro_replay_candidates": scores,
            "offline_proposer_replay_calls": len(proposer.history), "offline_development_replay_calls": len(replay.history),
            "live_policy_selection": independently["selected_arm"],
            "copro_selection": selected.signature.instructions,
            "same_selection": selected.signature.instructions == independently["instruction"]}


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))
