# RT-01 — DSPy instruction selection and held-out edit verification

[PLAN §4.1](../../../PLAN.md#41-model-assisted-authoring) separates development-time instruction selection from held-out edit evaluation. A gain in parsable proposals or first-pass publication can miss failures introduced elsewhere. This study uses actual DSPy COPRO instruction selection and the Toolchain publication gate to test whether the harness records both effects. The proposal model and task model are DSPy's released `DummyLM` with fixed scripted outputs. This is a test of the optimizer's wiring, held-out separation and outcome accounting, with no live-model performance estimate.

The unchanged program asks for one body edit. One scripted proposal adds instruction to use the current revision and preserve the existing contract. COPRO evaluates both prompts over four development cases. The runner checks the exact roster seen by each prompt, freezes the selected predictor and only then scores eight different held-out cases. Those cases vary the scripted stale, wrong-body and malformed faults around a common required result. A fresh model object supplies each evaluation arm's fixed responses. The independent gate strictly parses JSON, applies the edit to a newly created real Toolchain package revision, and attempts verified publication. Each refused case receives one diagnostic and up to one new submission. Final correctness requires publication of the fixed result 42.

```mermaid
flowchart LR
    D["Four development cases"] --> C["COPRO scores two prompt candidates"]
    S["One scripted prompt proposal"] --> C
    C --> F["Freeze the selected prompt"]
    H["Eight distinct held-out cases"] --> B["Baseline and frozen prompt"]
    F --> B
    B --> P["Strict decoding and exact revision"]
    P --> V["Verify the fixed public contract"]
    V --> O["Record first pass and one diagnostic-driven retry"]
```

One prompt-proposal call plus eight development task calls yielded scores of 4/4 for the proposed instruction and 2/4 for the original. The first-pass and repaired outcomes below come from the real Toolchain and strict host parser. The scripts deliberately induce the mix of successes and failures. The predictor makes no independent attempt to infer the edit.

| Held-out arm | First-pass publications | Publications after at most one retry | Task calls |
| --- | ---: | ---: | ---: |
| Original | 4/8 | 7/8 | 12 |
| Frozen COPRO selection | 6/8 | 7/8 | 10 |

The original arm fails after a malformed reply followed by a wrong-body repair. The optimized arm repairs that case, but another case regresses from immediate publication to stale submission and then wrong-body repair. The verifier refuses wrong bodies as `VerificationFailed`, the workspace rejects stale proposals as `StaleRevision`, and the strict parser refuses truncated JSON before a tool call. The developer must inspect per-case regressions as well as averages. Here the improvement in first-pass count coexists with an unchanged repaired count and a different failed case.

The comparison supports using separate development, first-pass, repaired and regression ledgers. It measures call counts for a scripted case family. A live comparison still needs available pinned inference, held-out task families at distinct project revisions, and token/cost and latency measurement. Proposals and responses are intentionally authored. Neither the observed improvement nor the zero provider charge measures the quality or cost of live optimization. The categorical ledger and table communicate the result without a timing chart.

## Reproduce

Use CPython 3.12.14, [DSPy 3.5.1](https://pypi.org/project/dspy/3.5.1/), and the locked Toolchain test binary at repository revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, with Rust 1.85.1, Boogie 3.5.5, .NET 8.0.419 and Z3 4.13.3-1. The [runner](DSPY-INSTRUCTION-REPLAY-01/run.py) records the exact server and shared scalar gate digests. The [ledger](DSPY-INSTRUCTION-REPLAY-01/evidence.json) retains all replies, final outcomes and call counts. Both hash-seed replays produced identical bytes. The Mermaid diagram was checked against the request paths. Hosted rendering remains unverified.

```sh
python3 -m pip install --target /tmp/llmlang-dspy-deps dspy==3.5.1
fixture=research/language-design/RT-01/DSPY-INSTRUCTION-REPLAY-01
PYTHONPATH=/tmp/llmlang-dspy-deps DSPY_CACHEDIR=/tmp/llmlang-dspy-cache \
  PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > dspy-replay.json
cmp "$fixture/evidence.json" dspy-replay.json
```
