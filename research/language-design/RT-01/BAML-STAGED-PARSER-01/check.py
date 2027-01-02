"""Compare generated BAML parsing with a strict reader and independent staged oracles."""

from collections import Counter
from hashlib import file_digest, sha256
from importlib.metadata import version
from itertools import product
import json
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "9048fc90632ccc58660bcb3f3eebf4dd26ed01c6"
STAGED = "research/language-design/RT-31/STAGED-AUTHORING-CORPUS-01/"
FROZEN_PLAN_SHA256 = "67d0f79cb83e1b2e6230b29f43dd9dd2b6b3ef9f84d22d039abbcc4a040b4801"
ARCHIVED_CONTROL_TASK = {
    "skip_required_stage": "rebind-and-adjust",
    "wrong_first_stage_correct_terminal": "rebind-and-adjust",
    "malformed_surface": "rebind-and-adjust",
    "lost_exact_pin": "pin-and-change-argument",
    "lost_order_with_equal_value": "change-trace-and-fallback",
    "unchanged_values_and_trace_extra_mutation": "rebind-and-adjust",
}
STAGES = {
    "rebind-and-adjust": ((7, 1, False, "binding:provider"), (7, -1, False, "implementation:entry")),
    "pin-and-change-argument": ((-2, -1, False, "implementation:entry"), (3, -1, False, "implementation:entry")),
    "change-trace-and-fallback": ((0, 0, True, "implementation:entry"), (0, 3, True, "implementation:entry")),
}
BINDINGS = {"Primary": "primary", "Alternate": "alternate"}


def digest(data):
    """Name the bytes exercised by the experiment."""
    return sha256(data).hexdigest()


def need(ok, why):
    """Make an unsupported or changed fixture stop the replay."""
    if not ok:
        raise ValueError(why)


def exact(path):
    """Check local public sources against the preregistered revision."""
    prior = subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)
    need(prior == (ROOT / path).read_bytes(), f"changed source: {path}")
    return prior


def compact(value):
    """Give fixtures stable bytes without canonicalizing their nested source strings."""
    return json.dumps(value, separators=(",", ":"), ensure_ascii=True)


def unique(pairs):
    """Preserve evidence of conflicts rather than choosing one JSON property value."""
    value = dict(pairs)
    need(len(value) == len(pairs), "duplicate property")
    return value


def strict(text):
    """Accept only the exact structured envelope and closed nested field roster."""
    try:
        obj = json.loads(text, object_pairs_hook=unique)
    except ValueError:
        return None
    if (type(obj) is not dict or set(obj) != {"task", "profile", "stages"}
            or any(type(obj[k]) is not str for k in ("task", "profile"))
            or type(obj["stages"]) is not list):
        return None
    for stage in obj["stages"]:
        if (type(stage) is not dict or set(stage) != {"binding", "source"}
                or stage["binding"] not in BINDINGS.values() or type(stage["source"]) is not str):
            return None
    return obj


def render(task, profile, stages):
    """Create the typed route's fixed outer JSON without changing candidate source."""
    return compact({"task": task, "profile": profile,
                    "stages": [{"binding": binding, "source": source} for source, binding in stages]})


def typed(parser, reply, parse_error):
    """Use the generated client's built-in parser on already returned fixed bytes."""
    try:
        value = parser.Propose(reply)
    except parse_error:
        return None
    return {"task": value.task, "profile": value.profile,
            "stages": [{"binding": BINDINGS[step.binding.name], "source": step.source} for step in value.stages]}


def semantic(api, task, profile, obj, archived, inputs):
    """Check issued scope, published oracle expectations and stage changes independently."""
    if obj is None:
        return ["outer-parse-refused", None]
    if (obj["task"], obj["profile"]) != (task, profile):
        return ["issued-envelope-scope", None]
    if len(obj["stages"]) != 2:
        return ["missing-required-stage", None]
    initial = archived["task_results"][task]["profiles"][profile][0]
    before = api["compile_candidate"](profile, initial["source"], initial["selected_binding"])
    for i, (step, (true_value, fallback_offset, reversed_effects, slot)) in enumerate(
            zip(obj["stages"], STAGES[task], strict=True), 1):
        try:
            after = api["compile_candidate"](profile, step["source"], step["binding"])
        except (api["FrontendError"], api["PROFILE"]["RepresentationError"]):
            return ["frontend-or-admission", i]
        events = ("right", "left", "compute") if reversed_effects else ("left", "right", "compute")
        expected = [(true_value, events) if flag else (value + fallback_offset, ("fallback",))
                    for value, flag in inputs]
        actual = api["observes"](after, inputs)
        if [row[0] for row in actual] != [row[0] for row in expected]:
            return ["value-mismatch", i]
        if actual != expected:
            return ["trace-mismatch", i]
        old_values, new_values = dict(before.snapshot.selections), dict(after.snapshot.selections)
        changed = sorted(k for k in old_values.keys() | new_values.keys() if old_values.get(k) != new_values.get(k))
        if changed != [slot]:
            return ["semantic-edit-scope", i]
        before = after
    return ["accepted", None]


def corpus(archived):
    """Produce fixed canonical, semantic and ambiguous-envelope control rows."""
    rebind = "rebind-and-adjust"
    effects = "change-trace-and-fallback"
    fence = chr(96) * 3
    for profile in sorted(archived["controls"]):
        for task, study in archived["task_results"].items():
            stages = [(row["source"], row["selected_binding"]) for row in study["profiles"][profile][1:]]
            reply = render(task, profile, stages)
            yield "reference", task, profile, reply, ["accepted", None]
            yield "reordered_stage_array", task, profile, render(task, profile, stages[::-1]), ["value-mismatch", 1]
            if task == rebind:
                yield "fenced", task, profile, fence + "json\n" + reply + "\n" + fence, ["outer-parse-refused", None]
                marker = '"binding":"alternate"'
                need(reply.count(marker) == 2, "changed reference bindings")
                for label, choice in (("first_allowed", '"binding":"alternate","binding":"primary"'),
                                      ("first_forbidden", '"binding":"primary","binding":"alternate"')):
                    variant = reply.replace(marker, choice, 1)
                    yield f"duplicate_binding_{label}", task, profile, variant, ["outer-parse-refused", None]
                wrong_task = reply.replace(compact(rebind), compact(effects), 1)
                yield "neighbor_task_scope", task, profile, wrong_task, ["issued-envelope-scope", None]
            if task == effects:
                current = compact(stages[1][0])
                lost = archived["controls"][profile]["lost_order_with_equal_value"]["submitted_steps"][1][0]
                needle = '"source":' + current
                need(reply.count(needle) == 1, "changed reference body")
                duplicate = '"source":' + compact(lost) + "," + needle
                yield "duplicate_effect_body", task, profile, reply.replace(needle, duplicate), ["outer-parse-refused", None]
        for name, case in archived["controls"][profile].items():
            task = ARCHIVED_CONTROL_TASK[name]
            yield name, task, profile, render(task, profile, case["submitted_steps"]), case["decision"]


def compare(api, parser, parse_error, archived, inputs, tasks):
    """Retain both parsers' exact projections, refusals and semantic dispositions."""
    rows = []
    for label, task, profile, reply, expected in corpus(archived):
        direct = strict(reply)
        baml = typed(parser, reply, parse_error)
        direct_decision = semantic(api, task, profile, direct, archived, inputs)
        baml_decision = semantic(api, task, profile, baml, archived, inputs)
        need(direct_decision == expected, f"independent strict gate disagrees for {label}/{profile}")
        if direct is not None and direct_decision[0] != "issued-envelope-scope":
            established = api["check"](profile, next(t for t in tasks if t["id"] == task),
                                       [(step["source"], step["binding"]) for step in direct["stages"]],
                                       inputs)
            need(list(established) == direct_decision, f"independent oracle disagrees for {label}/{profile}")
        rows.append({"case": label, "issued": [task, profile], "raw_reply": reply, "strict": direct,
                     "generated": baml, "strict_gate": direct_decision, "generated_gate": baml_decision,
                     "projections_equal": direct == baml})
    need(len(rows) == 68, "preregistered row count changed")
    return rows


def main():
    """Build the normal generated client, run both parser paths and emit exact evidence."""
    raw_plan = (HERE / "preregister.json").read_bytes()
    need(digest(raw_plan) == FROZEN_PLAN_SHA256, "changed preregistration")
    archived = json.loads(exact(STAGED + "evidence.json"))
    dependencies = {path: digest(exact(path)) for path in (
        STAGED + "tasks.json", STAGED + "run.py", STAGED + "evidence.json", *archived["source_sha256"])}
    need(all(dependencies[p] == pin for p, pin in archived["source_sha256"].items()),
         "changed staged frontend dependency")
    api = runpy.run_path(str(ROOT / STAGED / "run.py"))
    tasks = json.loads((ROOT / STAGED / "tasks.json").read_bytes())
    inputs = tuple(product(tasks["integer_inputs"], (False, True)))
    need([list(row) for row in inputs] == archived["inputs"], "changed staged observation domain")
    with TemporaryDirectory(prefix="llmlang-baml-stage-client-") as directory:
        scratch = Path(directory)
        shutil.copytree(HERE / "baml_src", scratch / "baml_src")
        subprocess.run([sys.executable, "-B", "-c", "from baml_py import invoke_runtime_cli; invoke_runtime_cli()",
                        "generate", "--from", str(scratch / "baml_src")], check=True, stdout=sys.stderr)
        sys.path.insert(0, str(scratch))
        from baml_client.sync_client import b
        from baml_py import baml_py as native_runtime
        from baml_py.errors import BamlValidationError

        with open(native_runtime.__file__, "rb") as runtime_file:
            runtime_pin = file_digest(runtime_file, "sha256").hexdigest()

        rows = compare(api, b.parse, BamlValidationError, archived, inputs, tasks["tasks"])
        generated = {path.name: digest(path.read_bytes()) for path in sorted((scratch / "baml_client").glob("*.py"))}
    counts = {key: dict(Counter(row[key][0] for row in rows)) for key in ("strict_gate", "generated_gate")}
    strict_valid = [row for row in rows if row["strict"] is not None]
    receipt = {"pin": PIN, "python": platform.python_version(),
               "packages": {name: version(name) for name in ("baml-py", "pydantic", "pydantic-core")},
               "preregister_sha256": digest(raw_plan), "source_sha256": dependencies,
               "baml_src_sha256": digest((HERE / "baml_src/main.baml").read_bytes()),
               "baml_native_sha256": runtime_pin, "generated_client_sha256": generated, "checker_sha256": digest(Path(__file__).read_bytes()),
               "rows": rows, "gate_counts": counts, "strict_parses": len(strict_valid),
               "generated_parses": sum(row["generated"] is not None for row in rows),
               "strict_valid_projection_disagreements": [
                   [row["case"], row["issued"]] for row in strict_valid if not row["projections_equal"]],
               "provider_calls": 0, "live_trials": 0, "publication_calls": 0}
    print(json.dumps(receipt, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
