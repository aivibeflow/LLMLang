"""Check each native continuation path before running the paired arms."""

import ast
from hashlib import sha256
import json


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def reference(task, oracle):
    """Build a short correct packet privately. No candidate text enters the prompt."""
    state = task["initial"]
    stages = []
    for step in task["steps"]:
        state = state | step["changes"]
        source = oracle["required_source"](state)
        stages.append({"binding": state["binding"], "source": ast.unparse(ast.parse(source, mode="eval"))})
    return json.dumps({"task": task["id"], "profile": "infix/1", "stages": stages}, separators=(",", ":"))


def certify(task, prompts, model, matcher_factory, oracle, inputs):
    """Require all prompt slots to admit a semantic positive with the actual matcher and EOS."""
    name = task["id"]
    require(prompts and len(set(prompts)) == len(prompts), f"{name}: empty or duplicate prompt")
    body = reference(task, oracle)
    require(oracle["semantic"](name, oracle["parse"](body), {name: task}, inputs) == "accepted",
            f"{name}: reference fails independent check")
    bos, *ids = model.encode(body)
    require(bos == 1 and ids, f"{name}: expected BOS")
    # Standalone SentencePiece encoding adds a leading dummy space. A continuation
    # has a real previous token, so remove only that space via byte tokens.
    first = model.piece(-1, ids[0])
    if first.startswith(b" "):
        byte_ids = {}
        for token in range(model.size):
            if token not in (1, 2):
                byte_ids.setdefault(model.piece(-1, token), token)
        ids = [byte_ids[bytes([byte])] for byte in first[1:]] + ids[1:]
    require(not set(ids).intersection((1, 2)), f"{name}: internal stop token")
    controls = []
    for slot, prompt in enumerate(prompts):
        prompt_ids = model.encode(prompt)
        where = f"{name} slot {slot}"
        require(prompt_ids and prompt_ids[-1] not in (1, 2), f"{where}: invalid prefix")
        budget = min(144, model.context - len(prompt_ids) + 1)
        require(budget >= 100 and len(ids) + 1 <= budget, f"{where}: reference exceeds budget")
        raw = b"".join(model.piece(prev, tok) for prev, tok in zip([prompt_ids[-1], *ids[:-1]], ids, strict=True))
        require(raw == body.encode(), f"{where}: continuation decode changed")
        matcher = matcher_factory()
        for token in [*ids, 2]:
            require(matcher.accept_token(token), f"{where}: matcher refused positive")
        require(matcher.is_terminated(), f"{where}: missing grammar completion")
        controls.append({"slot": slot, "prompt_sha256": sha256(prompt.encode()).hexdigest(),
                         "prompt_ids": prompt_ids, "budget": budget, "reference_with_eos": [*ids, 2]})
    return controls


def check_attempt(control, attempt):
    """Make sure the attempted generation used the certified prefix and budget."""
    require(attempt["prompt_ids"] == control["prompt_ids"] and attempt["budget"] == control["budget"],
            "generation differs from the preflight slot")
