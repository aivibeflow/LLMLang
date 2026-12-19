# Contract CNL changes across the complete finite clause grammar

- **Registry study:** `contract-clause-mutations`, criteria c3 and c4.
- **Experiment:** CONTRACT-CNL-FULL-FORM-MUTATIONS-01.
- **Baseline:** `0495df9f8a7b089585c3812fde46622930645503`.
- **Decision status:** Candidate review research under [ADR-018](../../draft/adr/018-formal-verification-backends.md).

The [prior matrix](CONTRACT-CNL-MUTATION-MATRIX.md) exhausts the 60
admitted clause forms for round trips and mutates five baseline clauses.
This study applies each relevant mutation family to every admitted
form. It also distinguishes damage to the review packet from a faithful
presentation of a different or refuted requirement.

## Preregistered scope

| Test | Observable result and falsifier |
| --- | --- |
| M1 · Whole grammar | Independently enumerate the ten predicate/argument pairs, three role and quantifier combinations and two polarities. Cross each with both presentation paths. Try insertion of every form, omission from a one- and two-clause packet, role, polarity and quantifier changes, every alternate time or state parameter, and the frame/release effect exchange. List nonapplicable axes and explicitly test rejected existential premises. A missing form, duplicate trial or admitted ill-typed shape falsifies coverage. |
| M2 · Separate semantic oracle | Build a compact cohort with every distinct truth vector realized by the earlier lookup, cleanup and progress inputs. Compute each atom separately and combine the retained representatives. Check fate of all changed packets against exact normalized IR and an independent three-state outcome reference. Report observationally equivalent changes without inferring general equivalence. |
| M3 · Source requirements and losses | Collapse all previous exact source baselines back to their independently pinned scenario verdicts. Check the relevant authored mutations and damaged presentations. Record whether rendering, parsing, exact roster, or the independent requirement oracle distinguishes the changed or incomplete result. Faithful rendering of a false contract must keep round-trip success and the independent refusal visible. |

The grammar and finite source programs come from the existing research
fixtures. This study does not extend the production contract syntax or
supply human review or general theorem approval.

## Grammar, gates and independent domain

The inventory has 60 forms. Each combines an admitted predicate and
argument, one of the three valid role and quantifier assignments, and a
polarity. For each base form, insertion pairs it with all 60 possible
additional clauses using a different ID. The singleton omission
exercises empty-packet refusal. The two-clause omission preserves an
independent frame clause and checks loss of the selected form. Role
and quantifier mutations deliberately exercise the unsupported
existential assumption. Polarity applies to every form. A state
selector change applies only to lookup. A deadline edit applies only
to opportunity and completion, and allows every other in-range tick.
The direct effect exchange compares the two argument-free predicates
for frame preservation and exact release. The other 48 forms have no
effect-exchange operand of the same shape. Inserting a new effect clause
is still exercised for every base form.

The independent oracle separately interprets arrays, traces and
ticks. Among the archived source observations there are four distinct
lookup truth vectors, two cleanup vectors and eight progress vectors.
Their product yields 64 representative combined observations. Each
component representative preserves the values of all relevant atoms.
Assumptions define an admitted subset. Universal and existential
guarantees are checked over that subset, and excluded observations
receive a separate outcome. The ordinary interpreter and this model
are checked against each other on both restored presentations.

```mermaid
flowchart LR
    A[Approved finite clause form] --> B[Mutate one field or the roster]
    B --> R[Render and parse exact typed form]
    R -->|Admitted shape| E[Compare with exact approved roster]
    R -->|Admitted shape| O[Evaluate with independent observations]
    R -->|Refused shape| F[Record syntax or typed-scope refusal]
    O --> C[Distinguish semantic change from finite agreement]
```

The exact roster comparison catches loss and alteration even if the
finite oracle cannot distinguish them. A candidate can faithfully
render an altered requirement and still admit behavior the original
requirements would refute.

## Results by mutation family

| Mutation | Trials | Reader refuses | Exact roster refuses after parse | Independent semantic difference | Includes a formerly refuted observation |
| --- | ---: | ---: | ---: | ---: | ---: |
| Insertion | 7,200 | 0 | 7,200 | 4,608 | 0 |
| Omission, empty roster | 120 | 120 | 0 | 0 | 0 |
| Omission, remaining clause | 120 | 0 | 120 | 78 | 38 |
| Role | 120 | 40 | 80 | 80 | 0 |
| Quantifier | 120 | 40 | 80 | 80 | 40 |
| Polarity | 120 | 0 | 120 | 80 | 40 |
| State selector | 24 | 0 | 24 | 16 | 4 |
| Deadline | 144 | 0 | 144 | 96 | 24 |
| Frame or release effect | 24 | 0 | 24 | 16 | 8 |
| **Total** | **7,992** | **200** | **7,792** | **4,974** | **154** |

Both presentations give the same counts. The 200 typed refusals also
fail the renderer. All 7,792 parseable changes restore their own
supplied typed rows. Of those changes, 2,818 produce identical verdicts
on the admitted finite observations. This includes equivalent added
clauses and cases where the observed values fail to distinguish
different scopes. The [ledger](CONTRACT-CNL-FULL-FORM-MUTATIONS-01/evidence.json)
records every altered row, rendering and approved digest, all gate
verdicts and the index of the first distinguishing observation where
present. It keeps the synthetic 64-observation combined domain separate
from the three authored source requirements.

The exact source requirements for lookup, cleanup and progress
reproduce all prior source verdicts in their own observation domains.
The prior authored mutations still yield 66 changed, faithful
presentations. The independent requirement oracle distinguishes 62 of
them. The exact roster rejects all 66. A physically omitted clause can
leave a well-formed packet in the two-clause requirements, where the
exact gate detects the loss. An empty roster, changed version or an
incomplete trace table is rejected by the reader. The report keeps the
exact observed gate for each damaged presentation in the same ledger.

## Reproduction and decision boundary

Use CPython 3.12.14 and the two pinned research readers from the named
Git revision. The [runner](CONTRACT-CNL-FULL-FORM-MUTATIONS-01/check.py)
records the input digests, enumerated form coverage and independent
observations. Hash seeds 37 and 91 gave identical ledgers.

```sh
study=research/formal-verification/CONTRACT-CNL-FULL-FORM-MUTATIONS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$ROOT" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The bounded result supports both an exact roster gate and an independent
source comparison. The tests support completeness of the stated
mutation matrix for the five admitted predicate kinds. Broader CNL
grammar, runtime contract proof, installed review authority and human
review effort remain untested here. No timings were measured. The
diagram was checked against the reader and independent observations.
Hosted rendering and separate technical review remain outstanding.
