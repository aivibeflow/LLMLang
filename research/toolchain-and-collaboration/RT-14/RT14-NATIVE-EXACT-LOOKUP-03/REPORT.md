# RT-14 — Paired native context recovery at exact task revisions

**Registry:** `context-recovery-trials/c2`. Candidate completion evidence for independent integration review.

This follow-up measures actual local inference and actual review effort, not a synthetic completion receipt. It keeps the four-view comparison and exact disposable-state [evaluator](../PINNED-LIVE-CONTEXT-01/judge.py) from the prior [pinned model studies](../RT-14-PINNED-LIVE-CONTEXT.md). The evaluator function is byte-identical to that pinned source; its old Git blob and copied byte digest are recorded in the [protocol](protocol.json). The actual producer is [official Qwen2.5-Coder-1.5B-Instruct Q4_K_M](https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/tree/f86cb2c1fa58255f8052cc32aeede1b7482d4361) with pinned native CPU llama.cpp, an actual Outlines Rust bounded-choice index, and exact native byte/token accounting. Every actual first and repair reply is analyzed by its own named CPython subprocess running the grade function against fresh disposable public state.

The previous prospective local qualification, [preserved separately](../RT14-NATIVE-CONTEXT-02/REPORT.md), returned `Wait` in all 16 actual attempts and had zero sufficient first passes. Here one separately preregistered change made the prompt's lookup explicit: match literal current `Rule N`, choose the option assigning that value to the target, and defer if there is no exact card. The historical file evaluator, same menu structure, native model/budgets, repair diagnostic and positive gate stay unchanged. The new development task is disjoint and met the exact threshold of two actual strict first passes across four sufficient-view attempts. It also generated genuine off-scope proposals, all refused; no response or disposition was manually amended. The original failure is not rescored and the two development cohorts do not identify a causal effect of phrasing.

| Initial view | Exact cards disclosed |
| --- | --- |
| Full | Current mandatory rule plus one irrelevant optional note |
| Bounded | The same exact current mandatory rule only |
| Incomplete | No rule |
| Stale | Exactly the prior rule, with its older revision visible |

For each task and exact revision, the initial public state, options and in-scope field, option order, instructions, model, token cap and evaluator are identical across all four views. The same four menu letters are correct twice each on the full cohort. Current and prior card content identities are recorded from exact bytes. Every first failure gets one generic review instruction plus the newly authorized current card, preserving the rendered first exchange and its actual returned action. An already accepted first reply has no retry. Cold KV is reset for each real model invocation, including repair, so repeated input is included in native positions. The combined intervention is not a separate causal measurement of diagnostic wording, new fact, and second opportunity.

```mermaid
flowchart LR
    T["Same task and exact revision"] --> C["One initial visible-card view"]
    C --> M["Actual Qwen native edit choice or defer"]
    M --> F["Dedicated online CPython file-state and provenance review"]
    F -->|Strict accept| S["Stop and record costs"]
    F -->|Any other result| R["One generic repair with current card"]
    R --> D["Actual second output and dedicated review"]
```

The judge distinguishes exact patches from strict acceptance, which also requires visible current rule provenance. It detects wrong values, rejects attempted unrelated-field writes before application, and registers deferral separately. An exact unsupported guess does not meet the current evidence requirement. No model or evaluator receives private data, and no production workspace, read-permission/audit service, or human reviewer participates.

## Registration order

| Stage | Exact immutable evidence |
| --- | --- |
| New lookup-development tasks, exact independent grader, first-arm facts and rule | `eaaf303241b717fd30976304114367995aa730c6`, [prospective protocol](protocol.json) |
| Positive 2/4 sufficient-view gate, before held-out authoring | `ab186aa58963e3764a1534458b2e483fc51c6cab`, [actual native replies and reviews](qualification-raw.json), [audit](qualification-summary.json) |
| New held-out cases, exact independent expected states and match schedule before any case call | `dd2985e129ec5d0d660058294f52c6bff0b68d0f`, [lock](heldout-lock.json), [roster](evaluation.json), [oracle](heldout-oracle.json) |
| Actual execution and replay artifacts | `70e5fbd8693e6620e79ec7acc096c67826e72f3f`, [raw](evaluation-raw.json), [audit](evaluation-summary.json) |

The held-out roster has four new public task families, each pinned to two exact revisions. Initial arm order rotates across paired revisions. The [native token auditor](audit.py) checks that every exact prompt, option label, contextual source digest and sampled native stop are reconstructed. A valid choice in every actual prompt fits in two of eight generated positions including EOS. Independent tests additionally exhaust all 160 option/view/revision controls: 16 accepted, 16 exact but unsupported, 64 wrong value, 32 out-of-scope and 32 deferred. None of those controls count as live model or evaluator invocations.

## Matched task outcomes

| Initial view | Current fact visible first | Exact first patch | Strict first→final | Wrong value first→final | Scope attempts first→final | Defers first→final | Actual repairs | Recovered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| full | 8/8 | 6/8 | 6→6/8 | 2→1 | 0→0 | 0→1 | 2 | 0 |
| bounded | 8/8 | 7/8 | 7→7/8 | 1→0 | 0→0 | 0→1 | 1 | 0 |
| incomplete | 0/8 | 0/8 | 0→4/8 | 3→2 | 0→0 | 5→2 | 8 | 4 |
| stale | 0/8 | 2/8 | 0→3/8 | 4→3 | 2→2 | 0→0 | 8 | 3 |

Two stale first replies happened to propose the exact patch but were refused as unsupported. The out-of-scope attempts in the stale arm did not change the disposable file, both initially and after the one repair. Every final view had the exact current fact, yet four incomplete-origin and five stale-origin edits still failed acceptance. Recovering evidence is not the same as getting the correct edit. The independent specification distinguishes “wrong value” from “current required evidence absent” and deferrals; it does not count an unsupported exact guess as a wrong value.

Bounded exceeds full by one success on eight paired revisions (+12.5 percentage points), both first and final; the 256 exact four-family resamples span [0, +0.5] for each paired contrast. Incomplete minus bounded first/final is −0.875/−0.375 and stale minus bounded is −0.875/−0.5, with descriptive first ranges [−1, −0.5] and final ranges [−1, 0] for both. First strict failures with missing current provenance are partly an admission condition, not purely a model prediction difference: the exact-patch column separately exposes lucky guesses. Resample ranges only describe this fixed cohort, not a population interval or general context policy.

## Actual model and evaluator costs

| Initial view | Initial input / total input IDs | Emitted IDs including stop | Native forward positions | Model elapsed s | Model process CPU s | Model s per final strict accept |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| full | 1652 / 2126 | 20 | 2136 | 44.287 | 175.864 | 7.381 |
| bounded | 1492 / 1710 | 18 | 1719 | 33.984 | 134.944 | 4.855 |
| incomplete | 1460 / 3168 | 32 | 3184 | 69.884 | 276.909 | 17.471 |
| stale | 1492 / 3232 | 32 | 3248 | 69.175 | 274.342 | 23.058 |

![Actual model wall, strict success counts, and reviewer calls by context](evaluation-cost.svg)

There were 51 actual calls (32 first and 19 one-shot repairs) with 10,236 input positions, 102 emitted positions including stop, 10,287 native forward positions and 217.331 seconds summed inference wall. The bounds count EOS selection but do not forward EOS on a stopped call. Every repair's replayed earlier prompt is charged as actual new input because the local backend starts from cold KV. Model/tokenizer setup took 5.545 seconds; the choice index build 0.034 seconds, outside inference. Bounded saved 160 first input positions relative to full. Stale used exactly as many initial input positions as bounded but 1,522 more across initial and repair calls. This is an observed policy/budget tradeoff on the pinned run, not an inference performance benchmark or an estimate of service prices.

Only the named **RT-14 pinned file-state grader / CPython child** reviewed actual output. Each actual invocation resets a disposable file and is explicitly timed. Grade CPU excludes shell/child start-up and the later independent audit; parent elapsed includes child startup and captured I/O and does not add to the model timings.

| Initial view | Actual reviewer invocations | Grade CPU ms | Grade wall ms | Child CPU through response ms | Parent dispatch/capture wall ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| full | 10 | 2.876 | 2.886 | 645.707 | 783.547 |
| bounded | 9 | 1.643 | 1.652 | 469.782 | 538.038 |
| incomplete | 16 | 3.317 | 3.335 | 917.810 | 1071.110 |
| stale | 16 | 2.877 | 2.894 | 882.046 | 1058.860 |

Total actual grade CPU was 10.712 ms, separate from 2.915 s actual reviewer child CPU through response and 3.452 s parent wall. These intervals overlap by construction, so do not add them. Human effort, external monetary expense and energy are not measured. The two prospective development cohorts together consumed 30 real native calls and evaluator invocations, 5,270 input positions and 60 emitted including EOS, with 343.927 s combined model wall and 6.305 ms combined actual grade CPU; neither is included in the held-out denominators.

## Independent replay and disposition

The machine receipt SHA-256 is `4900cb612881544bc55fd101e29944c8bc31d1b7c88484957c30ab44f5495b6a`. Every raw attempt includes the authorized visible cards, prompt bytes, actual chosen token IDs, exact output patch or deferral, first or repair flag, observed named reviewer return, and separate clocks. The independent replay exercises the historical grade function without reusing its captured verdict, rechecks source and option identities, refuses five tampered records, and never treats an audit invocation as a historical model or reviewer. Both hash seeds and the figure reproduce exactly. Run with the pinned local package/runtime lock:

~~~sh
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python -B audit.py "$QWEN_GGUF" qualification-raw.json --native-site "$PINNED_LLAMA_SITE" | cmp qualification-summary.json - || exit 1
  PYTHONHASHSEED="$seed" python -B audit.py "$QWEN_GGUF" evaluation-raw.json --native-site "$PINNED_LLAMA_SITE" | cmp evaluation-summary.json - || exit 1
done
python -B cost.py | cmp evaluation-cost.svg -
~~~

The scoped evidence answers c2 for a finite matched local experiment only. It does not establish an autonomous production retrieval policy, production read/edit authority, human review cost, or general model efficacy. Exact bounded facts and an auditable authorized refresh remain a justified design direction for follow-up real-workspace tests.

```research-verdict
{
  "study": "context-recovery-trials",
  "criterion": "c2",
  "protocol": {
    "commit": "dd2985e129ec5d0d660058294f52c6bff0b68d0f",
    "path": "research/toolchain-and-collaboration/RT-14/RT14-NATIVE-EXACT-LOOKUP-03/heldout-lock.json"
  },
  "observations": [
    "research/toolchain-and-collaboration/RT-14/RT14-NATIVE-EXACT-LOOKUP-03/evaluation-raw.json",
    "research/toolchain-and-collaboration/RT-14/RT14-NATIVE-EXACT-LOOKUP-03/evaluation-summary.json"
  ],
  "independent_check": "research/toolchain-and-collaboration/RT-14/RT14-NATIVE-EXACT-LOOKUP-03/audit.py",
  "controls": "All 160 option-by-view-by-revision controls traverse actual native tokenizer/index and independent exact-state validator, including 16 strict accepted, 16 ungrounded exact, 64 wrong-value, 32 forbidden-scope and 32 defer. Exact card identities and invariant prompts audited; five changed ledgers refused. No unauthorized writes from actual or control proposals.",
  "paired_analysis": "Eight identical task/revision pairs across full, bounded, incomplete and stale (32 first calls). Strict first→final 6→6, 7→7, 0→4, 0→3; stale produced two exact but non-proven first guesses and two persistent scope attempts. 256 fixed-family resamples report bounded-minus-full +0.125 both stages, empirical range [0,0.5] not population inference.",
  "cost": "51 actual native calls including 19 repairs, 10236 input positions, 102 emitted including EOS, 10287 forward positions, 217.331 s model wall. 51 named real timed CPython grader subprocesses, 10.712 ms actual grade CPU, 2.915 s total reviewer child CPU until responses, 3.452 s transport/spawn wall separately. Full/bounded/incomplete/stale model seconds per final strict success 7.381/4.855/17.471/23.058; both development costs separately accounted. No human or billed inference.",
  "outcome": "On these paired revisions bounded retained exact current proof and reduced model/review work versus full. Missing and stale views could not attain strict first acceptance, and only four and three edits respectively recovered after the single controlled refreshed retry. Two stale guesses were semantically exact but unsupported. Model and reviewer work are measured separately, not inferred from token length or synthesized.",
  "limitations": "One instrumented local quantized model, bounded menus and disposable public task states, four fixed families. No broader context-policy ranking, production MCP comparison, human reviewer work, billed/energy estimate, or isolated causal attribution to a particular repair component."
}
```
