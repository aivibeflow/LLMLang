# RT-01 — Live BAML and strict JSON on matched staged edits with controlled presentation

**Registry:** `baml-client-parsing/c2`. Candidate completion evidence for independent integration review.

This measures two actual parsers on byte-identical local model responses under assigned bare or fenced presentation. It is not an estimate of spontaneous fence prevalence, a BAML proof/contract mechanism or a production Toolchain publication. Both earlier prospective gates remain immutable: the [first](../BAML-QWEN-STAGED-LIVE-01/REPORT.md) obtained BAML 1/4 and strict 0/4 independently accepted; removing unrelated sample atoms in the [second](../BAML-QWEN-EXPLICIT-STAGED-LIVE-02/REPORT.md) produced four semantically valid fenced replies, but no bare positive for both clients.

The held-out corpus is eight author-created public tickets in four named operational families. They share a finite operation with two observable phases: reserve, then activate. Two graph areas start with distinct bindings. The submitted edit must update only the named area with the exact binding and record the requested event order for each phase; reversing events with unchanged values is a separately refused control. The phase/graph/trace [oracle](judge.py) operates on parsed structured data, independent of parsing, model sampling and timing.

```mermaid
flowchart LR
    P["Assigned native format prefix"] --> N["One local Qwen call"]
    N --> R["Exact prefill bytes plus untouched emitted suffix"]
    R --> B["Generated BAML parse.Propose"]
    R --> S["Strict JSON no framing recovery"]
    R --> W["Read-only raw witness"]
    B --> J["Independent staged graph and effect judge"]
    S --> J
    W --> D["Diagnostic-only projected comparison"]
    J --> Q["Shared retry only if either route fails"]
```

The [official local Qwen 1.5B Instruct model](https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/tree/f86cb2c1fa58255f8052cc32aeede1b7482d4361), source-built llama.cpp 0.3.19, generated [BAML 0.226.3 client](https://pypi.org/project/baml-py/0.226.3/) and CPython JSON reader use exact [runtime hashes and versions](runtime-lock.json). Each request conditions actual native greedy sampling with an assistant content prefix of open brace + LF or a Markdown JSON opening fence + open brace + LF. There is no grammar masking, prepended answer body or parser-specific request. The native backend returns only the new suffix; the caller reconstructs the response as exact prefix plus raw native suffix. The prefix IDs are charged with the model's input positions, not counted as emitted tokens. Both clients receive the exact same reconstructed bytes. The generated client uses its local synchronous parse API, not its transport or any hidden model calls. BAML parse success and independent edit acceptance are separate. Strict JSON checks the entire raw object, exact fields and types, and duplicate keys; it does not use the diagnostic before/after normalization witness.

When either client fails, both receive the one actual shared bare-conditioned retry, using the same task and previous full reply quoted as data, not parser error feedback. Actual pool costs count the retry once. Route-specific figures are counterfactual subsets of that one pool: a route stops after its first complete independently accepted response. Model setup is excluded from both per-route figures and is reported separately. Parser/oracle timing is separate from inference. No external service or participant is involved.

## Registration and raw preservation

| Boundary | Published revision and artifact |
| --- | --- |
| Prospective design (before any development calls) | `f71cd48e934e6e1410f5bf4f1b855613544de1ae`, [protocol](protocol.json), exact runtime lock, four new development cases. |
| Positive development freeze (before held-out authoring) | `e65f57aeadbdd0c15a2b2f971162d295a2b6124d`, [four actual development replies](qualification-raw.json) and [independent audit](qualification-summary.json); BAML accepted 3/4 and strict accepted 1/4. One genuine bare reply passed jointly and two genuine fenced replies passed BAML but were refused by strict. |
| Held-out registration (before any held-out calls) | `53a9920b08c93da71e963138fb106fd574293fd7`, [eight exact cases](evaluation.json) and [held-out lock](heldout-lock.json). |
| Post-protocol results | `17d2047250be9cce24aa607eedb91f49a235a496`, [raw receipt](evaluation-raw.json), [paired audit](evaluation-summary.json), and [native token receipt check](token-audit.txt). |

No held-out case ID or brief occurs in the development sets. Alternating assigned formats are balanced across each named task family. There are no excluded or incomplete attempts in the held-out pool; all 12 complete outputs ended on a native stop.

## Matched acceptance and normalization

| Outcome on eight held-out edits | Generated BAML | Strict JSON |
| --- | ---: | ---: |
| Parsed on first attempt | 8/8 | 4/8 |
| Independently accepted on first attempt | 8/8 | 4/8 |
| Accepted, assigned bare (first pass) | 4/4 | 4/4 |
| Accepted, assigned fenced (first pass) | 4/4 | 0/4 |
| Independently accepted after at most one shared retry | 8/8 | 8/8 |

The paired first-pass BAML-minus-strict effect is +4/8 (+50 percentage points, +1/2 in each fixed family), with final difference 0/8. The four disagreements are `hold_sparrow`, `hold_ember`, `hold_cloud`, and `hold_fern`. Each original reply is one exact JSON fence containing a semantically valid bare object; each counted retry is a new, independently accepted native bare continuation. No accepted payload differs in binding, scope or effect order among the eight replies parsed by both clients. BAML's projections also have zero changes versus the independently read diagnostic witness across all 12 raw replies, including the four where strict refuses wire framing. The diagnostic normalized witness passes the same stage judge on 12/12 complete replies; it does not admit anything to the strict arm. This is not evidence of repair of wrong or ambiguous semantics. Prior [fixed duplicate-field controls](../RT-01-BAML-STAGED-PARSER.md) remain relevant if an admission policy requires unambiguous original data.

## Actual inference and per-route stopping

| Resource | Actual shared pool | BAML route-stop subset | Strict route-stop subset |
| --- | ---: | ---: | ---: |
| Model calls, including retry | 12 | 8 | 12 |
| Retries | 4 | 0 | 4 |
| Input positions | 3,308 | 1,799 | 3,308 |
| Prefix positions included in input | 24 | 20 | 24 |
| Emitted suffix positions including stop | 965 | 643 | 965 |
| Prefix / suffix bytes in the returned reply | 56 / 3,074 | 48 / 2,054 | 56 / 3,074 |
| Summed full inference elapsed | 114.719 s | 69.550 s | 114.719 s |
| Summed process CPU | 449.642 s | 272.018 s | 449.642 s |
| Route model time per finally accepted edit | not a distinct route | 8.694 s | 14.340 s |

![Observed inference totals and overlapping route-stop subsets](evaluation-cost.svg)

BAML parser time in its consumed subset sums to 7.980 ms, strict to 0.191 ms; semantic judging sums to 0.546 and 0.730 ms, respectively. These totals are single-host trace timings including startup effects, not a general parser benchmark. Cold model/tokenizer initialization was 4.260 s, outside the above figures. The three separate development experiments had 12 actual requests in total, 2,483 input positions, 923 emitted positions including stop, and 93.246 s summed inference; this includes both unsuccessful prior gates and is not merged into the held-out denominator. No monetary charge is inferred from CPU time or tokens.

## Reproduction

The native token replay checks raw exact bytes with no inference on all 12 calls, including every retry, and confirms the content prefix and emitted suffix independently reconstruct the archived reply. Known canonical payloads with observed exact prefix fit in at most 46 of 160 generated positions including EOS. The separate [ledger replay](audit.py) runs actual BAML and strict again on the archived bytes, checks separate timing fields and retry logic, recomputes graph dispositions and cost denominators, and rejects six deliberately altered receipts. Wrong binding, extra graph scope, and reversed events in the complete syntactically valid controls fail the independent stage checks for both parser outputs.

The raw held-out SHA-256 is `c96370122088bc31ad9849588f7b666032ad6cfda397faac4cc820bedccc8caa`. Run in the pinned Python environment and study directory:

~~~sh
baml-cli generate --from baml_src
BAML_LOG=off PYTHONHASHSEED=37 python -B audit.py qualification-raw.json | cmp qualification-summary.json -
BAML_LOG=off PYTHONHASHSEED=37 python -B audit.py evaluation-raw.json | cmp evaluation-summary.json -
BAML_LOG=off PYTHONHASHSEED=91 python -B audit.py evaluation-raw.json | cmp evaluation-summary.json -
BAML_LOG=off python -B token-audit.py "$QWEN_GGUF" evaluation-raw.json --native-site "$PINNED_LLAMA_SITE" | cmp token-audit.txt -
python -B cost.py | cmp evaluation-cost.svg -
~~~

The recorded token replay output is: “Verified 12 prompt, assistant prefix, emitted suffix and known EOS-fit token receipts without inference.” The archived parser ledger and cost figure are byte-identical on replay. Fresh generation and wall timings on another host are different from replaying archived data. The scoped criterion is answered; it does not choose a production normalization policy or demonstrate savings under naturally occurring response styles.

```research-verdict
{
  "study": "baml-client-parsing",
  "criterion": "c2",
  "protocol": {
    "commit": "53a9920b08c93da71e963138fb106fd574293fd7",
    "path": "research/language-design/RT-01/BAML-QWEN-CONTROLLED-FORMAT-03/heldout-lock.json"
  },
  "observations": [
    "research/language-design/RT-01/BAML-QWEN-CONTROLLED-FORMAT-03/evaluation-raw.json",
    "research/language-design/RT-01/BAML-QWEN-CONTROLLED-FORMAT-03/evaluation-summary.json",
    "research/language-design/RT-01/BAML-QWEN-CONTROLLED-FORMAT-03/token-audit.txt"
  ],
  "independent_check": "research/language-design/RT-01/BAML-QWEN-CONTROLLED-FORMAT-03/audit.py",
  "controls": "Known correct bare and fenced inputs exercise both authentic parsers per task. All 12 issued real prompts and charged prefix/suffix receipts are byte-reconstructed from the native tokenizer, including a valid continuation within 46 of 160 generated positions with EOS. BAML and strict both parse but independently fail wrong binding, off-scope mutation and reversed-order controls before scoring; six altered attempt ledgers refused.",
  "paired_analysis": "Eight fixed matched cases in four format-balanced families. BAML and strict first-pass independent acceptance 8/8 and 4/8; both 8/8 after a single allowed shared retry. All four first-pass differences are exactly assigned fences. Zero binding, scope or ordered-effect differences in the eight direct paired projections or 12 BAML-only/paired comparisons with the raw witness.",
  "cost": "Actual shared pool produced 12 requests including four retries, 3308 input positions including 24 counted prefix positions, 965 actual emitted positions including stops, 114.719 seconds summed model wall. Route-stop subsets BAML eight calls and 69.550 seconds, strict twelve and 114.719 seconds. Parser/judge/cold setup and all development qualification costs separate; no billed or provider usage.",
  "outcome": "On exact controlled-format staged replies, generated BAML eliminates wrapper-only refusal without changing the observed graph binding, scope or ordered effect contents. After actual shared retries strict and BAML accept the same eight edits. No semantic repair benefit claimed.",
  "limitations": "One quantized local Qwen revision, a finite staged graph oracle and four fixed format-balanced families; not spontaneous generation style, general speed/quality, conflicting or ambiguous raw admission, or production Toolchain publication."
}
```
