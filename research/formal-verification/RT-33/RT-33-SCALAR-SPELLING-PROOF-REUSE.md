# RT-33 — Shipped scalar proof reuse across spelling and verifier changes

[PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates) requires evidence to apply to the correct contract, translation and tool inputs. The [production scalar profile study](../../language-design/RT-31/RT-31-PRODUCTION-SCALAR-PROFILES.md) established that equivalent source spellings can have different implementation identities and exact Boogie programs in the callable-effects edition. It left actual proof reuse unmeasured. This follow-up tests whether a changed spelling regenerates obligations and whether it also requires new proof search. These are distinct stages of the real Toolchain.

## Method and comparison

The test uses the shipped workspace preview path and the exact stored subjects from the earlier scalar study. Its three fixtures cover an asymmetric branch, signed division and multiplication precedence. Each contract specifies all results on a 21-value interval. Each fixture gets a fresh catalog and repeatedly submits new workspaces to that same catalog. The runner compares returned `ImplHash`, contract hash, stored body and complete Boogie source digest with the earlier receipt. Independently of the response counters, it counts generator and solver actions from the server's timing journal. It reads categorical counts and discards durations.

```mermaid
flowchart LR
    B["Stored body and exact implementation identity"] --> G["Generate or retrieve the obligation chunk"]
    G --> Q["Build proof inputs for the lowered query"]
    C["Contract, profile and current verifier fingerprint"] --> Q
    Q --> R["Restore applicable successful procedure results"]
    R --> S["Run Boogie on remaining work"]
    R --> D["Preview reports verified or rejected"]
    S --> D
```

The generator key includes the function name and function inputs. The proof cache derives its applicability separately from lowered body, assumptions, contracts, normalized declarations, relevant declarations of callees and the loaded toolchain. The subject identifier in the emitted declaration is normalized in this code path. The cache stores successful procedure results individually. A refusal for the body can therefore coexist with a reusable successful refinement procedure. The study compares this production behavior with two possible policies. Keying all work to the exact implementation identity would rerun proof search on these spelling edits. Reusing a verdict solely because the same contract and native result sample are available would skip checking relevant code, inputs and tool provenance.

## Results

Each row ran once in each of three independent catalogs. Solver runs count the real Boogie proof-search action with Z3. A newly generated chunk and a reused verdict can both be present in the same preview.

| Preview position within each catalog | Generated Boogie chunks | Solver runs | Reused procedures | Verdict |
| --- | ---: | ---: | --- | --- |
| First structured body | 1 | 1 | 0 | Verified |
| Verbatim reparse of the rendered body | 0 | 0 | Body and refinement | Verified |
| Compact spelling with a new implementation identity | 1 | 0 | Body and refinement | Verified |
| Comment-only spelling with another new identity | 1 | 0 | Body and refinement | Verified |
| Repeat comment spelling | 0 | 0 | Body and refinement | Verified |
| Changed branch, operand or precedence | 1 | 1 | 0 | Rejected |
| Repeat rejected body | 0 | 1 | Refinement | Rejected |
| Restore the compact spelling | 0 | 0 | Body and refinement | Verified |
| Change the configured Z3 wrapper image only | 0 | 1 | 0 | Verified |
| Repeat under the changed wrapper image | 0 | 0 | Body and refinement | Verified |

Across all 30 previews the journal records 12 generated chunks and 12 solver runs. The six distinct spelling changes regenerate a chunk and reuse both verified procedures. The six rejected previews return source-confirmed counterexamples. Where a rejected case was repeated, the cached positive refinement could not stand in for body conformance. The tool intervention preserves the exact command, arguments and invoked Z3 binary and adds a trailing shell comment to the wrapper. It conservatively clears verdict applicability and retains generation. The subsequent preview uses the refreshed verdict. These are exact cache-regime observations, with no runtime or latency estimate.

## Limits and decision scope

This experiment demonstrates why exact implementation identity, the proof query inputs and the verifier fingerprint need distinct accounting. It adds an actual Boogie applicability result to the [candidate Lean renderer probes](../RT-32/RT-32-PROOF-FIELD-REPLAY.md) and the [shipped registry and proof action checks](../../toolchain-and-collaboration/RT-11/RT-11-REGISTRY-ACTION-BOUNDARIES.md). An independently replayed solver invocation for an equivalent spelling or a missing solver invocation for a repeated invalid body would falsify the scoped outcome. The presentation controls exercise three closed scalar bodies without external calls. They leave general correctness of normalization, broader renderer changes, proof certificates, proof transfer and cross-backend correspondence open. No change to the draft is proposed.

## Reproduction

Use the exact locked server from LLMLang `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1, CPython 3.12.14, Boogie 3.5.5 with .NET 8.0.419, and Z3 4.13.3-1 on Linux x86-64. The [receipt](SCALAR-SPELLING-PROOF-REUSE-01/evidence.json) retains the ordered stimuli, exact stable observations, input and tool digests, and proof and generation counts. The [runner](SCALAR-SPELLING-PROOF-REUSE-01/run.py) issues the previews and checks the journal. The earlier scalar study archives the exact Boogie source files. Python hash seeds 37 and 91 reproduced the receipt byte for byte. The Mermaid flow was checked against the ordinary server path. Hosted rendering was not exercised.

```sh
fixture=research/formal-verification/RT-33/SCALAR-SPELLING-PROOF-REUSE-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" \
  > /tmp/llmlang-spelling-proof-reuse.json
cmp "$fixture/evidence.json" /tmp/llmlang-spelling-proof-reuse.json
```
