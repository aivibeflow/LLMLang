# RT-00 — Independent reconstruction of five Dafny transfer result streams

[PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules) asks whether material claims can be verified at their recorded scope. The [Dafny transfer comparison](../../formal-verification/RT-07/RT-07-DAFNY-NATIVE-TRANSFER.md) reports the native observations and their relationship to checked Dafny and Lean obligations. An [earlier audit](RT-00-NATIVE-COMPARATIVE-CLAIMS.md) independently recomputed the P03–P05 denominators and selected fault counts. This audit goes further for these five fixtures. It computes every result-bearing row of their ordered digests from separate finite-domain models and checks complete projections, including the recorded first counterexamples.

## Evidence and independence

The [checker](DAFNY-ABI-ORACLE-AUDIT-01/check.py) reads five native receipts and the source files they name from `16aa9067541d375550ce22b642ab6715c8207c6d`. It verifies their source digests without importing the original algorithms or their test runners. It reconstructs the declared finite input domains in the original serialization order. Reproducing that order is required because each digest commits to a single stream of bytes. The pinned native receipts supply the observed digests and comparison baselines. The reconstructed streams supply independent expected values, which are compared to both recorded optimization profiles. For P02, the audit also verifies the input corpus digest. For P05, it verifies the ordered serialized arena input digest.

~~~mermaid
flowchart LR
    S["Pinned sources, declared finite domains and native receipts"] --> V["Check receipt source identities"]
    S --> I["Generate ordered inputs independently"]
    I --> F["Evaluate slices, counts, edges and tree words"]
    F --> D["Construct complete ordered result digests and failure projections"]
    V --> C["Compare with both archived optimization profiles"]
    D --> C
    C --> R["Record the matching scope and remaining claims"]
~~~

The diagram follows the two arms of the audit. Source digests bind the receipts to a publication, while a second implementation reconstructs the expected observations. A fresh Toolchain execution answers a different question, namely whether a new execution of the pinned tools emits the same results. The original reports give those replay commands. The audit also tracks bounded controls already present in the archived runs. It does not reconstruct timing or infer pointer accesses from a successful empty call.

## Results

| Fixture | Alternate reconstruction | Enumerated result rows across variants and both profiles |
| --- | --- | ---: |
| P01 snapshot copy | Construct immutable target and scratch slices, preserving the padding byte outside the logical view when appropriate. Recompute the entire outcome stream and distinguish destination, frame and padding effects. | 3,540 |
| P02 binary search | Generate sorted arrays from multiplicity vectors and simulate the exact selected index with recursive relative slices. Check hit and miss validity with direct membership. Reconstruct all result-bearing rows for the reference and early discard. | 46,808 |
| P03 selection sort | Generate small arrays by base-3 expansion and advance each unprocessed suffix by selecting the least value and its leftmost position. Verify the frame, prefix order, prefix and suffix separation, and exact multiplicity using a frequency map. | 317,824 |
| P04 link update | Generate partial injective maps by choosing active sources and distinct ordered targets. Compare outgoing and incoming edge sets and enumerate exact changes to the cell frame. | 80,388 |
| P05 tree count | Generate ordered postfix words and use an iterative stack fold to construct physical postorder input, count nodes and derive the mutant result from the left-spine depth. | 16,488 |
| **Total** | **Eleven result-bearing subject variants.** | **465,048** |

All recomputed digests, failure counts and first-witness projections match their archival values. A different digest, a missing or duplicated vector, a different selected index, or an inconsistent first counterexample would fail the corresponding check. The independent algorithms share the public domain and serialization description, which remain assumptions of the comparison. Digest agreement checks the recorded streams, not an exhaustive source-to-machine theorem. The separate directional P01 overlap corpus is outside this audit. P01 null-empty controls and two P02 stall timeouts retain their archived dispositions and are excluded from the enumerated result count. The audit evaluates no fresh timeout, memory access trace, pointer provenance or model-assisted authorship.

For LLMLang, this supports comparing backends against exact declared observations rather than only aggregate success counts. In particular, P03's multiplicity and P04's frame require separate evidence even when ordering or reciprocity holds. The [prior subject cross-check](../../formal-verification/RT-07/RT-07-DAFNY-NATIVE-TRANSFER.md#cross-check-of-exact-source-interpretations) supplies the separate correspondence and conditionality evidence for these source families. All plan-wide material claims and independent human review remain open.

## Reproduce

Use Git 2.56.1 and CPython 3.12.14. The [machine receipt](DAFNY-ABI-ORACLE-AUDIT-01/evidence.json) records the actual corpus sizes, exact input files, ordered result digests and the matched fault projections. Python hash seeds 37 and 91 produce byte-identical audits. The counts are finite exhaustive counts for the stated domains. The table is sufficient for comparing their sizes and adds no new measured time series. The workflow diagram was inspected against the checker. Hosted rendering remains unchecked.

~~~sh
fixture=research/research-management/RT-00/DAFNY-ABI-ORACLE-AUDIT-01
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > dafny-abi-audit.json
cmp "$fixture/evidence.json" dafny-abi-audit.json
~~~
