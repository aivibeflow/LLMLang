# POB-040 — Count and cost obligations on the executed finite scanner

**Registry study ID:** contract-corpus-routing · c3

**Research item:** POB-040-SOURCE-SCANNER

**Status:** Completed for the exact finite staged scanner. The ordinary while-loop route remains open.

**Decision status:** Exploratory

**Baseline:** 3db116db5686e213c15240465a4b10269ee97a28, with Toolchain source a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1

**Evidence type:** Executable ordinary Toolchain, exact Boogie and compiler input, finite native observations and independent archive audit

**Updated:** 2026-12-20

## Problem and hypotheses

[POB-040](cases/POB-040.json) asks whether a scan completes exactly n outer iterations and charges at most 2n logical work units when each visit costs at most two. The earlier [logical-work experiment](POB-040-LOGICAL-WORK.md) observed markers from native while loops and verified separate arithmetic summaries. This follow-up asks whether both ordinary obligations and the native output can be attached to the same finite executable scanner.

Both the reference and countdown staged scanners verify under the full contract and publish. The exact generated Rust bindings and loaded exports identify the same implementations as the ordinary proof. An exact strong request for the pure while body fails during authoring.

## Formal model and assumptions

The input has n in {0, …, 5}, cost in {0, …, 3}, and a selector. The ordinary claim admits selector zero and costs at most two, yielding 18 admitted points. Selector zero returns 128 × completed + work. Work fits in the lower 128-value interval. O1 checks the exact interval for n, and O2, in conjunction with O1, bounds the encoded result by 130 × n. Selector one observes separately accumulated visits, including visits with zero cost. This selector is outside the selected proof premise.

Each stage increments the visit count, accumulates the charge and completes an outer item. The countdown variant stops when its remaining count reaches zero. The rescan expresses each bounded logical inner visit as an explicit source stage within the selected branch. The omission stops before the last outer item. Compilers may optimize these computations, and no claim is made about instruction counts.

```mermaid
flowchart LR
    S["Exact bounded source stages"] --> V["Ordinary O1 and O2 and public refinement"]
    S --> C["Generated Rust adapter for the same implementation ID"]
    V --> P["Required published snapshot"]
    P --> C
    C --> N["Loaded O0 and O3 entry points"]
    T["Independent counts and work"] --> V
    T --> N
    L["Pure while body"] --> X["Strong authoring refuses before proof"]
```

The two positive scanners use one source identity each through verification, publication and executable build. The pure while attempt retains its own body and disposition.

## Prior art and alternatives

The [prior event study](POB-040-LOGICAL-WORK.md) uses separate instrumented source loops with a foreign observer at the ordinary gate. Its arithmetic summary bodies do not execute those loops. The present experiment establishes stronger ordinary source correspondence for a finite staged scanner, with a separate comparison to the earlier observed events. The [loop rule experiment](../RT-33/RT-33-NATIVE-VCG-LOOP.md) distinguishes loop invariants, frames and termination under an explicit model. While-loop translation and foreign effects still require their own evidence.

## Experiments and method

**Fixture:** [Protocol](POB-040-SOURCE-SCANNER/protocol.json), [canonical bodies](POB-040-SOURCE-SCANNER/bodies.json), [source generator](POB-040-SOURCE-SCANNER/templates.py), [ordinary runner](POB-040-SOURCE-SCANNER/check.py), [backend wire and compiler input](POB-040-SOURCE-SCANNER/wire/) and [independent audit](POB-040-SOURCE-SCANNER/audit.py).

**Tool versions:** CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3 on Linux x86-64. Exact source and tool hashes appear in the receipts.

**Expected output:** Exit zero, exact submitted proofs and compiler input and matching finite observations at both seeds.

The runner checks the exact source and selected contract before verification and after commit. It captures the ordinary body and refinement procedures. The audit evaluates emitted guards on 192 diagnostic inputs and interprets each emitted body on its 18 admitted points. It tests the captured postcondition over result values from −1 to 768 with both error states. This distinguishes full, O1-only and upper-bound-only claims independently of the solver's verdict.

The regular Rust compiler receives the exact captured generated input. For each C entry, the audit checks that the adapter calls the generated function named by the reviewed implementation hash. Each optimization builds from the snapshot containing the verified subjects. The default optimization and explicit level three are recorded separately. The loaded ABI exhausts all 48 carrier values for each accepted body and mode.

## Completion criteria and observations

| Source subject | Ordinary result | Independent comparison |
| --- | --- | --- |
| Reference and countdown, full O1/O2 | Both body and public roles verify and required commit succeeds. | Each admitted scan completes n items and stays within 2n logical units. Both native adapters bind to the exact proved source IDs. |
| Rescan, full O1/O2 | Body conformance rejects and required commit refuses. Equal-contract refinement verifies. | O1 holds throughout. O2 fails on seven of 18 inputs. The confirmed witness at n=2, cost=2 has two completed items, four visits and work eight against a bound of four. |
| Same rescan, O1 alone | Both roles verify and the narrowed contract publishes. | At n=5 and zero cost, all complete scans report zero cost. The rescan visits 25 times while both correct bodies visit five times. |
| Omission, full O1/O2 | Body conformance rejects with a confirmed source witness and required commit refuses. | Fifteen of 18 inputs fail O1. At n=2, cost=0 the witness completes one item and returns packed value 128. |
| Same omission, upper-bound inequality alone | The narrower body and public claims verify and publish. | The inequality holds. O1 is needed to interpret the bound as an exact scan relation. |
| Pure while body, full O1/O2 | ValidationFailed at authoring with “expected a plain immutable local name.” | The request does not reach the proof or publication gate. The message establishes the exact source-shape refusal only. |

Across the 384 native ABI observations per seed, 144 inputs satisfy the selected contract parameters and 240 are cost or selector diagnostics. All match the independent semantics of their exact bodies. Final counts, work and visits also agree with the [earlier event ledger](POB-040-LOGICAL-WORK/audit.json) on all 72 matched variant inputs. The [new audit ledger](POB-040-SOURCE-SCANNER/audit.json) records the separate comparisons. The categorical results require no timing chart.

## Limitations and decision boundary

Both benchmark obligations have exact ordinary source evidence and native corroboration for the same finite staged executable scanner. This covers the admitted finite carrier. The earlier instrumented while scanner still has an assumption-only foreign observer, and the pure while source still lacks an ordinary count-and-cost proof. A maintained loop renderer would need invariant, progress, count and cost obligations bound to the actual loop body. Real resource budgets, scheduler effects, machine instruction counts and independently checked Boogie certificates are outside scope. The broader [corpus routing criterion](../../research-management/registry/stage-1.json) remains open under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

## Reproduction and traceability

Use the recorded binaries and their .NET and Z3 runtime libraries. The [seed 37](POB-040-SOURCE-SCANNER/evidence-37.json.gz) and [seed 91](POB-040-SOURCE-SCANNER/evidence-91.json.gz) receipts preserve both image identities.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-040-SOURCE-SCANNER
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" \
    "$out/$seed-wire" > "$out/$seed.json" || exit 1
  python3 -B "$study/audit.py" "$PWD" "$out/$seed.json" "$out/$seed-wire" > "$out/$seed-audit.json" || exit 1
  cmp "$study/audit.json" "$out/$seed-audit.json" || exit 1
  for file in "$study"/wire/*.bpl; do
    cmp "$file" "$out/$seed-wire/${file##*/}" || exit 1
  done
  for mode in O0 O3; do
    gzip -dc "$study/wire/$mode.rs.gz" | cmp - "$out/$seed-wire/$mode.rs" || exit 1
  done
  diff -u <(jq -S 'del(.native[].elf_sha256)' "$out/$seed.json") \
    <(gzip -dc "$study/evidence-$seed.json.gz" | jq -S 'del(.native[].elf_sha256)') || exit 1
done
```

Both seeds reproduced exact submitted Boogie and Rust input, finite observations and audit. Artifact verification status remains unchecked. Diagram correspondence was reviewed against the bindings and gate outcomes. Hosted Mermaid rendering and independent human peer review were not performed.
