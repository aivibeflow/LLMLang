# Enumerating the normalized language specification space

**Registry study ID** `synthesis-specification-space` · **Experiment** MATRIX-SPACE-01 · **Updated** 2026-12-25
**Outcome** Complete for the registered enumeration. Compatibility outside the finite screen remains unresolved. No selection or change to the draft.
**Baseline** #1098 at `5a2c4f882d21ec1762543102c81a3f91a9ff2870`. The matrix, map and synthesis register also agree at `f25b80b649f1b15fb717574890eefde24e694e25`.

## Question and result

Can a reviewer recover a complete choice vector, including hybrid proposals, and explain every exclusion without generating a file per candidate? Yes. The [product](MATRIX-SPACE-01/raw.json) has **59 rows, 237 elementary options, 62 set-valued axes and 50 additional mode axes**. The [audit](MATRIX-SPACE-01/summary.json) counts roughly 9.91 × 10⁸⁵ labelled coordinates. About 2.86 × 10⁸¹ survive the stated predicates. These counts depend on the chosen labels and bounds. Even a survivor can contain incompatible requirements outside the predicates.

- **c1** retains the [576 combinations and eight scenarios](INTEGRATED-SOURCE-PUBLICATION-CANDIDATES-2026-11-25.md). No fresh execution of that workflow.
- **c2** “Extend enumeration to the remaining language vectors. Document constraints, sampling or equivalence classes and preserve reasons for excluding each family of combinations.” The independent roster, coordinate and multiplicity checks below pass. A missing vector, unexplained exclusion or disagreement would keep this test open.

### What counts as a choice

The universe is [option matrix §3](../RESEARCH-OPTION-MATRIX-01.md#3-normalized-decisions) at the baseline. Each raw `rows` entry stores the original line number, decision and verbatim row including evidence and open questions. Paths inside those strings resolve relative to that matrix. The `pins` dictionary binds source paths to baseline Git blobs. The prior [r6 census](RESIDUAL-LANGUAGE-VECTORS-01/evidence.json) joins by exact title. In matrix order its 27 residuals are rows **4, 5, 12, 13, 15, 17–19, 21, 23–24, 26–30, 32, 35–37, 40, 43–46, 52–53**. They include the construction row subsequently tested by [r7](CONSTRUCTION-PUBLICATION-SPECIFICATION.md#matched-outcomes) and the capture slice of [typed settlement](RESIDUAL-LANGUAGE-VECTORS.md#typed-capture-cleanup-effects-and-terminal-settlement). The other 32 rows enter on the same terms. No historical group is subtracted as solved.

Row number scopes repeated initials. For example `14.N` describes arithmetic and `9.N` describes absence. Each domain contains all nonempty subsets in source order. A language must address each decision. A multi-selection preserves a proposed combination for review even when precedence or scoping has yet to be defined. Row 6 uses T/P/D/F/M/E. Rows 34, 35 and 55 use one-based sentence numbers. Generics and inference are separate, as are async declaration, await spelling and context. The [protocol](MATRIX-SPACE-01/protocol.json) lists every additional mode by row. Each mode takes exactly one value. For example grouping and suffixes can coexist at `15.NL=BE`, while sign and contextual typing vary independently. A dormant mode still contributes labelled coordinates.

This is exhaustive over those domains. The modes are deliberately representative where prose has no closed alphabet. For example byte and scalar regex behavior do not resolve grapheme handling, two atomic orders do not exhaust ADR-052, and one cancellation boundary does not model a scheduler. Details with identical named choices and mode values share one projection. No equivalence of implementations, traces, or costs follows. The [feature audit](FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md#method-and-result) tracks requirements and interactions separately. Its feature list and the [dependency map](../RESEARCH-DEPENDENCY-MAP.md) are review obligations, not additional section 3 option codes.

### Recovering any candidate

Take one value from each `domains` entry. For each protocol factor, read the values in its declared order and look up that prefix in the corresponding raw table. The final field gives the local outcome. Keep the union of reasons. The 89 free axes have no registered restriction. Equivalently, pick one row from each of 12 tables and one value per free axis. The axis sets are disjoint and cover the domain, so this construction is invertible. The tables store 1,095 local rows. For fixed local choices the multiplicity is the product of free domain sizes. This factorization assumes only that the **screen** uses the specified inputs.

For a concrete full coordinate take the first value of every domain, then set `38.cancel=settled`. All predicates survive. Change `34.live` to `external` and the proof-required route conflicts. Changing `34.choice` to `2` permits busy recovery under the owner-return assumption. Independently change `39.inline` to `unknown` to withhold that coordinate. This is a lookup example only.

## Exclusions and unresolved cases

Every other local cell survives its particular check. A conflict excludes under the stated common subject. An ADR mismatch excludes only from the indicated accepted profile. Either takes precedence over withholding, with overlapping reasons retained. Unknown alone withholds. The exact counts array gives total, excluded, withheld only and surviving, in that order. The overlap table partitions all eight combinations of reason categories.

| Factor and scope | Reason and number of local cells | Basis and relaxation |
| --- | --- | --- |
| Core and type/effect model | 101 unknown refinement | Only the four singleton pairings in [§4](../RESEARCH-OPTION-MATRIX-01.md#4-integrated-candidate-vectors) have a named correspondence here, including handlers for D/A. Other combinations need preservation of observations under DEP-004. |
| File grammar | 60 await conflicts, 56 prelude conflicts | Rows 12 and 40. Top-level await requires executable forms in this file. SF-A admits only declarations after imports. Separate script mode could remove either contradiction. |
| Termination | 16 divergence conflicts | Row 6 and [I05](FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md#conflicts-restrictions-and-compatible-paths). An unrestricted divergent program violates a mandatory total default in the same fragment. Explicit partial regions change the premise. |
| Generic call | 1 ADR mismatch | [ADR-046](../../../draft/adr/046-generic-user-functions.md) requires explicit user-function type arguments. Inference elsewhere is separate. See [r6 RESOLVE](RESIDUAL-LANGUAGE-VECTORS.md#exact-finite-constraints-and-results). |
| Refutable pattern | 28 debt conflicts | Row 32 with partial affine acquisition and a branch, exit or flow failure path. Losing the obligation violates the model. Preserve or discharge it under [ADR-065](../../../draft/adr/065-affine-resource-contracts.md). |
| Close and proof | 480 unresolved hybrid routes, 12 live conflicts, 6 pending conflicts, 18 unknown live sets, 2 stale snapshots | [§5.1 scenarios 120–125](../RESEARCH-OPTION-MATRIX-01.md#51-compatibility-of-ownership-close-and-dependency-proof). Resolve hybrid dispatch first. Otherwise a known external dependent contradicts required emptiness or immediate destruction on deferred success. Unknown liveness withholds those claims. For the empty proof case a stale runtime observation still lacks authority. Busy returns the live owner on refusal. Logical deferred success permits pending destruction. |
| Capture | 1 ADR mismatch | [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md#transfer-sharing-pinning-and-suspension) requires Sync for shared cross-thread transfer. The loan is assumed live. |
| Terminal outcome | 1 ADR mismatch | [ADR-053](../../../draft/adr/053-threads-coroutines-and-local-storage.md#wakeup-cancellation-and-terminal-publication) requires pending cleanup to settle before terminal publication. A provisional event remains possible. |
| Inline effects | 2 ADR mismatches, 3 unknown bounds | [ADR-070](../../../draft/adr/070-scheduling-effect-contracts.md#classification-in-the-llmlang-execution-model) excludes inline blocking for either coroutine. Unknown provider effects withhold even on an OS thread. See [typed settlement](RESIDUAL-LANGUAGE-VECTORS.md#exhaustive-results-and-counterexamples). |
| Writable variance | 1 write conflict | Row 45. Widen a writable Dog cell to Animal, store a non-Dog and read through the original view. Invariance or an effective write guard avoids that counterexample. |
| Fatal exit | 4 abort conflicts | Row 26. Immediate abort with outstanding cleanup and guaranteed unwinding on the same exit require opposite traces. Distinct profiles could support both. |
| Construction | 7 unknown guards | [r7 matched outcomes](CONSTRUCTION-PUBLICATION-SPECIFICATION.md#matched-outcomes) separate shape and domain. Without IN-D supply a separate guard for validated publication. Including IN-D assumes its guard runs. |

The [schedule](SCHEDULE-SPECIFICATION-SPACE.md), [archive](ARCHIVE-REUSE-SPECIFICATION.md), [provider](OWNED-PROVIDER-SPECIFICATION-SPACE.md) and [wire](VERSIONED-OWNED-WIRE-SPECIFICATION.md) studies retain their particular observation, reuse, provider and evolution conditions. No predicate grants those results to a new subject. In particular, equal scalar outputs cannot establish full ordered observations, archive identity cannot establish authority, and a provider status alone cannot settle a foreign owner. The matrix alternatives are research proposals. The four ADR checks here are partial filters, not a conformance review of every accepted decision.

## Reproduction and independent review

Published and read back protocol `18dbf3bbec915ca4c0c91b6f1bb51053ca40d22b`, then both programs at `34d961a271c30b5892abec42106e4dc90eee498c`, before observation. The first seed 37 run from the study subdirectory omitted ADR paths in Git tree listing. The audit stopped at pin-set equality (line 119), with no summary. The [failed output](MATRIX-SPACE-01/failed-cwd.json.gz) is retained. Running at repository root fixed path resolution without changing protocol or code. Evidence was published and verified at `55b7cacb0a6b008f4f1dbcb9f6c074ee38b606c0` before this verdict.

In a clean full-history checkout at that evidence revision or this report, from repository root, Bash, Git 2.56.1, Linux x86_64, CPython 3.12.14 and GNU coreutils:

```bash
set -eu
d=research/research-management/planning-and-synthesis/MATRIX-SPACE-01
out=$(mktemp -d)
for seed in 37 91; do
  export PYTHONHASHSEED=$seed
  timeout 60 python3 -B "$d/enumerate.py" > "$out/raw.json"
  cmp "$out/raw.json" "$d/raw.json"
  timeout 60 python3 -B "$d/audit.py" "$out/raw.json" > "$out/summary.json"
  cmp "$out/summary.json" "$d/summary.json"
  echo "$seed OK"
done
```

Output was `37 OK` and `91 OK`, exit 0. No paid calls, participants, selection or held-out trials. [Enumeration](MATRIX-SPACE-01/enumerate.py) extracts matrix tags and iterates combinations. The [independent checker](MATRIX-SPACE-01/audit.py) starts with the prior census and handwritten codes, matches literal tokens and sentence counts, constructs bit subsets and checks every row by mixed-radix division. It convolves reason categories instead of multiplying retained sizes. Omission, duplication, stale revision, wrong subject, flipped decision, lost inference axis, wrong source blob and incorrect total all failed as required. Shared inputs include the modes, factor membership, source text and model assumptions. Agreement cannot validate their external adequacy.

Quality review for the enumeration only. Q1 passes on exact source rows and pins. Q2 passes on public finite domains and executable factors. Q3 passes with counts classified as model results, assumptions stated per screen and accepted decisions identified separately. Q4 passes on eight rejected mutations and the retained failed run. Q5 passes because no profile is selected or certified.

The next compatibility test should bind a parsed generic factory to the same explicit type, literal interpretation, owner, failure cleanup and terminal receipt across execution and publication. Include a shadowing import, invalid domain and late cancellation. Compare complete traces and retain unsupported paths under DEP-004, 007, 018 and 019. Ranking, implementation feasibility and wider semantic compatibility remain separate questions.

```research-verdict
{
  "study": "synthesis-specification-space",
  "criterion": "c2",
  "protocol": {"commit": "18dbf3bbec915ca4c0c91b6f1bb51053ca40d22b", "path": "research/research-management/planning-and-synthesis/MATRIX-SPACE-01/protocol.json"},
  "observations": ["research/research-management/planning-and-synthesis/MATRIX-SPACE-01/raw.json"],
  "independent_check": "research/research-management/planning-and-synthesis/MATRIX-SPACE-01/audit.py",
  "outcome": "All 59 normalized rows including 27 prior residuals are enumerated with recoverable exclusions over 112 axes.",
  "limitations": "Finite research choices and representative modes only. Survival establishes neither complete compatibility nor production composition."
}
```
