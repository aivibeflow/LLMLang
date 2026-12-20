"""Post hoc comparison of four archived, matched staged-edit experiments.

The unit for the exact sensitivity calculation is a task, including all
of its slots and repairs. Timing repetitions are separate observations.
"""
from base64 import b64decode
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
BASE = HERE.parent
BAML = "BAML-INHERITED-LIVE-01"
OUT = "OUTLINES-STAGED-TOKENIZER-01"
SG = "SGLANG-PINNED-INFERENCE-01"
XG = "XGRAMMAR-PINNED-INFERENCE-01"
ORACLE = runpy.run_path(str(BASE / "XGRAMMAR-STAGED-MASK-01/oracle.py"))
TASKS = ORACLE["SCOPES"]


def require(ok, message):
    if not ok:
        raise ValueError(message)


def archived(directory, name="evidence"):
    path = f"{directory}/{name}.json"
    raw = (BASE / path).read_bytes()
    pins = json.loads((HERE / "archived-inputs.json").read_bytes())
    require(sha256(raw).hexdigest() == pins["sha256"][path], f"{path}: changed historical input")
    return json.loads(raw)


def paired(values):
    """Enumerate all 3**3 ordered task resamples, preserving within-task dependencies."""
    require(set(values) == set(TASKS), "incomplete task roster")
    means = [sum(draw) / 3 for draw in product(values.values(), repeat=3)]
    return {"by_task": values, "mean": sum(values.values()) / 3,
            "draws": len(means), "min": min(means), "max": max(means)}


def judge(task, reply):
    data = archived(BAML, "tasks")
    tasks = {case["id"]: case for case in data["tasks"]}
    return ORACLE["semantic"](task, ORACLE["parse"](reply), tasks, data["integer_inputs"])


def replay_baml():
    """Pair bare and fenced prompts per task. Keep deviations outside the paired denominator."""
    capture = archived(BAML, "live-replies")
    rows = archived(BAML)["rows"]
    prompts = archived(BAML, "prompts")
    cases = {(task + "/" + form) for task in TASKS for form in ("bare", "fence")}
    require(set(prompts) == cases, "incomplete BAML prompts")
    consumed = {arm: {} for arm in ("generated", "strict")}
    replies = {}
    for raw, receipt in zip(capture["replies"], rows, strict=True):
        case, attempt, text = raw["case"], raw["attempt"], raw["text"]
        key = (case, attempt)
        require(case in cases and key not in replies and key == (receipt["case"], receipt["attempt"]),
                "wrong or duplicate BAML reply")
        prompt = prompts[case] if attempt == 1 else raw["issued_retry_text"]
        require(receipt["prompt_sha256"] == sha256(prompt.encode()).hexdigest() and
                receipt["shared_text_sha256"] == sha256(text.encode()).hexdigest(), "changed BAML pair")
        replies[key] = text
        task = case.split("/")[0]
        for arm, records in consumed.items():
            projected = receipt[arm]
            if arm == "strict":
                require(projected == ORACLE["parse"](text), "incorrect strict projection")
            accepted = projected is not None and judge(task, json.dumps(projected)) == "accepted"
            require(accepted == (receipt[arm + "_gate"][0] == "accepted"), "incorrect BAML verdict")
            records[key] = accepted
    expected = {(case, 1) for case in cases}
    require(expected <= replies.keys(), "missing first attempt")
    expected |= {(case, 2) for case in cases if not all(r[case, 1] for r in consumed.values())}
    require(set(replies) == expected, "unexpected retry roster")
    costs = {}
    for arm, outcomes in consumed.items():
        used = [k for k in expected if k[1] == 1 or not outcomes[k[0], 1]]
        total = sum(len(replies[k].encode()) for k in used)
        wins = sum(outcomes[k] for k in used)
        costs[arm] = {"first": sum(outcomes[c, 1] for c in cases), "final": wins,
                      "replies": len(used), "bytes": total, "bytes_per_accept": total / wins if wins else None}
    contrasts = {}
    for endpoint in ("first", "final"):
        def passed(arm, case):
            store = consumed[arm]
            return store[case, 1] or (endpoint == "final" and store.get((case, 2), False))
        contrasts[endpoint] = paired({
            task: sum(passed("generated", c) - passed("strict", c)
                      for c in cases if c.startswith(task + "/")) / 2 for task in TASKS})
    deviation = len(capture["protocol_deviation"]["assistant_text"].encode())
    return replies, {"generated_minus_strict": contrasts, "stop_on_accept": costs,
                     "excluded_deviation_bytes": deviation, "all_calls": len(replies) + 1,
                     "all_reply_bytes": sum(len(v.encode()) for v in replies.values()) + deviation}


def replay_outlines(replies):
    results = {}
    for row in archived(OUT)["rows"]:
        if row["family"] != "live":
            continue
        key = (row["case"], row["attempt"])
        require(key not in results and replies[key] == row["text"], "unpaired Outlines reply")
        verdict = judge(key[0].split("/")[0], row["text"])
        require(verdict == row["independent"], "wrong independent verdict")
        results[key] = {arm: (verdict == "accepted" and match["canonical"]["admitted"],
                              match["canonical"]["attempted_tokens"])
                        for arm, match in row["constraints"].items()}
    require(set(results) == set(replies), "missing Outlines reply")
    costs = {}
    for arm in ("typed", "handwritten"):
        wins = sum(row[arm][0] for row in results.values())
        examined = sum(row[arm][1] for row in results.values())
        costs[arm] = {"accepted": wins, "examined_tokens": examined,
                      "tokens_per_accept": examined / wins if wins else None}
    differences = {}
    for task in TASKS:
        rows = [row for k, row in results.items() if k[0].startswith(task + "/")]
        differences[task] = sum(row["typed"][0] - row["handwritten"][0] for row in rows) / len(rows)
    return {"costs": costs, "typed_minus_handwritten_rate": paired(differences)}


def check_control(receipt, task, index, prompt, attempt, *, sglang):
    """Bind the received prompt to the exact registered task and generation slot."""
    expected = archived(XG)["rows"][task]["prompt"]
    version = receipt.get("revision", 1)
    if version == 2:
        current = json.loads((BASE / XG / "current-inputs.json").read_bytes())
        require(receipt.get("inputs") == current, "stale input manifest")
        if sglang:
            expected = current["sglang_instruction"] + expected[expected.index("Task "):]
        controls = receipt["preflight"][task]
        require(len(controls) == (3 if sglang else 1), "incomplete control roster")
        slot = controls[index]
        ids = slot["reference_with_eos"]
        require(slot["slot"] == index and slot["prompt_ids"] == attempt["prompt_ids"]
                and slot["prompt_sha256"] == sha256(prompt.encode()).hexdigest()
                and slot["budget"] == attempt["budget"] and 1 < len(ids) <= slot["budget"]
                and ids[-1] == 2 and not set(ids[:-1]).intersection((1, 2)), "unmatched generation control")
    if sglang:
        slot_text = ("", "Object only.\n", "In order.\n")[index]
        expected = expected.removesuffix("JSON:\n") + slot_text + "JSON:\n"
    require(prompt == expected, "wrong task or prompt slot")


def check_reply(task, record, label):
    raw = b64decode(record["reply_base64"], validate=True)
    require(raw.decode(errors="replace") == record["reply"], "raw reply differs")
    require(record["budget"] == min(144, 257 - len(record["prompt_ids"])), "wrong context budget")
    verdict = judge(task, record["reply"])
    require(verdict == record[label], "wrong inference verdict")
    return verdict == "accepted"


def inference(study):
    sg = study == SG
    cases = archived(study)["cases" if sg else "rows"]
    calibration = archived(XG, "calibration")
    arms = ("independent/free", "independent/schema", "fork/free", "fork/schema") if sg else (
        "unconstrained", "xgrammar")
    contrasts = [(0, 1), (2, 3), (0, 2), (1, 3)] if sg else [(0, 1)]
    counts, short = {}, {}
    for task in TASKS:
        row = cases[task]
        reference = calibration[task]
        require(reference["independent"] == "accepted" and reference["known_good_native_path_admitted"],
                "missing archived calibration")
        counts[task] = {}
        for arm in arms:
            samples = row[arm]["attempts"] if sg else [row[arm]]
            require(len(samples) == (3 if sg else 1), "missing slot")
            wins = 0
            for index, record in enumerate(samples):
                wins += check_reply(task, record, "verdict" if sg else "independent")
                original = row[arms[0]]["attempts"][index] if sg else row[arms[0]]
                require(record["prompt_ids"] == original["prompt_ids"], "unpaired model input")
                if record["budget"] < reference["tokens_including_eos"]:
                    short[f"{task}/{arm}/{index}"] = record["budget"]
            counts[task][arm] = wins / len(samples)
    def differences(values):
        return {f"{arms[j]} minus {arms[i]}": paired({t: values[t][arms[j]] - values[t][arms[i]]
                                                     for t in TASKS}) for i, j in contrasts}
    clocks = {}
    for seed in (37, 91):
        timing = archived(study, f"timing-{seed}")
        totals = {task: dict.fromkeys(arms, 0) for task in TASKS}
        seen = set()
        for row in timing["samples"]:
            task, arm = (row["case"], row["arm"]) if sg else (row["task"], row["route"])
            key = (task, arm, row.get("replay", 0))
            require(key not in seen, "duplicate timing row")
            seen.add(key)
            totals[task][arm] += (row if sg else row["intervals"])["total_ns"]
        require(seen == set(product(TASKS, arms, range(1 if sg else 3))), "unmatched timings")
        clocks[str(seed)] = {"arm_ns": {arm: sum(v[arm] for v in totals.values()) for arm in arms},
                             "common_setup_ns": timing["setup_ns" if sg else "common_compilation_and_setup_ns"],
                             "paired_delta_ns_per_task_batch": differences(totals)}
    return {"acceptance_rate": counts, "paired_rate_difference": differences(counts),
            "shorter_than_calibrated_path": short, "timing": clocks}


def report():
    replies, baml = replay_baml()
    return {"currency_cost_per_accepted_edit": None, "unit": "task including all slots or retries",
            "method": "post hoc ordered task resampling, sensitivity only",
            "baml": baml, "outlines": replay_outlines(replies), "sglang": inference(SG), "xgrammar": inference(XG)}


if __name__ == "__main__":
    print(json.dumps(report(), indent=2, sort_keys=True))
