# Proof Obligation Benchmark — cumulative obligation and route audit

**Registry study ID:** contract-corpus-routing · c3

**Research item:** C3-OBLIGATION-AUDIT-01

**Status:** Completed for the specified document and receipt set. Criterion c3 remains open.

**Decision status:** Exploratory

**Baseline:** Exact case bytes at f26265f06552d5b84cd64d3db69ffda442ce066d. Published evidence at 3db116db5686e213c15240465a4b10269ee97a28, with a separately byte-pinned POB-034 supplement.

**Evidence type:** Executable archival replay, explicit route adjudications and exact report and receipt identities

**Updated:** 2026-12-20

## Problem and hypotheses

The [Stage 1 criterion](../../research-management/registry/stage-1.json) compares generated obligations and chosen backend routes against independently specified expectations. A case can have an ordinary receipt while an individual obligation remains supported only by a projection or detached model. The earlier [census](CURRENT-ROUTE-CENSUS.md) counted case anchors at a named publication cutoff. This audit tests each expected case obligation and records whether the route is supported, conditional, unavailable or measured only in part.

At the publication cutoff, 39 of 40 cases have ordinary anchors. The separate POB-034 supplement supplies the fortieth. With that supplement, the 56 expected obligations comprise 34 exact finite comparisons, 14 conditional comparisons and eight strict projections. Thirty-five cases have a matching comparison for every listed obligation within the selected finite scope. The other five cases contain the eight still-open exact obligations.

| Evidence boundary | Ordinary case anchors | Exact finite | Conditional | Strict projection | Unmatched |
| --- | ---: | ---: | ---: | ---: | ---: |
| Published checkpoint | 39/40 | 33 | 13 | 8 | 2 |
| Same roster with the separate POB-034 supplement | 40/40 | 34 | 14 | 8 | 0 |

## Formal model and assumptions

Each row identifies an exact seed revision and one obligation ID, preserves the obligation's text and dependencies, and attaches an expected ordinary route, actual observation and specific remaining scope. An **anchor** is the exact case-specific ordinary source, required attempt and evidence file, even when the request closes inconclusively or under assumptions.

An exact finite comparison may use an I64 carrier when the encoding covers the entire declared finite domain and all obligation observables. It may also cover an explicitly stipulated abstract schedule or authority flag. A **conditional comparison** uses independently checked finite composition or stated exact proof assumptions to cover the named case. **Projection only** indicates that the expected exact ordinary relation still lacks a matching comparison. A separate proof about native behavior, typed translation, scheduling or storage remains necessary when that behavior is itself required within the stated scope.

```mermaid
flowchart LR
    A["40 exact seeds and 56 expected obligations"] --> J["Join selected source reports and machine receipts"]
    J --> F["Exact finite comparison"]
    J --> C["Conditional comparison with exact premises"]
    J --> P["Strict projection and missing exact scope"]
    J --> U["Measured route refusal"]
    U --> X["Record whether an exact supported route still exists"]
    P --> O["Keep criterion open for those obligations"]
```

The same obligation can have an exact successful scalar comparison and a measured refusal for a typed implementation. Unsupported, rejected, assumed and unknown outcomes remain attached to their actual stages. A model replay or a build with no obligations contributes no ordinary proof verdict.

## Prior art and alternatives

The [historical index](CASE-ROUTE-INDEX.md) independently binds 13 archived experiment families to exact case bytes. The [current census](CURRENT-ROUTE-CENSUS.md) extends that audit and separates previously unpublished evidence at the time. This follow-up adds per-obligation judgments. Counting labels, solver process launches, native calls or positive builds would conceal missing roles. Requiring a new general backend or machine-checked artifact for every finite fixture would ask a different question from the registered case comparison.

## Experiments and method

**Fixture:** [Protocol](C3-OBLIGATION-AUDIT-01/protocol.json), [per-obligation judgments](C3-OBLIGATION-AUDIT-01/obligations.tsv), [new evidence selectors](C3-OBLIGATION-AUDIT-01/supplements.json), [observed backend families](C3-OBLIGATION-AUDIT-01/routes.json) and [audit runner](C3-OBLIGATION-AUDIT-01/check.py).

**Tool versions:** CPython 3.12.14 and Git 2.56.1 on Linux x86-64.

**Expected output:** Exit zero and byte-identical [machine ledger](C3-OBLIGATION-AUDIT-01/audit.json) under Python hash seeds 37 and 91.

The runner first replays the previous census and requires exact byte equality. It compares every case file between the seed and evidence pins, verifies the original seed hash and revision, and requires a one-to-one match between expected and assessed obligation IDs. It records the exact report and machine receipt bytes on the published revision for each anchored case. New evidence also has declared decisive field checks on separately normalized audit files. The POB-034 supplement reads exact staged blob identities or verifies equivalent later checkout bytes against the three preregistered supplier hashes. The judgments identify each stated limit and can be reassessed against those sources. This archive audit does not rerun historical compilers, solvers, native executables or external services.

## Completion criteria and observations

| Scope | Observation | Remaining work |
| --- | --- | --- |
| Compare every expected case obligation | Exact IDs, revisions, obligations and dependency IDs all match. Every row records the intended backend or source relation and what the captured evidence establishes. | Perform the specific comparisons left open below. |
| Discriminate route refusal from proof or semantic failure | Exact authoring failures, unsupported emitted scopes, unknown reports and conditional fixture evidence retain their original effects and separate scope. | An exact local support outcome cannot fill a still-unchecked expected ordinary role. |
| Independently reconcile evidence and denominators | Both seeded audits reproduce the precise published case count, the receipt anchors and the obligation matrix. | Reassess selected classifications whenever source or available backend support changes. |

### Measured support boundaries

| Route comparison | What the measured disposition establishes | What remains |
| --- | --- | --- |
| POB-001 and POB-004 typed slices, POB-003 typed sort, POB-005 symbolic tree | Typed slice authoring refuses the exact requests. POB-003 also measures ordinary body UNSUPPORTED for the typed sort. POB-005 reaches unsupported state-contract diagnostics without a construction goal for the symbolic fields. | The exact finite scalar comparisons and POB-005 literal typed constructions are separately checked against the complete declared inputs. Generalized typed translation remains open. |
| POB-002 last match, POB-014 and POB-015 typed Option | Each exact typed unsupported role has its own recorded required decision. POB-002 skip-first instead has an actual SAT countermodel. | The verified typed first-match reference and exact tagged scalar option/division relations cover their selected finite cases. The unsupported typed candidates remain unsupported. |
| POB-022 broader provider contract | Ordinary UNKNOWN is accompanied by an unconfirmed abstract witness. The stronger required observation loses applicable provider evidence. | The exact paired reference comparison is positive. A concrete source trace counterexample under the broad scope was not observed. |
| POB-029 native owned executor and POB-032 hosted release/acquire | The former refuses the strong request during authoring. The latter reaches ordinary UNSUPPORTED because no model applies to the reachable primitives. | Exact finite scalar benchmark obligations and separate native observations are measured. There is no proof of the whole hosted subject. |
| POB-034 scoped public-tag comparison | Both exact supported O1/O2 positive roles verify. The refusal-preserving control verifies O1 and fails O2 with a confirmed source witness. | The original permissive mutation was not exercised. The comparison establishes the inert checked-tag scoped claims and preserves that remaining test boundary. |
| POB-031 lasso, POB-033 restore checkpoints, POB-035 linearization history, POB-037 commit cut | These rows have exact bounded source comparisons. Lasso completion is a finite recurrence and storage observations come from separate process fixtures. | This evidence establishes the fixed recurrence, logical checkpoints or stipulated histories. It does not establish a scheduler, persistent backend or production queue contract. |

The [per-obligation ledger](C3-OBLIGATION-AUDIT-01/audit.json) gives the exact archived sources and role expectations for all forty case IDs. These categorical decisions and denominators are conveyed with tables and the evidence-flow diagram. There is no performance measurement.

### Exact residual obligations

| Seed | Expected obligation | Existing boundary | Next exact comparison |
| --- | --- | --- | --- |
| [POB-006](POB006-NATIVE-OWNERSHIP-CLEANUP.md) | O1 exact acquisition/release ordering and multiplicity | Actual ordinary run is assumption-only for this cleanup event boundary. Finite observed cleanup witnesses supply a different evidence layer. | Check a maintained event-trace obligation for exact release multiplicity and order against the bounded authored resource workflow. |
| [POB-023](POB-023-BOUNDED-COUNTDOWN-TRACE.md) | O1 complete linked decreasing trace | Scalar step proof and exact finite traces agree. The full linked strong route is measured unsupported. | Submit a supported linked trace relation connecting start, each step, termination and transition count. |
| [POB-025](POB025-GUARDED-INDEX.md) | O1 actual index bound and O2 requested typed element | Scalar index proof and separate exact typed observations exist. The attempted strong typed reference is unsupported. | Compare a generated typed slice bound and exact element relation under the same admitted inputs. |
| [POB-039](POB-039-FINITE-JOINT-DISTRIBUTION.md) | O1 marginal mass and O2 success mass under the joint premise | Ordinary proof checks pointwise tables. Independent finite counting and Lean checks mass. No direct ordinary mass obligation was tested. | Compare the maintained route for one exact aggregated mass subject against the four-point independent law and the two controls. |
| [POB-040](POB-040-LOGICAL-WORK.md) | O1 real bounded loop completion/count and O2 per-item and whole-scan bound | Ordinary scalar summaries and separately instrumented scanner events agree. The scanner itself records an assumption-only observer boundary. | Compare a source-derived count and cost obligation for the actual bounded loop with the independently reconstructed event stream. |

## Limitations and decision boundary

This is a classification of recorded obligation comparisons, with deterministic verification of archive identities and selected machine observations. An ordinary refusal can complete the measured support question while leaving the expected route inapplicable. Detachable positive evidence remains useful when the required selected route is absent. The eight strict projections still need matching ordinary comparisons. POB-034 covers the remaining case anchor within its separate inert scope. Keep the overall criterion open. The study leaves solver trust and policy unchanged under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Reproduction and traceability

Run from the repository root with the named Git revisions and [historical census inputs](CURRENT-ROUTE-CENSUS.md#reproduction-and-traceability) available. The [POB-034 report](POB-034-PUBLIC-TAG.md), raw receipt and normalized audit are verified by exact hash if the original staged blobs are unavailable.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/C3-OBLIGATION-AUDIT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" > "$out/$seed.json" || exit 1
  cmp "$study/audit.json" "$out/$seed.json" || exit 1
done
```

The exact reruns compare archive and selected role content. The diagram and tables were checked against the classification. No hosted diagram rendering or independent human peer review was performed.
