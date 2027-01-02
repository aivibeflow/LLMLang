# RT-33 necessary guards for admission of an exact DIMACS and LRAT pair

- **Experiment:** LRAT-DIMACS-GUARD-LEMMA-01
- **Registry study:** `smt-07-12-proof-checker`, criterion c3.
- **Baseline:** `9048fc90632ccc58660bcb3f3eebf4dd26ed01c6`.
- **Decision status:** Research under [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

The [paired boundary study](RT-33-LRAT-RESOURCE-BOUNDARIES.md) measures
how the existing text prototype handles three valid refutations exactly
at and immediately above profile limits. A later proof of correspondence
needs exact propositions about every input admitted by that wrapper. This
study asks which of the implemented textual and structural guards follow
directly from wrapper acceptance for arbitrary inputs.

## Preregistered criteria

| Criterion | Test and falsifier |
| --- | --- |
| G1 · Source formula bounds | Prove that every successful decode obeys the input character limit, ASCII policy, decoded clause count and declared variable bounds. The statement must refer to the actual `decode` in the pinned source, with no assumption of pre-validation. Failure to derive any guard from successful decoding falsifies that part. |
| G2 · Certificate envelope | Prove that wrapper acceptance supplies nonempty printable proof bytes within the byte ceiling, a positive leading decimal digit, the exact parser action array and the upper bound on its size. A result over a separate model or a theorem that assumes one of the claimed guards does not meet the criterion. |
| G3 · End-to-end consequence | Compose G1 and G2 with the existing semantic soundness theorem. Verify the negative control by giving the certificate wrapper an independently constructed satisfying valuation for an admitted DIMACS row shape. The composed theorem must apply to the actual wrapper without adding axioms or claiming a resource consumption bound. |

The application concerns the pinned Lean executable definition and its
Lean standard-library parser. A proof that the wrapper observes its
limits differs in scope from a proof that the parser implements an
external wire specification or a proof that a production binary refines
this implementation.

## Checked results

G1 holds over the exact `decode`. Success implies at most 1,024 text
characters, all below ASCII code point 128, a declared variable limit from
1 to 3, and at most 32 decoded clauses. The proof uses a separate
length-preservation lemma for the successful traversal of clause rows.
The header check limits the row count and the traversal preserves it.

G2 holds over the exact `verifyText` and `verifyActions`. Acceptance
implies nonempty proof bytes, at most 4,096 bytes, the implemented ASCII
predicate and a leading digit from 1 to 9. The proof also supplies the
exact parser result and certifies its bound of 64 actions. It derives
each property from acceptance through the original input checks.

G3 combines these statements with the existing soundness theorem for
the decoded source clauses. The [Lean module](LRAT-DIMACS-GUARD-LEMMA-01/Guards.lean)
proves that acceptance supplies both exact decoded values and excludes
every finite valuation that satisfies all decoded rows. A separate
theorem uses the explicit one-variable model with the first variable
true for the exact input `p cnf 1 1` followed by the positive unit clause.
It derives rejection for every proof byte sequence. The positive case
continues to be supplied independently by the [paired boundary
study](RT-33-LRAT-RESOURCE-BOUNDARIES.md), which executes valid
refutations with contradictory initial units.

```mermaid
flowchart LR
    A[Exact wrapper acceptance] --> D[Exact DIMACS decoding]
    A --> P[Exact proof parser output]
    D --> F[Formula bounds and literal rows]
    P --> R[Byte and action bounds]
    F --> U[Existing trace soundness excludes all decoded models]
    R --> U
    M[Explicit satisfying model for the one-unit control] --> N[Contradiction with claimed acceptance]
    U --> N
```

The diagram traces conclusions derived from one hypothesis about the
published prototype. The final arrow uses the same theorem as the
explicit negative control. A successful proof of these implications
can expose a guard missing from an implementation when a future change
breaks the theorem. Black-box boundary tests give a complementary check
of concrete accepted and refused input pairs.

## Reproduction and limitations

The [runner](LRAT-DIMACS-GUARD-LEMMA-01/check.py) rebuilds the five
historical dependencies from the named Git pin under Lean 4.36.0 with
warnings treated as errors. It checks the kernel's reported axiom list
for each declaration. The five audited declarations depend only on
standard Lean axioms, with no additional domain premise or
`sorryAx`. The [receipt](LRAT-DIMACS-GUARD-LEMMA-01/evidence.json)
contains the executable, theorem source and dependency digests.

```sh
study=research/formal-verification/RT-33/LRAT-DIMACS-GUARD-LEMMA-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" "$out" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

These implications apply to the exact Lean definitions. The applicable
runtime assumptions include the pinned parser implementation, Lean
evaluation and the link from evaluated text to those definitions. External
grammar equivalence, allocation and execution costs, admitted profile
completeness, and native executable refinement remain open. No time or
space measurements were taken. The diagram follows the proof statements.
Hosted rendering and separate technical review remain outstanding.
