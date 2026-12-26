# AGENT-MARKER-PAIR-01 • prospective public release split

Study agent-workflow-pilot c2/c3, #1098 baseline
77ece82ea0c5914db87b1838e38d3eee32c27d0f. Does a field-aware
edit adapter improve first-answer acceptance over text substitution?
A tie or loss on either release defeats a consistent gain. Even two wins
cannot justify a recommendation across projects. No criterion transition.

Use only the two already public development entries projected by
[dev_projection.py](../PUBLIC-NEUTRAL-STOCK-DEV-01/dev_projection.py),
with [explicit exits](../PUBLIC-NEUTRAL-STOCK-DEV-01/exit-correction/apply_correction.py).
Success is development, funds refusal held back from generation until
development is complete. This is within-project variant transfer, no
secret cases, new families or reuse of an earlier held-out split.
Both preflight references are public. Only prompts cross into fresh
model contexts. No access to tools beyond the single submitted edit batch,
no other turns, feedback, model tuning or post-development selection.
Retest the same field-aware intervention whatever the development outcome.

```text
stock gate × 8 → audited → reference fit × 4 → dev pair → held pair
MCP read → common brief + view → CPU model → first answer on disk
  → JSON field edit OR literal sed → scope → MCP verify/commit/build
  → isolated executable judge → separate receipt audit
```

[pilot.py](pilot.py) pins exact inputs, rendering, order, parser and costs.
[participant.py](participant.py) fixes Qwen3 0.6B Q4_K_M (npm
tripilot-model-qwen 0.1.0-alpha.1, concatenated parts 1–5), llama-cpp-python
0.3.16 CPU 4 threads, no thinking prefix continuation, greedy seed 1098,
2048 context, 128 generated tokens, 90 s including load, no grammar.
The two tool descriptions and formats are the only prompt change.
A single two-operation submission, one replacement per target. Semantic
selects byte literals and stdout prefixes. Text uses GNU sed globally
on the function and each decoded stdout, no shell execution. Matching
nonempty lines include repeated outputs. Both share MCP preparation and
publication, measuring bounded adapter use, not general autonomous coding.

Before model trials require independent audit_gate acceptance of stock
baseline and coordinated changes, rejection of both partial changes per
release, plus each reference parsed, materialized, tokenized and teacher
forced within cap in a disposable process. Reference evaluation tests fit
only. Never provide a reference to a generating process. Abort on missing
preflight, infrastructure error or timeout, retain partial evidence and
report missing rows separately. Run each phase once under 1200 s.
Do not repair answers, strip outer whitespace only. Malformed or refused
answers and wrong edits fail. Only exact in-scope changes may publish.
Acceptance also requires passing preview, commit, build, 14 process cases
and 15 independent native comparisons including the additional exit.
Require independent receipt review before reporting success.

Retain first raw completion, usage, prompt, clocks and projected wire
records, excluding headers, host paths and credentials. Report first-pass
counts by split, paired semantic minus text, and full possible effect
range [-1,1] for cross-project transfer (one cluster, no estimable
between-project variance). Divide total input plus completion tokens
and end-to-end attempt time including failures by accepted edits per arm.
Undefined for zero successes. Exclude preflight, offline audit and setup
outside individual attempts. No monetization or human time estimate.
