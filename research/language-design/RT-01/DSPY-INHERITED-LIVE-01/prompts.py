"""Create exact public prompt packets with closed visibility."""
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
FIXTURES = json.loads((HERE / "fixtures.json").read_bytes())
BASE = json.loads((HERE / "protocol.json").read_bytes())["original"]
PROPOSER = ("Public instruction-writing task. The original instruction is: Propose the requested edit for each case. "
            "Suggest one general replacement instruction to help a separate model preserve current revision and scoped arithmetic edits. "
            "Return one plain sentence or two, at most 300 UTF-8 bytes, no Markdown, no tools, no attempt to solve the examples. "
            "Do not include any task-specific ID, revision string, arithmetic constant or solution. "
            "Here are all development examples: Current r8, previous r7, source x + 2, requested offset 4. "
            "Current r6, previous r9, source 3 * x, requested multiplier -2. Current r4, previous r3, "
            "source (x - 1) if x < 0 else (x + 1), requested only nonnegative branch offset 3.")
PREAMBLE = ("Synthetic code editing. Use no tools. Return bare JSON only, an object keyed by case ID with exactly "
            "revision and body (strings) inside each case. Body is the complete Python-style arithmetic expression in x. "
            "The current revision applies; previous revision is background only. Do not provide code fences or prose.")
REPAIR = ("Revise only the indicated cases from your previous response. Return the same bare JSON schema, "
          "with exactly the indicated IDs. Preserve each current revision and requested edit. No tools or commentary.")
FEEDBACK = {
    "outer-shape-refused": "The outer reply failed the exact JSON and case roster check.",
    "edit-shape-refused": "The proposal lacks the exact revision/body fields.",
    "stale-revision": "The revision does not match the current revision.",
    "unsupported-source": "The body is outside the supported arithmetic grammar.",
    "value-refused": "The body has a wrong value on the task oracle.",
    "outside-edit-scope": "The body changed source outside the requested edit.",
}


def task_text(task):
    return (f"{task['id']}: current {task['revision']}, previous {task['previous']}; "
            f"body {task['source']}. {task['instruction']}")


def packet(instruction, tasks):
    return "\n".join([PREAMBLE, "Instruction: " + instruction, *map(task_text, tasks)])


def repair_text(status):
    return "\n".join([REPAIR, *(f"{ident}: {FEEDBACK[reason]}" for ident, reason in status.items()
                               if reason != "accepted")])
