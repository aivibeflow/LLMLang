# POB-002 — Ordinary typed verification of first match

**Registry study ID:** contract-corpus-routing · c3

**Research item:** POB-002-FIRST-MATCH

**Status:** Completed for one maintained typed reference and its two negative controls

**Decision status:** Exploratory

**Baseline:** 8f7706cee61229491b278cf917d22e83fbd6c400, with maintained Toolchain source a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1

**Evidence type:** Executable ordinary Toolchain, captured SMT inputs and independent finite native replay

**Updated:** 2026-12-20

## Problem and hypotheses

[POB-002](cases/POB-002.json) requires the least matching index or −1 if the target is absent. An ordinary typed proof needs to distinguish first match from existence or last match. The maintained first-byte route verifies the exact forward reference under its typed guarantee. Can its normal publication gate distinguish the benchmark's exact last-match fault and a malformed traversal that skips the first cell?

The ordinary reference verifies and publishes. The skip-first control produces an ordinary UNKNOWN report with a solver countermodel and mandatory refusal. The exact last-match body also fails publication, with both proof roles unsupported and no solver query. Native observations then distinguish the last-match and skip-first behavior directly under separate plain contracts.

## Formal model and assumptions

The logical elements and needle range over {-1, 0, 1}; length ranges from zero through three. There are 120 distinct list/needle pairs. Each signed input is encoded as the byte x + 1, a bijection on this alphabet. The encoding preserves equality and list position. The C-facing wrapper constructs the exact length slice and maps the typed None result to −1. Positive and negative variants use the same encoding and projection.

The carrier has three physical data cells, with unused cells padded independently from the alphabet. This expands to 324 carriers for each run. Exactly 24 logical pairs contain multiple matches. The initial package subject for every proof request has signature (ByteSlice, U8) → Option<Usize>, with the same predicate first_byte(bytes, needle) in both offered and required roles.

```mermaid
flowchart LR
    I["Logical list and needle"] --> E["Injective encoding and a length-bound slice"]
    E --> P["Exact typed first, last or skip-first body"]
    P --> V["Ordinary verifier and required gate"]
    V --> A["First publishes"]
    V --> U["Last is unsupported"]
    V --> S["Skip-first has a countermodel"]
    P --> N["Separate plain-contract O0 and O3 calls"]
    I --> O["Enumerate matching logical indices"]
    N --> C["Compare all return values"]
    O --> C
```

The diagram separates exact proof roles from finite execution. Native comparisons keep the same traversal body bytes while changing the subjects to permit ordinary plain-contract compilation of all three. No physical reads are claimed.

## Prior art and alternatives

The [maintained first-byte test](../../../draft/build/server/tests/owned_c_string_target.py) uses wrong-byte, wrong-position and skipped-position controls. This experiment reuses the same reference and verifier, adds the exact POB-002 last-match body, and checks the signed finite benchmark end to end through the byte encoding. The [bounded sum experiment](POB-001-BOUNDED-SUM.md) uses a separate scalar proof projection after a strong slice authoring refusal. Here the reference sequence guarantee itself has an ordinary typed proof route. Comparing successful lookup only would allow both a valid first result and an incorrect later result.

## Experiments and method

**Fixture:** [Protocol](POB-002-FIRST-MATCH/protocol.json), [canonical bodies](POB-002-FIRST-MATCH/bodies.json), [ordinary runner](POB-002-FIRST-MATCH/check.py), [independent audit](POB-002-FIRST-MATCH/audit.py) and [SMT streams](POB-002-FIRST-MATCH/wire/).

**Tool versions:** CPython 3.12.14, Rust 1.85.1 and Z3 4.13.3 on Linux x86-64. Boogie 3.5.5 is available in the unchanged ordinary environment. Both receipts identify executable and exact source bytes.

**Expected output:** Exit zero, byte-identical saved SMT streams, and matching roles and observations under seeds 37 and 91.

The runner authors each proof candidate in a fresh catalog, reads back the exact selected implementation and matching contracts, and finds the saved body and public roles. A forwarding wrapper captures actual solver input, then the audit replays it against the pinned Z3 executable. The public result reuses the identical body query within the verification request. The skip-first stream contains a second check when the failed required verification is repeated at commit. These are transport counts.

The audit also binds all 120 logical slices and needles in each emitted violation formula. It leaves the cursor and proof state under the captured assumptions. Reference yields 120 UNSAT and skip-first yields 120 SAT. The skip-first initialization violates the emitted invariant before any array content affects the path, so only the separate native observations give per-input extensional failures. The audit emits no synthetic query for the unsupported last-match role.

## Completion criteria and observations

| Scoped criterion | Observation | Boundary or falsifier |
| --- | --- | --- |
| Ordinary typed reference | Both body conformance and public refinement were VERIFIED. Exact solver stream contains one UNSAT check. The required publication succeeded. | A missing role, stale identity or mismatched SMT stream would falsify this qualification. |
| Ordinary exact last-match mutant | Both roles were UNSUPPORTED and the required gate returned VerificationFailed. No solver ran for this exact candidate. | This is confined to the maintained translator's observed profile. |
| Ordinary recognized control | Both skip-first roles were UNKNOWN with the explicit countermodel reason. Both captured checks replay SAT. The required gate returned VerificationFailed. | Solver SAT here establishes a failed verification condition. Native returns show the extensional difference independently. |
| Finite native result | Per mode and variant, all 324 carriers matched the oracle for that body. Against the benchmark reference, last differs on 24/120 logical cases and 30/324 carriers. Skip-first differs on 39/120 logical cases and 81/324 carriers. Reference agrees on every case. | A padding-sensitive return or wrong empty-list or repeated-match answer would falsify this result. Both native artifacts report unchecked. |

The smallest observed last-match witness is list [−1, −1] with needle −1, which yields 1 where O1 requires 0. Skip-first yields −1 on singleton [−1] with needle −1. The [audit ledger](POB-002-FIRST-MATCH/audit.json) records the complete grounded verdicts, counts and first witnesses. These are exhaustive finite observations, so a timing chart would add no information.

## Limitations and decision boundary

The selected typed route proves one byte-equality scanning shape and applies to POB-002 through the injective encoding. A different list predicate or traversal requires matching source and generated obligations. Independent proof certificates, observable reads, binary-level proof and broader generalization are open. The [Stage 1 criterion](../../research-management/registry/stage-1.json) continues under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

### Remaining aggregate cases

| Separate case | Exact next comparison | Strong typed boundary |
| --- | --- | --- |
| [POB-003](cases/POB-003.json) | Compare all 40 lists with sortedness and multiplicity checked independently. Use the deduplicating fault and retain length in the returned carrier. | The first-byte proof cannot show sequence multiplicities. Qualify a maintained sorted-permutation route separately from a bounded scalar sorting network. |
| [POB-004](cases/POB-004.json) | Compare all 334 list/interval pairs. Check unchanged length, every mirrored inside position and each unchanged outside position. Try the whole-list reverse control. | Preserve the exact outside-range frame. A full-vector copy result supplies no count toward arbitrary subrange mutation. |
| [POB-005](cases/POB-005.json) | Compare all ten increasing triples. Check retained keys, root and in-order traversal separately. Retain a dropped-left-child control. | Tree identity and structural rotation require a separate typed result rather than inferring shape from sorted keys. |

The same independently enumerated carrier and normal gate structure can be reused for POB-003 and POB-004. Their exact contracts and selected proof roles still need separate evidence. The tree fixture needs different inputs and an explicit structure observation.

## Reproduction and traceability

Use the repository root with the recorded Toolchain, Rust compiler and Z3 libraries available. The [seed 37](POB-002-FIRST-MATCH/evidence-37.json) and [seed 91 receipts](POB-002-FIRST-MATCH/evidence-91.json) retain separate loaded image identities.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-002-FIRST-MATCH
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" \
    "$out/$seed-wire" > "$out/$seed.json" || exit 1
  python3 -B "$study/audit.py" "$out/$seed.json" "$out/$seed-wire" "$Z3" > "$out/$seed-audit.json" || exit 1
  cmp "$out/$seed-audit.json" "$study/audit.json" || exit 1
  diff -r "$out/$seed-wire" "$study/wire" || exit 1
  diff -u <(jq -S 'del(.native.modes[].image_sha256)' "$out/$seed.json") \
    <(jq -S 'del(.native.modes[].image_sha256)' "$study/evidence-$seed.json") || exit 1
done
```

Both seeds reproduced the proof queries and finite results. Image digests are retained separately. Report structure and diagram correspondence were checked. Hosted Mermaid rendering and independent human peer review were not performed.
