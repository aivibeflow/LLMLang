# Proof Obligation Benchmark — revalidation of eight residual obligations

**Registry study ID:** contract-corpus-routing · c3

**Research item:** C3-RESIDUAL-REVIEW-01

**Status:** Completed for the five new scope reviews. The corpus criterion remains open.

**Decision status:** Exploratory

**Baseline:** dcfbc6680f71f4a2845737456602857d93d42d26, with five separately byte-pinned evidence patches

**Evidence type:** Executable archival verification of exact source, scope, ordinary role and native records

**Updated:** 2026-12-20

## Problem and hypotheses

The [cumulative audit](C3-OBLIGATION-AUDIT.md) found 56 original obligations across 40 cases. Eight lacked an exact ordinary comparison. Subsequent research supplied a new report for each of the five affected cases. This review asks which original obligations those reports satisfy and which still lack an emitted proof role for the specified observation.

Five of the eight rows change disposition. POB-023 O1, POB-039 O2 and both POB-040 obligations now have exact finite comparisons. POB-039 O1 has a conditional comparison through the verified joint gate and an independently checked equivalence. POB-006 O1 gains a required ordinary process test. POB-025 O1 and O2 retain exact ordinary refusal records for the requested typed source. These three rows still lack the required generated formal comparisons and c3 remains open.

## Formal model and assumptions

The expected obligations and dependency IDs are read from the original seed files and checked against every earlier audit row. The considered evidence types remain distinct. A finite source representation can cover an original obligation if it preserves every original admitted input, observation and named premise and its actual required route is compared. An ordinary process-case result executes an authored expected trace for an exact artifact. An ordinary formal obligation establishes a separate claim about the source model. A neighboring supported source supplies evidence for its own predicate.

```mermaid
flowchart LR
    R["8 residual obligations at the previous census"] --> N["Check exact sources, rules, roles and recorded executions"]
    N --> F["4 now have exact finite ordinary comparisons"]
    N --> C["1 now has a conditional comparison"]
    N --> G["3 still lack matching generated ordinary obligations"]
    G --> O["Keep the Stage 1 criterion open"]
```

The counts refer to individual original obligations. The distinctions between actual loop translation and a finite source alternative remain visible below.

## Prior art and alternatives

The [first case census](CURRENT-ROUTE-CENSUS.md) counts any scoped ordinary anchor. The [cumulative obligation audit](C3-OBLIGATION-AUDIT.md) retains the exact per-obligation boundaries. This review updates only the eight earlier projections. Counting expanded fixture coverage, a refused commit or a successful mandatory process test as if each supplied the missing formal condition would conflate the admitted evidence types. Requiring a general theorem for all while loops would extend the fixed original countdown and count scopes.

## Experiments and method

**Fixture:** [Preregistered protocol](C3-RESIDUAL-REVIEW-01/protocol.json), [exact producer member identities](C3-RESIDUAL-REVIEW-01/sources.json), [standalone reviewer](C3-RESIDUAL-REVIEW-01/check.py) and [replayed ledger](C3-RESIDUAL-REVIEW-01/audit.json).

**Tool versions:** CPython 3.12.14 and Git 2.56.1 on Linux x86-64.

**Expected output:** Exit zero and byte-identical audit records at Python hash seeds 37 and 91.

The reviewer replays the cumulative audit before checking each unchanged case digest and every obligation dependency. The selected evidence files were checked against the exact candidate patch hashes and independently pinned by SHA-256 and Git blob ID. A future checkout with equivalent published files can provide those bytes if the original staged object is unavailable. The reviewer recomputes cleanup ordering and completeness, decodes the complete countdown and compares both native builds, checks direct typed refusal roles, reconstructs the finite joint distribution, and matches each scanner C adapter to the proved implementation and observed result. The earlier fixture executions and solver runs were not repeated here.

### Checks before reclassification

The reviewer requires the five cases named in the protocol, a reader
and complete evidence for each case, and the same eight obligation IDs
as the earlier audit. It rejects missing or extra cases and missing
input roles before assigning any new status. All five readers must
return a result.

For POB-006, the reviewer constructs the expected sequence from the
ownership stack for each of eight inputs under each of three body and
claim combinations. It compares the complete event sequence with the
ledger, including reverse-order releases, the inner marker, any single
deferred close and the outer marker. It also compares the raw observed
and claimed output bytes, descriptor masks and verdicts. A permutation
or a duplicate release can leave a set of released IDs unchanged.
Both must fail this review.

## Completion criteria and observations

| Original row | Revalidated disposition | Exact supporting result and unresolved scope |
| --- | --- | --- |
| POB-006 O1 | Remains projection only for the generated formal comparison | The ordinary process gate passes all eight reference rows and refuses the strict deferred claim on exactly three nonempty failures. The observer and independent audit verify exactly-once ordered close at the selected inner boundary. Deferred resources are still closed by the outer boundary. Formal status remains ASSUMPTIONS_RECORDED for the foreign observer and no symbolic cleanup trace obligation is generated. [Ordered process evidence](POB006-ORDERED-PROCESS.md) |
| POB-023 O1 | Exact finite ordinary comparison | All six starts use the actual linked step contract. The emitted body, public refinement and call compatibility verify for the expanded monitor. The ordinary result and native traces agree on every start and each ordered decrement. The same stutter subject fails the strict trace contract. The earlier actual while body still produces UNSUPPORTED for its body and linked precondition. [Linked countdown evidence](POB-023-LINKED-COUNTDOWN.md) |
| POB-025 O1 | Remains projection only | The direct typed requests reach ordinary UNSUPPORTED and emit zero solver assertions. Native and guarded wrong-slot observations verify the distinct bound question. The supported first-match scan uses its own sequence contract, with an independent in-bounds shifted-address control. It supplies no emitted ordinary proposition for the admitted direct typed input. [Typed witness evidence](POB-025-TYPED-INDEX-WITNESSES.md) |
| POB-025 O2 | Remains projection only | The submitted direct rule names both the requested slot and its loaded byte, but the required ordinary gate refuses it. The varied carrier distinguishes 21 equal bytes loaded at the wrong address per mode. The first-match neighbor returns a cursor under a scan predicate and does not establish the direct lookup result. [Typed witness evidence](POB-025-TYPED-INDEX-WITNESSES.md) |
| POB-039 O1 | Conditional comparison | The verified whole-roster admission uses four distinct labels over four equally weighted places. Independent exact joint and marginal recomputation proves that this guard selects precisely the 24 independent balanced rosters out of 256 and excludes the 12 balanced correlated rosters. The claim depends on equal weights and the exact finite representation. The range-only histogram and marginal-only claims do not independently prove uniformity. [Ordinary joint-law evidence](POB-039-ORDINARY-JOINT-GATE.md) |
| POB-039 O2 | Exact finite ordinary comparison | Verified ordinary body, public refinement and linked helpers establish result three when the same joint gate admits and −1 otherwise. The admitted first-only mutation returns two and its stronger required claim is refused. Native emitted behavior and independent counting agree for all 256 rosters. [Ordinary joint-law evidence](POB-039-ORDINARY-JOINT-GATE.md) |
| POB-040 O1 | Exact finite ordinary comparison | Both verified finite scanner bodies implement guarded stage progression on all 18 admitted inputs. Generated Rust binds each executed export to the same selected implementation. Omission is rejected and fails 15 inputs. The pure while request refuses during authoring. [Same-source scanner evidence](POB-040-SOURCE-SCANNER.md) |
| POB-040 O2 | Exact finite ordinary comparison | The same executable source proves the exact count interval and logical budget together. The complete rescan fails O2 on seven inputs and publishes with its truthful count-only claim. The scanner with the assumed foreign event observer remains a separate scope. [Same-source scanner evidence](POB-040-SOURCE-SCANNER.md) |

| Classification across the unchanged 56 obligations | Prior audit with separate POB-034 supplement | After these five reviews |
| --- | ---: | ---: |
| Exact finite ordinary comparison | 34 | 38 |
| Conditional comparison | 14 | 15 |
| Strict projection with an open exact obligation | 8 | 3 |

The resulting 53 exact or conditional comparisons span all obligations of 38 distinct cases. The table communicates categorical evidence and its denominators without a timing chart.

## Limitations and decision boundary

[Criterion c3](../../research-management/registry/stage-1.json) calls for ordinary generated obligations and selected backend routes compared with independent expectations. The remaining technical checks are a source-derived O1 cleanup trace obligation connected to the same ordinary Drop subject, and both direct typed POB-025 obligations connected to the same actual indexed-read source. The exact process check and the direct unsupported result remain useful evidence. Neither supplies those missing formal roles. No general backend, native machine theorem, independent certificate or unrestricted loop proof is required by the original finite comparison. No policy or architecture change is proposed. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) · [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)

## Reproduction and traceability

Run the [regression tests](../../../tools/test_research_residual_review.py)
from the repository root without Git history or external tools.

```sh
python3 -B -m unittest discover -s tools -p 'test_research_residual_review.py'
```

The full historical replay requires the audit baseline and the five
selected reports and receipts by pinned blob or exact checkout bytes.
Use Python with assertions enabled.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/C3-RESIDUAL-REVIEW-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" > "$out/$seed.json" || exit 1
  cmp "$study/audit.json" "$out/$seed.json" || exit 1
done
```

The two seeds reproduced the inherited audit and all recategorized rows. The diagram was checked against the exact counts. Hosted Mermaid rendering and independent human peer review were outside this archival check.
