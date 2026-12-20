# RT-00 cross-study semantic review of residual adjacency cues

**Study:** `corpus-reconciliation/c5` · **Status:** Partial · **Revision:** `153976c60f209f761da543f3a8b7e3e3760287f9` · **Protocol:** [preregistered before reading the selected reports](ADJACENCY-SEMANTIC-TRANCHE-01/protocol.json) at `e2652176b4227a4581b96e78c14feca92aaad60d`.

The [mechanical residual inventory](RT-00-RESIDUAL-ADJACENCY-BATCH.md) checked 322 relationships without asserting a semantic disposition. This tranche independently reads the exact target report or plan item for all 47 pairs whose cue comes from the predeclared synthesis or VCG source files. The [disposition ledger](ADJACENCY-SEMANTIC-TRANCHE-01/evidence.json) gives target line spans and both Git identities, records what the comparison supports and excludes, and preserves 275 remaining ordinals. No report or checker was treated as verified merely because a hyperlink was present.

```mermaid
flowchart LR
  A["322 mechanically inventoried pairs"] --> B["47 selected by preregistered source rules"]
  A --> X["275 unreviewed semantic relationships"]
  B --> C["45 stable blob pairs"]
  B --> D["2 changed targets: reread frozen and current"]
  C --> E["Classify role and record narrow scope"]
  D --> E
```

| Disposition | Count | What the relation means |
| --- | ---: | --- |
| Bounded evidence extension | 22 | The linked result adds observed or checked evidence for a stated subproblem and scope. |
| Composition or prerequisite | 9 | The linked model, fixture or artifact is a specific input, not proof of the downstream claim. |
| Roadmap or navigation | 16 | The link records a status, comparison candidate or adjacent topic. It does not make that result evidence for other statements in the same block. |

Two rows had changed target blobs and required direct rereads. For **22**, the plan's VCG-03 row moved from line 327 to line 420 without changing its text; the scoped initial scalar generation remains distinct from production integration. For **378**, the current T33 report adds an archival replay note identifying different current input file hashes. The pinned graph-transition experiment stays separate from observed production cancellation acknowledgement and from a theorem about fairness or runtime behavior.

The review further separates SMT process recovery from independent proof checking, fixed-context parity from reusable evidence, and syntax/shape controls from semantic correctness. For example the incremental SMT follow-up covers the same seven persistent and fresh queries per solver; the corresponding UNSAT flags are observations, not discharged theorems. The finite provider scenario retains six fuel-limited unknowns among 42 observations. A scoped RV64 emulator study demonstrates no kernel correctness or physical verification.

The eight-stage research register, accepted decisions, held-out evaluations and broader technical profiles are unchanged. This is a source-bound semantic audit, not a rerun. Criterion c5 stays open for 275 remaining relationships and external, translation and upstream gaps. Criterion c3/c4 claims across the rest of the corpus were not closed. Reviewers can reproduce the selection using the exact prior ledger and compare each listed source and target range at the recorded Git revisions; no runtime or timing claims changed, so there is no measurement chart.
