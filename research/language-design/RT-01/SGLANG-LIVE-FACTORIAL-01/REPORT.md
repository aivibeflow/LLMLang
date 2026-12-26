# RT-01: native schema constraints and SGLang branching on fresh staged edits

- **Study:** `sglang-generation-and-branching/c3`.
- **Experiment:** `SGLANG-LIVE-FACTORIAL-01`.
- **Baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9`.
- **Status:** Complete recovered experiment and complete ordinary Toolchain projection; independent review supports c3 for this bounded comparison. This report changes no product decision.

## Question, frozen design and boundary

Does a native JSON-schema factor change independently accepted staged edits, and does SGLang's independent-call versus fork/join path make a separate difference? The two factors were crossed at equal attempt budgets. The [historical live TinyStories study](../RT-01-SGLANG-PINNED-INFERENCE.md) had no accepted staged outputs and some slots lacked a proven feasible continuation. The current experiment uses a public instruction-tuned Qwen2.5-Coder-1.5B-Instruct Q4_K_M checkpoint, pinned alongside the exact released llama.cpp CPU libraries and SGLang source in [the environment manifest](environment.json). The four frontend source files match the historical SGLang frontend. Its real `RuntimeEndpoint` invokes the pinned native model on each prompt. In the schema arm, the endpoint translates the issued schema into llama.cpp's native next-token constraint; the free arm has no such constraint. This is **not** the production SGLang/GPU engine, a warm-cache study or a parser feeding scripted answers.

The [base protocol](protocol.json) separates three held-out contexts, two prompt slots, two orchestration routes and two schema modes. The first correctly functioning development gate produced four accepted real model responses, but the first full original held-out batch hit its outer **420-second watchdog** without a complete receipt. The exact measured development gates, original timeout and knowledge boundary are preserved in [qualification](QUALIFICATION.md) and [the timeout record](recovery/protocol.json). Its completed/started request count, arm timing and result are **unlogged**, not zero. A previous decorator startup failed before model allocation and is also recorded. Neither diagnostic enters any paired result below.

The [fresh independent cohort and expected snapshots](recovery/cohort.json) were published before the recovery, at `5e324525d278fbdc4840044d000660864582a777`. The [recovery protocol](recovery/protocol.json) at `4252f1ad9726da7ba0e10c7bd6b973bf008a6f08` changed the held-out IDs/values and fixed a common 72-generation-position cap; both CPU workers kept the same cap and choice of output cues. The [watchdog-only amendment](recovery/watchdog-amendment.json) at `e87d5309a9ff2c155415b37b015fd6686d482bbd` changed only the outer per-worker wall safety limit to 2,400 seconds. Both real schema routes then passed the 72-position development gate again (4/4); its complete [receipt](recovery/raw/development.json), [journal](recovery/raw/development.jsonl) and [independent check](recovery/raw/development-summary.json) were published at `e4e0846de83cd72e7c03a436bb739c275c59598f` **before either fresh held-out run**. The new held-out results do not contain development attempts, historical trial answers or the timeout. Recorded per-reply journals flush after each genuine sampled reply.

```mermaid
flowchart LR
    E["Frozen staged oracle and positive gate"] --> S["Same two prompts per held-out context"]
    S --> F["SGLang independent or fork/join"]
    F --> M["CPU Qwen with free or native schema decoding"]
    M --> J["Exact HTTP payload, token stream and reply"]
    J --> O["Independent binding, scope, value and ordered journal"]
    O --> P["Matched acceptance and local cost"]
    O --> G["Separate ordinary MCP graph/revision projection"]
```

## Independent acceptance and controls

The producer receives the same visible task and initial snapshot in each matched arm. The JSON shape has two complete staged snapshots and the finite fields for binding, direct/selected invocation, ordered labels and numeric offset. Schema checks syntax, field domains and shape; it does **not** encode the task ID or its correct fields. Greedy native inference chooses the actual content. Each held-out case records an independently known valid continuation for each actual prompt using the **same native tokenizer and actual llama.cpp grammar**, including a grammar-admitted EOS: **44–45 of 72 positions**, checked separately before sampled requests. The reference continuations are never forwarded to the model.

The [frozen staged oracle](recovery/oracle.py) independently checks exact issued scope and both full snapshots (including changes that must not occur), selected or pinned provider and the values and ordered event labels on four finite input pairs. In the order-only stage, equal values do not erase the distinction between `LR` and `RL`. Positive known edits pass. Separately constructed wrong-scope, wrong-binding, wrong-exact-call, wrong-order, wrong-offset and malformed/duplicate-field controls are refused at their declared boundaries in each cohort. This acceptance oracle is deliberately separate from the Toolchain projection described below. It is a finite staged-operation semantics, not a proof of native I/O effects.

The [independent factorial checker](recovery/audit.py) compares actual prompt text, capped budgets, allowed native schema fields and sampling parameters outside the tested schema, and independently scores response bytes. The [journal check](recovery/journal_audit.py) binds all 24 complete replies per worker to its original per-attempt write with correct case, slot and arm, with no duplicate slots. The [token pairs check](recovery/token_pairs.py) compares emitted token IDs and bytes, not just the acceptance summary. Issued requests are arranged by matched prompt slot in the retained batches; the journal additionally preserves the backend completion order. Each fork arm performed three actual zero-generation prefix preload calls per repeat; the serial CPU bridge did no generation for those preloads.

## Matched results and cost

[Held-out 37](recovery/raw/heldout-37.json.gz) · [Held-out 91](recovery/raw/heldout-91.json.gz) · [Journal 37](recovery/raw/heldout-37.jsonl.gz) · [Journal 91](recovery/raw/heldout-91.jsonl.gz) · [Independent output](recovery/raw/summary.json)

| Arm | Accepted / attempted per repeat | Distinct accepted cases per repeat | Generated positions per repeat | Measured route + oracle seconds 37 / 91 | Seconds per accepted attempt 37 / 91 |
|---|---:|---:|---:|---:|---:|
| Independent, free | 0 / 6 | 0 / 3 | 432 | 274.155 / 1,348.483 | Undefined |
| Fork, free | 0 / 6 | 0 / 3 | 432 | 539.916 / 264.808 | Undefined |
| Independent, native schema | 6 / 6 | 3 / 3 | 266 | 721.929 / 283.455 | 120.321 / 47.242 |
| Fork, native schema | 6 / 6 | 3 / 3 | 266 | 610.407 / 294.119 | 101.734 / 49.020 |

Each free reply used the cap and was malformed under the fixed strict reader; each constrained reply reached EOS and passed the independent oracle. Thus in both frontend routes the schema conversion changed all six exact replies per repeat, with a paired acceptance delta of +1 in **each** context. Fork minus independent was zero in each context at either schema setting; [raw comparison](recovery/raw/token-pairs.json) also finds emitted token IDs and output bodies equal on all six paired slots per schema level per repeat. All 27 ordered resamples of three independent contexts give the same three-case deltas; those resamples describe only this task mix. Slots and seeds repeat contexts, so the 48 calls are not 48 independent research units.

Each worker recorded 1,396 native generated positions total, including EOS when emitted; each arm had 932 prompt IDs. Native schema therefore used 166 fewer generated positions per arm at the same cap, but live decode spans varied from **42.423 to 288.012 seconds in seed 37**, and **42.020 to 366.100 seconds in seed 91**, outside any credible relative speed ranking. The arms' total seconds include malformed attempts and frontend/oracle work, not just the successes. Common setup outside the table was 3.644 and 3.627 seconds. [Worker 37](recovery/raw/status-37.json) and [worker 91](recovery/raw/status-91.json) completed normally in 2,153.581 and 2,197.363 seconds, respectively, with 24/24 durable journals each. The workers ran concurrently on disjoint logical CPU masks, sharing host resources; per-worker elapsed values are not additive wall time or metered CPU seconds. Neither repeated state nor contention was inferred to be a production SGLang performance effect.

Costs outside this factorial remain visible: the original unscored held-out attempt consumed its 420-second watchdog, with no usable arm timings; 128-position development used 14.512 / 12.226 seconds for the two schema routes plus 4.443 seconds setup; the 72-position gate used 108.767 / 104.567 seconds plus 2.296 seconds setup. No paid provider or participant was invoked. Tool acquisition and setup before recorded phases are not priced. The separate Toolchain projection below is not included in the causal model-factor table.

## Separate real Toolchain projection

Under the [predeclared projection](toolchain-protocol.json), the first accepted original-slot output from seed 37's independent/schema route was selected for each of the three contexts. Ordinary `apply_change_set`, inspection and `commit_workspace` calls were made in each owned disposable project using the same pinned maintained server rebuilt at the named baseline. The exact model reply maps to two numeric functions that encode the typed stage snapshots; the stage binding in the graph points to the new function ID on each revision. Before stage 1, the same concrete edit with stale r0 returned ordinary `StaleRevision`, and independent inspection remained unchanged at r1. Then all three projects observed **r1 → r2 → r3** and emitted three real snapshots.

The [wire capture](recovery/raw/toolchain-wire.json.gz) and [independent revision audit](recovery/raw/toolchain-summary.json) associate exact reply digest, selected slot, concrete request, prior/current implementation and returned revision with those snapshots. Every actual apply request and reply is unchanged; only the disposable export directory prefix in successful commit responses is replaced for publication, with original and published body digests retained. The three graph checks took 1.213, 1.293 and 1.962 seconds (including per-disposable setup). They are **not** the criterion's primary scope/binding/effect oracle and do not claim actual native execution or I/O order from the numeric projection. The separately registered partial-only projection was not used because both full workers completed.

## Offline reproduction and decision limits

```sh
d=research/language-design/RT-01/SGLANG-LIVE-FACTORIAL-01
r="$d/recovery"
out=$(mktemp -d)
for seed in 37 91; do
  gzip -dc "$r/raw/heldout-$seed.json.gz" > "$out/heldout-$seed.json"
  gzip -dc "$r/raw/heldout-$seed.jsonl.gz" > "$out/heldout-$seed.jsonl"
  python3 -B "$r/journal_audit.py" "$out/heldout-$seed.json" "$out/heldout-$seed.jsonl" |
    cmp "$r/raw/journal-$seed.json" -
done
python3 -B "$r/audit.py" --development "$r/raw/development.json" \
  "$out/heldout-37.json" "$out/heldout-91.json" | cmp "$r/raw/summary.json" -
python3 -B "$r/token_pairs.py" "$out" | cmp "$r/raw/token-pairs.json" -
gzip -dc "$r/raw/toolchain-wire.json.gz" > "$out/toolchain-wire.json"
cp "$d/toolchain_audit.py" "$r/oracle.py" "$r/cohort.json" "$out/"
python3 -B "$out/toolchain_audit.py" "$out/heldout-37.json" "$out/toolchain-wire.json" |
  cmp "$r/raw/toolchain-summary.json" -
```

For a fresh live trial use the exact frontend source, model, binary hashes and Python dependencies in [the environment manifest](environment.json), and make that manifest available as the driver's sibling `environment.json`. Use a fresh directory, actual native `fit` gates and local loopback only. Preserve the original receipt set and keep any changed pins, host constraints or protocol in a new registration. The primary result covers three bounded staged edit contexts and one pinned native CPU model. It is not evidence that a production SGLang engine, GPU configuration, dynamic schema or unrestricted LLMLang authoring will behave identically.

```research-verdict
{
  "study": "sglang-generation-and-branching",
  "criterion": "c3",
  "protocol": {
    "commit": "e4e0846de83cd72e7c03a436bb739c275c59598f",
    "path": "research/language-design/RT-01/SGLANG-LIVE-FACTORIAL-01/recovery/protocol.json"
  },
  "observations": [
    "research/language-design/RT-01/SGLANG-LIVE-FACTORIAL-01/recovery/raw/heldout-37.json.gz",
    "research/language-design/RT-01/SGLANG-LIVE-FACTORIAL-01/recovery/raw/heldout-91.json.gz",
    "research/language-design/RT-01/SGLANG-LIVE-FACTORIAL-01/recovery/raw/heldout-37.jsonl.gz",
    "research/language-design/RT-01/SGLANG-LIVE-FACTORIAL-01/recovery/raw/heldout-91.jsonl.gz",
    "research/language-design/RT-01/SGLANG-LIVE-FACTORIAL-01/recovery/raw/summary.json",
    "research/language-design/RT-01/SGLANG-LIVE-FACTORIAL-01/recovery/raw/token-pairs.json"
  ],
  "independent_check": "research/language-design/RT-01/SGLANG-LIVE-FACTORIAL-01/recovery/audit.py",
  "controls": "Native tokenizer/grammar feasibility checked for all exact prompts including EOS; known legal stages accepted and wrong scope, binding, call, order, offset, malformed and duplicate controls rejected prospectively. Separate journal auditor joins all exact emitted replies; the three stale MCP projection controls are supplemental.",
  "paired_analysis": "Three independent held-out contexts, two prompt slots per context, four matched factorial arms and two repeats. Each seed: schema 6/6 both routes, free 0/6 both routes; schema +1 in every context and branch contrast 0, including exact token comparisons. Context resampling does not treat repeated attempts as independent.",
  "cost": "Each mode has six equal-capped attempts per repeat. Per repeat free arms emitted 432 positions each with undefined seconds per acceptance; schema arms emitted 266 each, with independent 120.321/47.242 and fork 101.734/49.020 route-plus-oracle seconds per accepted attempt for seeds 37/91. Setup and developmental costs reported separately. The earlier 420-second timeout has unknown attempt/arm usage and is not scored. Shared host contention prevents causal timing claims.",
  "outcome": "Actual native schema constraints changed the accepted edits in each route, while SGLang fork/join versus independent routes did not change outputs in this matched finite study. Independently frozen staged scope, binding and ordered-effect oracle is separate from the three ordinary numeric MCP projections.",
  "limitations": "Three fresh finite contexts with one pinned native CPU model. Does not reproduce the 36 historical slots, establish production speed or GPU behavior, or prove native ordered I/O effects."
}
```
