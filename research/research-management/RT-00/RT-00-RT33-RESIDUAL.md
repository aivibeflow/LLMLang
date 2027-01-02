# RT-00 evidence for RT-33 verification claims

Both c3 and c4 of `corpus-claim-evidence` remain **open**. This partition
adds 355 claim groups across all 173 RT-33 documents and accounts for 863
supporting files. No criteria closed or reopened. No project decision requested.

The [protocol](RT33-RESIDUAL-01/protocol.md) was pushed at
`5e12ed881fa2d4d3f64c31239ea0d3c000b0b515`. The [preceding audit](RT-00-FORMAL-CLAIMS.md)
at `4706565214c9615d8d1d65372b368296d59f7bc3` fixes the residual.
The unchanged [corpus](RT-00-CLAIM-INVENTORY.md) source is
`6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9`, RT-33 tree
`bc010663c0c799b9a303eccd1298320fdf3dbb5d`. Selection used the entire
directory without a warning filter. No prior line receipts were assigned
inside this directory.

## How to read a finding

The [authored findings](RT33-RESIDUAL-01/claims.psv) give document number,
status, one or more propositions with inclusive end lines (implicit EOF on
the last), limitation, falsifier and affected decision. Each group inherits
its document's [evidence class and interpretation](RT33-RESIDUAL-01/evidence.psv).
The [ledger](RT33-RESIDUAL-01/ledger.json) joins these by document number.
Its group IDs use document number followed by proposition ordinal.
For example, 20.1 concerns runtime closure and 20.2 qualifies the proof
and trust evidence. Read the complete source span including tables, methods,
negative cases and qualifications in context. The units group supporting
observations that bear on the same decision. They are neither individual
table cells nor an assertion that every sentence was independently tested.

Each document supplies the exact relative path under the pinned RT-33 root,
Git blob and SHA-256. Span digests use LF-joined source lines without an
added terminator. The package key identifies the producer context. Its rows
give relative path, blob, byte count, SHA-256 and first identical path if
any. Local mentions and related reports are navigation aids only. A shared
package does not support every assertion automatically. Each of the 153
packages has a report. Protocols share the corresponding result package
(1 with 13, 3 with 2, 4 with 21, 154–155 with 153, 157–158 with 156,
160 with 159, 162–163 with 161, 167 with 166, 168 with 126 and 169 with 128).
Seven documents lack a local package. They are policy and design material
(7, 9, 70, 164, 173), a blank instrument (8) and historical cache testimony
(16). The reported 36 tests in 16 receive no fresh execution credit.

| Source treatment | Documents | Groups |
|---|---:|---:|
| Archived experimental reports | 148 | 312 |
| Historical accounts | 6 | 12 |
| Plans and amendments | 15 | 22 |
| Policy and roadmap | 3 | 8 |
| Blank instrument | 1 | 1 |

Only the 24 explicitly marked `recomputed` fields receive new calculation
credit, restricted to the named subclaim. Everything else remains archived,
historical or nonexperimental as indicated. In particular the six readiness
questions in 97.1 are retrospective. The accepted status lines for ADR-082
and ADR-083 were checked at the pin. Proposed orchestrators, benchmarks,
production migrations and implementation correspondence remain separate.

## Independent calculations on retained observations

* **Search and certificates (21, 41, 74, 159, 161).** Boolean enumeration
  gives 95 SAT and 417 UNSAT on 512 two-variable conjunctions. The archived
  visit frequencies for one through five visits are 257, 99, 152, 1 and 3.
  The optimized roster and Boolean boundary share 768 formulas, joined by
  variable count and signed clause content because binary clause order
  differs. The five optimization controls bring that roster to 353 SAT and
  420 UNSAT. All three models or absences per input agree. Installed formulas
  preserve model sets through 91 learning events and 17 learned evictions.
  The zero-budget record says UNKNOWN before retry. The boundary's eight
  separate controls instead give 354 SAT and 422 UNSAT including the shared
  cases. Each seed has 1,740 correct false-clause references under the
  certificate's low-bit-first variable convention. The independent mask
  population is 6,561 inclusions in 65,536 pairs. Inclusion alone cannot
  establish ordered hint validity. All 2,656 scoped requests match cold
  and warm verdicts (2,234 SAT). Retained clauses preserve each active
  model set and 9,238 shorter prefixes stop UNKNOWN before exact retries.
  These checks do not reconstruct every derivation or establish soundness
  for unrestricted search.
* **Time (159.3).** Removing warm-up from 9,276 archived calls gives
  27,386,826 ns for DPLL, 39,559,940 for CDCL and 88,672,234 for the watched
  route. The watched total is higher on these interpreted calls. No new
  clock measurement, resampling or general performance conclusion follows.
* **Scalar proof routes (10, 20, 52, 54, 90, 117).** All 23 direct wire
  hashes match the labelled cohort. Archived sign cells cover each stated
  domain without gaps and contain both witnesses for each of 11 SAT cases.
  This checks consistency with the supplied partition, leaving derivation
  of the cells outside this calculation. The same 12 UNSAT subjects have
  48 Alethe exports. DSL has 12 invalid results and each other mode has
  ten holey and two invalid. CPC has 24 checked runtime labels with matching
  proof digests across modes per subject. The dependency records retain
  twelve kernel closures, blocked external routes and five blocked variants
  each. No proof was rebuilt and a runtime verdict cannot replace missing
  trust dependencies. The 23 scalar questions are already included in
  297 labels (275 SAT and 22 UNSAT) alongside five DIMACS, five affine,
  eight array and 256 four-bit questions.
* **Bindings and refusals (63, 83, 141).** Forty symbolic questions map
  to 31 wires. Each solver has 17 SAT and 23 UNSAT responses. All 34
  projections agree with the archived witness fields. No fresh evaluation
  of the symbolic formulas is implied. All eight array wire hashes and
  engine dispositions match the cohort. Both wrong-sort inputs fail on
  both engines, even though Z3 prints sat after its error. Crediting that
  trailing token would admit a malformed request.
* **Backend observations (13, 166).** Each seed's 44 recorded route labels
  divide into 25 verified, four partial, nine rejected, two unknown, two
  unsupported, one error and one unsupported profile. Independently
  evaluating all integers in the 36 benchmark intervals reproduces all
  first failures, including twenty false universal claims. All 216 matched
  observations preserve the distinction between Z3 SAT, a Boogie assertion
  error despite exit zero and Why3 Unknown with a sat diagnostic. None
  proves production translation correctness or support for excluded cases.

## Reuse and remaining uncertainty

The 863 paths contain 839 distinct byte strings. Byte equality saves
storage comparisons only. Ledger history joins [recent](RT-00-RECENT-VERIFICATION-CLAIMS.md),
[late](RT-00-LATE-VERIFICATION-CLAIMS.md), [external](RT-00-LATEST-EXTERNAL-VERIFICATION.md)
and SMT/X64 receipts to 13, 26, 17 and four RT-33 references respectively.
All 60 match the original revision, path and bytes across 56 distinct paths.
The earlier checks retain their original scope. For example, historical
DRAT checking without a final submission (22) and parser refusal on veriT
output (149) still limit transfer. No previous receipt was counted as a
new trial. Fresh solver, Lean, package, CI, deployment and external
availability runs were outside this review. Recheck the exact consuming
route and negative subject at a new pin before relying on those claims.

The [remaining formal partition](RT33-RESIDUAL-01/residual.jsonl) retains
the prior row schema and 66 earlier receipts intact. Of 224 documents,
191 remain wholly pending and 33 partially covered. The other corpus
directions remain as in the earlier inventory.

| Remaining scope | Documents | Outstanding lines | Supporting files |
|---|---:|---:|---:|
| RT-07 | 95 | 6,759 | 305 |
| Proof obligation benchmark | 79 | 6,840 | 835 |
| RT-32 | 40 | 2,309 | 151 |
| Root and remaining topic documents, contract CNL and schedule packages | 10 | 736 | 16 |
| Total | 224 | 16,644 | 1,307 |

## Reproduction

From the repository root with full Git history, Python 3.12.14 and Git
2.56.1 were used. Both checks read pinned objects without invoking producer
scripts. The first reconstructs the ledger and runs [controls](RT33-RESIDUAL-01/controls.py).
The second separately checks Git objects, receipt origins, source and
evidence assignments, disjoint coverage of all 12,704 reviewed lines
and the complement. It also tests 19 mutations including changed verdicts,
omitted contrary cases, swapped subjects and altered claim annotations.
It invokes the control predicates for negative tests. Mechanical validation
cannot establish that a human characterization is complete.

```sh
python3 -B research/research-management/RT-00/RT33-RESIDUAL-01/check.py
python3 -B research/research-management/RT-00/RT33-RESIDUAL-01/validate.py
```
