# Proof Obligation Benchmark — exact ordinary-route census

**Registry study ID:** contract-corpus-routing · c3
**Research item:** CURRENT-ROUTE-CENSUS-01
**Status:** Completed for this census scope
**Outcome:** 24 published ordinary evidence anchors at the pinned revision, with a separate POB-040 candidate
**Decision status:** No decision requested
**Baseline:** PR #1090 at 483a4ab718fda7327cca3f417e373c83caf65a1a
**Evidence type:** Executable evidence audit and historical experiment receipts
**Updated:** 2026-12-20
**Normative boundary:** Exploratory

## Problem and hypotheses

Which fixed seeds have an exact ordinary Toolchain proof-route record? Which unrepresented family has the largest roster and a feasible first ordinary test? An ordinary anchor means the authored case or projection has a recorded Toolchain proof attempt and a matching outcome at the admission boundary. The attempt may be verified, rejected, unsupported or assumption-only. A nearby implementation or a test that only exercises native output can motivate an experiment but supplies no ordinary anchor by itself.

At the publication pin, 24 of the 40 exact seeds have an ordinary anchor. One of those 24 has an assumption-only cleanup route. The separate POB-040 supplement brings the same roster to 25 anchors. Aggregate traversal and structural order remain the largest eligible gap, with five seeds under either count.

## Completion criteria and evidence

| Criterion and observable test | Observed result and independent check | Remaining work |
| --- | --- | --- |
| c3 · Match generated obligations and selected routes to independently specified expectations | Replayed the historical join, checked all case bytes and revisions, and read decisive outcomes from 13 additional receipts. The [machine census](CURRENT-ROUTE-CENSUS-01/census.json) retains every case and its evidence paths, hashes and limits. | Qualify missing routes and unsupported stronger roles. Criterion c3 stays open. |
| Census protocol · Rank missing families without counting detached fixtures | The four output categories partition the 40 exact IDs. The 16 missing at the pinned baseline fall into disjoint groups of size 5, 4, 3, 1 and 3. Including the separate candidate changes the third group from 3 to 2. | Start with POB-001 and capture the exact typed request and submitted obligations, preserving any unsupported outcome. |

A missing or duplicate manifest row, changed seed revision or hash, incompatible receipt status, or detached fixture counted as ordinary would falsify the corresponding result. The [preregistered protocol](CURRENT-ROUTE-CENSUS-01/protocol.json) records the late evidence selectors and groups.

## Prior art and alternatives

The [historical route index](CASE-ROUTE-INDEX.md) covers 13 exact authored families. Its 108 finite variant records and 80 designated finite cells answer the finite benchmark question. The current census replays that index and augments the same roster. Counting successful builds, finite variants or native invocations could hide missing proof roles. Counting only successful publication would lose the unsupported and refused routes that subsequent experiments need to resolve.

The [T41 loaded sum study](../../language-design/RT-01/RT-01-T41-LOADED-ARITHMETIC.md) supplies a reusable prefix and read-index model. Its x86 matcher and Lean theorems concern its own pinned exports and assumptions. They do not participate in the POB-001 ordinary count.

## Formal model and assumptions

Each case is identified by its stable ID, revision and exact seed bytes. The audit assigns one evidence category to each ID. Within the ordinary category, the evidence strength remains scoped to the submitted claim and gate. The 40 fixed seeds are the denominator for both totals. Group ranking counts IDs without a published ordinary anchor, then removes POB-040 from that set for the candidate-inclusive result.

## Experiments and method

**Fixture:** The preregistered 40 seed files, the [historical index](CASE-ROUTE-INDEX-01/coverage.json) and the exact report and machine-receipt pairs in the [protocol](CURRENT-ROUTE-CENSUS-01/protocol.json). The census records the SHA-256 of each seed and each anchor.
**Tool versions:** CPython 3.12.14 and Git 2.56.1 on Linux x86-64.
**Expected output:** Exit 0 and byte equality with the archived census at both hash seeds.

```mermaid
flowchart LR
    S[40 exact POB cases] --> H[Replay 13 historical ordinary anchors]
    S --> L[Check 11 late published ordinary anchors]
    S --> N[Classify 1 detached-local and 14 finite or related cases]
    S --> C[Check 1 later candidate by separate content pins]
    H --> P[24 anchors at published pin]
    L --> P
    P --> J[25 anchors with candidate]
    C --> J
```

The join checks case revisions and hashes against the published tree and reproduces the frozen index byte for byte. It reads decisive outcomes directly from each additional receipt schema and checks the resulting count and scope. This is a fresh audit of archived files. Prior solver, compiler, native and storage executions were not relaunched. The measurements are categorical and a timing chart would add no information.

## Results and evidence classification

| Classification at the publication pin | Count | Exact POB suffixes |
| --- | ---: | --- |
| Published ordinary anchor | 24 | 006–010, 012–019, 021, 023–026, 028, 030, 036–039 |
| Exact detached-local experiment | 1 | 033 |
| Finite or related evidence only in this audit | 14 | 001–005, 011, 020, 022, 027, 029, 031, 032, 034, 035 |
| Exact POB-040 supplement counted separately | 1 | 040 |

Thirteen anchors retain their [historical individual scopes](CASE-ROUTE-INDEX.md#exact-ordinary-observations-reviewed). The additional published, local and candidate evidence has these bounds.

| Case | Decisive observation | Boundary |
| --- | --- | --- |
| [POB-006](POB006-NATIVE-OWNERSHIP-CLEANUP.md) | Ordinary result was ASSUMPTIONS_RECORDED and the fixture supplied 16 cleanup observations. | O1 cleanup trace has no ordinary proof. |
| [POB-008](POB008-SEQUENTIAL-FIFO.md) | Reference verifies and the seeded wrong body has a source-confirmed witness. | Sequential scalar FIFO step and finite histories. |
| [POB-023](POB-023-BOUNDED-COUNTDOWN-TRACE.md) | Scalar reference published, strict stutter claim rejected, linked proof unsupported. | Separate native countdown observations. |
| [POB-025](POB025-GUARDED-INDEX.md) | Scalar reference published. All typed-slice routes and two additional scalar roles were unsupported. | Exact scalar index projection. |
| [POB-026](POB026-CONDITIONAL-ARITHMETIC.md) | Exact admitted and range-only routes verified. Dropped-operand and widened-public routes refused. | Two-bit addition over an I64 carrier. |
| [POB-028](POB-028-MANAGED-FRAME/README.md) | Framed reference published, frame mutation refused, overlap rejected at authoring. | Managed publication and frame for distinct roles. |
| [POB-030](POB030-QUORUM-AGREEMENT.md) | Majority and pairwise claims published. Weakened threshold and widened cases refused. | Three-voter mask arithmetic under named assumptions. |
| [POB-033](POB033-JOURNAL-RECOVERY.md) | Thirty local process-exit histories, zero maintained proof-routing cases. | Detached storage result. |
| [POB-036](POB-036-STRICT-F64.md) | Identity, round-trip and classification roles verified. Full arithmetic rejected. Twenty-one native observations. | Seven input words including signed zero. NaN payload identity remains open. |
| [POB-037](POB-037-COMMIT-MARKER.md) | Scalar marker projection verified and stronger mutation refused. Fifty-four native values and 18 SQLite reopens. | The scalar route supplies no proof of SQLite durability. |
| [POB-038](POB-038-INERT-GENERATION.md) | Reference admitted and two controls refused. The finite ABI experiment supplied 144 values. | Inert numeric handles without runtime lifetime or ownership authority. |
| [POB-039](POB-039-FINITE-JOINT-DISTRIBUTION.md) | Truthful source tables published and two incompatible tables refused. | Joint law and success mass checked separately on a finite domain. |
| [POB-040](POB-040-LOGICAL-WORK.md) | Scalar cost projection published and stronger claim refused. An assumed foreign observer supplied 72 scanner ABI values. | Separate scalar summary and bounded instrumentation. Whole-loop or physical cost is open. |

### Negative results, rejected options and UNKNOWN

Some seeds without an exact ordinary anchor have nearby artifacts, abstract checks or exact local results. The complement is relative to the selected revision and report scope. A qualifying ordinary receipt outside these audited inputs would change the classification. This audit does not independently validate the calculus, rerun the historical proof checkers or establish continued applicability after a Toolchain change.

## Limitations and decision boundary

| Missing group | Published baseline | With POB-040 | POB suffixes |
| --- | ---: | ---: | --- |
| Aggregate traversal and structural order | 5 | 5 | 001–005 |
| Concurrency and temporal behavior | 4 | 4 | 020, 031, 032, 035 |
| Conditional algebra and local resources | 3 | 2 | 027, 029, 040 |
| Staged persistence | 1 | 1 | 033 |
| Security-related observation and authority | 3 | 3 | 011, 022, 034 |

The protocol uses the security-related group for accounting only. For the largest eligible group, start with [POB-001](cases/POB-001.json). Compare the ordinary typed sequence request with independent mathematical sums for all 40 lists of length zero through three over {-1, 0, 1} and preserve the drop-last control. Capture which obligations reach the backend and which gate permits or refuses publication. If a scalar projection verifies and the typed route is unsupported, archive both and keep typed traversal open. A confirmed sequence route can guide separate POB-002 first-match ordering, POB-003 sorted permutation, POB-004 reversal frame, and POB-005 tree-order experiments. This ranking uses the count of exact missing cases. It does not estimate effort.

A fresh proof experiment needs exact source, generated obligations, backend inputs and admission correspondence under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and, for native solver evidence, [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Reproduction and traceability

Run from the repository root with the published pin and [historical route index inputs](CASE-ROUTE-INDEX.md#reproduce) available. POB-040's original producer commit is 32123db4c09c543eb70807d9beea0a6db70d97cb. If that object is unavailable, the runner accepts the two exact POB-040 files from the checkout after verifying their preregistered byte hashes.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/CURRENT-ROUTE-CENSUS-01
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" > "/tmp/llmlang-pob-census-$seed.json"
  cmp "$study/census.json" "/tmp/llmlang-pob-census-$seed.json"
done
```

Both seeds produced byte-identical output. The independent audit recomputes the IDs, statuses, counts and ranking from archived inputs. The diagram and tables were checked against the JSON. Hosted Mermaid rendering and independent human peer review were not performed. The [Stage 1 registry](../../research-management/registry/stage-1.json) retains the open criterion.
