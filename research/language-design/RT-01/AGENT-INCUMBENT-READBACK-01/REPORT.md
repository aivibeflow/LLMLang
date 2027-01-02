# RT-01 actual source-readback placement in a bounded edit workflow

- **Study:** `agent-workflow-pilot`.
- **Status:** Stage 7 c2 and c3 remain open.
- **Experiment:** `AGENT-INCUMBENT-READBACK-01`.
- **Baseline:** exact #1098 candidate `90f937cdae2adfe0459ae59a4dedc8f428e28e8d`;
  maintained `draft` tree `42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea`.
- **Evidence:** real pinned local model output, ordinary Toolchain
  workspace edit/publication/native build, independent finite native judge and
  exact readback/attempt attribution. No participant results.

## Question and difference from r7 and r8

Should an agent client supply the exact existing function body immediately, or
let the agent decide whether to spend a turn asking for it? The reprised model
needs to revise one surcharge without changing its condition or the no-fee
path. The baseline source and upper-level request are both realistic API
inputs but the four public trial cases are purpose-built scalar workspaces.

[The r7 live T01/T02 trial](../RT-01-PINNED-TOOLCHAIN-WORKFLOW.md) generated
bounded fields on fresh packages and crossed typed/textual submission with
generic/witness repair. It observed no successful live edits. [The r8 T03/T04
trial](../RT-01-PINNED-PROVIDER-WORKFLOW.md) added a real private provider and
independent complete finite native domains; only one T03 held-out variant
succeeded, in all matched arms, with no feedback exposure in that variant.
Neither studies placement of actual source readback or leaves the function
body open for the model to write itself. This follow-up adds an operative
model decision and normal existing-binding revision rather than another
pre-enumerated edit choice or historical replay. It does not repeat either
pricing suite or replace their missing project/contract trials.

## Design and admission boundary

Both arms see the same task, can choose READ or EDIT on each of two turns,
and use the same real model, tools, syntax, and deterministic settings.
Automatic readback gets one actual maintained `resources/read` result before
the first model call. On-request readback is absent until the model chooses
READ. Both can choose READ (including redundantly) and can submit any bounded
arithmetic/conditional source admitted by the fixed local adapter. A raw
body is not rendered from predefined fields. The adapter accepts only two
action shapes and restricts source vocabulary to the small pure scalar
exercise. This excludes arbitrary commands/side effects and makes failures
attributable, but is not unconstrained agent operation.

Each condition starts with a separate in-memory initialized package, prepared
through the maintained server using ordinary authoring tools. The exact
bound implementation, revision, and new provided goal contract are used in
the edit. The model never sees charged-index tables, final contract,
counterexamples, or other arm answers. Validation/verification refusal yields
the same generic response in both arms. A READ action returns incumbent source
from the real function resource, not fixture-generated text. The Toolchain
must verify each accepted revision, publish it and build its exact
`linux-x86_64` native C shared library. A separate isolated process loads the
built artifact and checks all inputs 0 through 20 against an independent
literal charged-index table. Source-confirmed boundary witnesses are checked
again against that table. No claim is made outside that finite domain.

```mermaid
flowchart LR
  S["Prepare exact incumbent package"] --> R["Real ordinary source resource"]
  R --> A["Automatic: attach readback before turn one"]
  S --> B["On request: no initial readback"]
  B --> C{"Model chooses READ or EDIT"}
  A --> C
  C -->|READ and budget remains| R
  R --> D["Return exact readback to the requesting model"]
  D --> C
  C -->|EDIT body| V["Apply against exact revision and binding; verify"]
  V -->|refused, turn remains| C
  V -->|accepted| P["Commit/build native snapshot"]
  P --> J["Separate judge: all 21 rows"]
```

The diagram shows a maximum of two model turns, not an unbounded loop.
When a refusal or read exhausts the budget the trace remains a
nonacceptance, not a missing prediction. Only the first-prompt source block
and ensuing history can differ; the automatic condition bundles timing of
context with a possible saved turn, not an isolated model ability.

## Prospective history

1. [Protocol, case roster, tool and model budget, runners and judge](https://github.com/aivibeflow/LLMLang/tree/b142fe1f79f0aefa8453f325b0c3245cf52f3f71/research/language-design/RT-01/AGENT-INCUMBENT-READBACK-01)
   were reachable before any result. The rebuilt locked server SHA-256 is
   `54c44787f1867483036717251693a39d325849f6870aa89d5b8fac0329865d3a`;
   see [runtime pins](runtime-lock.json). Public Qwen2.5-Coder-1.5B-Instruct
   GGUF, local native llama.cpp and CPython are pinned. This is CPU inference,
   not a hosted service or participant. There are no paid calls.
2. The first actual development controls completed, then the first
   automatic resource call failed with `Invalid resource URI`, before any
   model generation. [Raw diagnostic controls](development-uri-diagnostic.jsonl)
   and [URI-only correction](uri-amendment.json) are reachable at
   `829f766be65b21951b3d6152e6c33c65e8fb4e82`. The documented maintained
   /object/functions route replaced the erroneous path. Old traces and setup
   are separate, not pooled; no measured inference cost was lost in this start.
3. Complete [development raw](development-raw.jsonl.gz) and [independent
   development gate](development-summary.json) are reachable at
   `48638ac22d1c9584fb60cc9637afe1658c2cb4cf`, before first held-out
   generation. Both development arms independently attained one accepted
   exact publication, each after READ then EDIT. The automatic arm had two
   ordinary reads including its initial attachment; on-request had one.

## Results

All three fresh held-out cases passed both directly authored controls before
each model pair: original incumbent and correct replacement each accepted and
matched 21 native outcomes, and the one-boundary mutation failed exact
verification and commit. The same holds for the one development case.
The [separate readback and witness audit](heldout-attribution.json) found
three distinct held-out counterexamples: cedar at 11 returns 11 instead of
16; larch at 9 returns 9 instead of 15; ash at 13 returns 20 instead of 13.
The development witness is 11 instead of 7 at 7. Each was repeated in two
raw proof rows; these are four distinct case-level witnesses, not eight
independent cases. The negative controls were never published or built.

Actual held-out responses:

| Held-out task | Automatic source | On request | Native forward positions, auto / request |
| --- | --- | --- | ---: |
| Cedar | READ → EDIT → accepted | READ → EDIT → accepted | 429 / 379 |
| Larch | READ → EDIT → accepted | READ → EDIT → accepted | 425 / 377 |
| Ash | READ → EDIT → accepted | READ → EDIT → accepted | 429 / 379 |

The exact emitted bodies matched between arms in each case. All six held-out
candidate publications matched every one of 21 independently computed native
outcomes (126 actual observations, not 126 independent cases). No edit
attempt was refused in the complete live pairs. The first action was
voluntary READ for every live arm, including all automatic arms that already
had the source. Therefore no first-turn edit was assessed, not a first-turn
edit that failed. Readbacks were real calls: 6 automatic vs 3 on request in
held out. Neither placement saved a model turn. The logged action spectrum
does not imply that the adapter forced READ; EDIT was always available,
control bodies fit the native budget, and both programs emitted EDIT
without a fixed answer list or output grammar.

The paired final acceptance contrast (automatic minus on-request) is
`[0, 0, 0]`. All 27 full ordered case bootstrap resamples have range
`[0, 0]`, a description of this universally accepted convenience sample,
not a confidence bound on other tasks. The control/test seed is 42 with
greedy generation and independently reset native cache; no seed replication
or larger population was measured.

| Held-out observed cost | Automatic | On request |
| --- | ---: | ---: |
| Actual model replies | 6 | 6 |
| Sampled token positions, including each stop | 68 | 68 |
| Native forward positions | 1,283 | 1,135 |
| Model wall time | 27.562 s | 26.069 s |
| Ordinary Toolchain RPC wall time | 8.874 s | 8.447 s |
| Isolated judge wall time | 0.160 s | 0.133 s |
| Sum of these components per independently accepted edit | 12.199 s | 11.550 s |

Forward, not sampled, positions counted the extra supplied context: automatic
spent 148 additional held-out positions and made three extra actual reads,
without changing the final outcomes in the measured scope. Wall time
conditions were not isolated and the direction differed for ash. Do not
rank runtime latency from these numbers. The clocks sum measured model
stages, all exact ordinary captured RPC calls for the live arm (including
workspace preparation and reads), and the isolated native check. The limits
exclude setup, logging gaps, and preflight from the per-edit denominator.
Model setup was measured separately (development 1.992 s, held-out 2.638 s).
The initial URI-refusal diagnostic lacks the exact failed request frame/cost
because the original runner unwound before journaling it. The three fully
archived ordinary diagnostic controls do not imply zero cost for the
unarchived call. No cloud API price or hypothetical savings was estimated.

## Evidence, independent checks, and reproduction

Exact [held-out raw capture](heldout-raw.jsonl.gz) includes actual prompt
UTF-8, native token IDs/EOS and real reply bytes, Toolchain request/response
bodies, function body, exact prepared revision/snapshot, native artifact
digest, boundary witnesses, and isolated test outcomes and clocks. Heads
carry no authentication/session headers. The only published response
projection replaces the disposable state-directory prefix in commit/build
path values and records original and published digests. The separately
implemented [receipt evaluator](audit.py) reconstructs the real rebind
request and matching model body, exact expected WorkspaceRevision and
incumbent implementation, matching verification/publication, native build
request and independent result. It rejects removed build evidence and
changed results with unchanged inputs. The [attribution evaluator](audit_attribution.py)
also checks initial matched prompt equality apart from the actual source
readback, joins the exact ordinary source reads and subsequent model prompt
history, independently checks negative witnesses from the literal
charged-index table, and rejects an added foreign prompt suffix and missing
read evidence. Neither evaluator identifies successes from an unverified
producer score.

To rebuild, use the baseline Toolchain tree, locked Rust 1.85.1 with
`CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked` in `draft/build/server`.
Use the pinned Boogie 3.5.5.0 and Z3 4.13.3 environment via `BOOGIE`,
`Z3` and `DOTNET_ROOT`; put the independently locked compiler and runtime
on the path. Use the prescribed CPython and llama-cpp-python versions and
model in [runtime-lock.json](runtime-lock.json) and [protocol.json](protocol.json).
Point `MODEL` to the local public file, `SERVER` to the stock executable,
and create a new scratch output directory that the daemon can use.

```sh
p=research/language-design/RT-01/AGENT-INCUMBENT-READBACK-01
export PYTHONHASHSEED=42
# First reproduce and independently gate development, then run held.
timeout 1200s taskset -c 4-7 python3 -B "$p/run.py" dev --server "$SERVER" --model "$MODEL" --output "$OUT/dev.jsonl"
python3 -B "$p/audit.py" "$OUT/dev.jsonl" dev
timeout 1200s taskset -c 4-7 python3 -B "$p/run.py" held --server "$SERVER" --model "$MODEL" --output "$OUT/held.jsonl"
python3 -B "$p/audit.py" "$OUT/held.jsonl" held

gzip -cd "$p/development-raw.jsonl.gz" > "$OUT/archived-dev.jsonl"
gzip -cd "$p/heldout-raw.jsonl.gz" > "$OUT/archived-held.jsonl"
python3 -B "$p/audit.py" "$OUT/archived-dev.jsonl" dev | cmp - "$p/development-summary.json"
python3 -B "$p/audit.py" "$OUT/archived-held.jsonl" held | cmp - "$p/heldout-summary.json"
python3 -B "$p/audit_attribution.py" "$p/development-raw.jsonl.gz" | cmp - "$p/development-attribution.json"
python3 -B "$p/audit_attribution.py" "$p/heldout-raw.jsonl.gz" | cmp - "$p/heldout-attribution.json"
```

Fresh clocks, session identifiers and rebuilt binary digests are not
expected to reproduce literally. Compare the categorical outcomes and raw
native token decisions separately. Both the preregistered exact verifier and
independently evaluated native result are required for an accepted edit.
The native binaries are not redistributed in this report.

## Conclusion and remaining work

Automatic incumbent attachment did not save a model turn in any of the
four cases: the model fetched the source again, then produced a correct
scoped body. That is useful workflow evidence from live, independently
chosen operations with real effects, but **not** a recommendation to adopt
on-demand reading generally. The adapter fixed action types and contract
authoring, used one small model and an already seeded scalar package rather
than the complete preflighted repository tasks, and included no independent
participants. Broader c2/c3 remain open: the next discriminator should admit
several coordinated source and contract changes in real starter projects,
pre-fix an independently administered comparison, and leave enough fresh
matched families and examples for cases where an automatic context cue
actually changes whether the agent reads. No registry status, rule or
production source changed.
