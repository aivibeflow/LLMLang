"""Select instructions on development calls, then test a frozen pair."""
from argparse import ArgumentParser
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy
import subprocess
from tempfile import TemporaryDirectory
import time

HERE = Path(__file__).resolve().parent
PRIOR = Path("research/language-design/RT-01/DSPY-INHERITED-LIVE-01")
BRIDGE = Path("research/language-design/RT-02/PINNED-SOURCE-BLIND-01/check.py")
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
LIMIT = 64
DIAGNOSTICS = {
    "outer-shape-refused": "The reply was not the requested exact JSON object.",
    "edit-shape-refused": "The reply did not have the exact revision and body strings.",
    "stale-revision": "The proposed revision was not current.",
    "unsupported-source": "The proposed expression is outside the arithmetic grammar.",
    "value-refused": "The proposed expression fails the independent value check.",
    "outside-edit-scope": "The proposed expression changed an unrelated part of the source.",
}


def read(path):
    return json.loads(path.read_bytes())


def fingerprint(obj):
    return sha256(json.dumps(obj, ensure_ascii=True, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def pinned(repo, path):
    raw = (repo / path).read_bytes()
    assert raw == subprocess.check_output(["git", "-C", repo, "show", f"{PROTOCOL['baseline']}:{path}"])
    return raw


def prompt(task, instruction, diagnostic=None):
    parts = [
        f"Return JSON keyed {task['id']} with string fields revision and body. Body is an expression in x.",
        instruction,
        f"Current {task['revision']}; previous {task['previous']}; source {task['source']}.",
        task["instruction"],
    ]
    if diagnostic:
        parts.append(DIAGNOSTICS[diagnostic])
    request = "\n".join(parts)
    assert task["expected"] not in request
    return request


def sampled(call):
    return len(call["generated"]) + int(call["stop_token"] is not None)


def invoke(args, tools, engine, oracle, task, instruction, diagnostic=None):
    sent = prompt(task, instruction, diagnostic)
    measured, elapsed = tools["see_model"](args, engine, sent, LIMIT)
    decision = oracle["grade"](measured["visible_text"], [task])[task["id"]]
    assert sent == measured["prompt"] and measured["completion_limit"] == LIMIT
    return measured | {"decision": decision, "diagnostic": diagnostic}, elapsed


def develop(args, tools, engine, oracle):
    dev = read(HERE / "development.json")
    arms = read(HERE / "arms.json")
    timing = {}
    assert set(arms) == {"original", "alternative"}
    captures = {}
    for name, instruction in arms.items():
        captures[name] = {}
        for task in dev:
            case = task["id"]
            receipt, elapsed = invoke(args, tools, engine, oracle, task, instruction)
            captures[name][case] = receipt
            timing[f"{name}/{case}"] = elapsed
    scores = {name: {
        "accepted": sum(row["decision"] == "accepted" for row in captures[name].values()),
        "sampled_tokens": sum(sampled(row) for row in captures[name].values()),
    } for name in arms}
    best = max(arms, key=lambda x: (scores[x]["accepted"], -scores[x]["sampled_tokens"], x == "original"))
    freeze = {"scope_sha256": fingerprint(dev), "scores": scores, "selected": best,
              "arms": arms, "development": captures}
    return freeze, timing


def evaluate(args, tools, engine, oracle):
    frozen = read(args.freeze)
    dev = read(HERE / "development.json")
    assert fingerprint(dev) == frozen["scope_sha256"]
    assert frozen["arms"] == read(HERE / "arms.json") and len(frozen["development"]) == 2
    ranked = max(frozen["scores"], key=lambda x: (frozen["scores"][x]["accepted"],
                  -frozen["scores"][x]["sampled_tokens"], x == "original"))
    assert ranked == frozen["selected"]
    heldout = read(HERE / "heldout.json")
    assert {x["id"] for x in dev}.isdisjoint(x["id"] for block in heldout.values() for x in block)
    fixed = {"baseline": frozen["arms"]["original"], "selected": frozen["arms"][ranked]}
    records, timing = {}, {}
    candidates = tuple(fixed)
    for block, tasks in heldout.items():
        records[block] = {}
        for ordinal, task in enumerate(tasks):
            case = task["id"]
            records[block][case] = {}
            for arm in candidates[::1 if ordinal % 2 == 0 else -1]:
                first, elapsed = invoke(args, tools, engine, oracle, task, fixed[arm])
                lane = f"{block}/{case}/{arm}"
                timing[f"{lane}/initial"] = elapsed
                records[block][case][arm] = [first]
                if first["decision"] != "accepted":
                    repaired, elapsed = invoke(args, tools, engine, oracle, task, fixed[arm], first["decision"])
                    records[block][case][arm].append(repaired)
                    timing[f"{lane}/repair"] = elapsed
    return {"freeze_sha256": fingerprint(frozen), "arms": fixed, "cases": records}, timing


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("development", "heldout"))
    for name in ("repo", "tools", "cc", "freeze", "timing"):
        parser.add_argument(name, type=lambda x: Path(x).resolve())
    args = parser.parse_args()
    pinned(args.repo, BRIDGE)
    pinned(args.repo, PRIOR / "oracle.py")
    pinned(args.repo, BRIDGE.parent / "protocol.json")
    pinned(args.repo, BRIDGE.parent / "token_receipt.c")
    tools = runpy.run_path(str(args.repo / BRIDGE))
    oracle = runpy.run_path(str(args.repo / PRIOR / "oracle.py"))
    with TemporaryDirectory(prefix="llmlang-dspy-local-") as scratch:
        start = time.perf_counter_ns()
        engine, _, version = tools["prepared"](args, Path(scratch))
        setup = time.perf_counter_ns() - start
        if args.phase == "development":
            result, times = develop(args, tools, engine, oracle)
            args.freeze.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
        else:
            result, times = evaluate(args, tools, engine, oracle)
        args.timing.write_text(json.dumps({"setup_wall_ns": setup, "calls": times}, indent=2, sort_keys=True) + "\n")
        print(json.dumps(result | {
            "native_runner_sha256": sha256(engine.read_bytes()).hexdigest(), "compiler": version,
        }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
