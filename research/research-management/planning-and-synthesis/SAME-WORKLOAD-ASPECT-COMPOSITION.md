# Scope of combined aspect evidence on one parsed workload

- **Registry study:** `synthesis-aspect-coverage` · c2
- **Experiment:** `SAME-WORKLOAD-ASPECT-COMPOSITION-01`
- **Status:** Completed for four restricted profile instances. The whole-candidate criterion remains open.
- **Outcome:** Equal fixed-order typed observations coexist with different effect requirements and non-transferable profile-scoped publication evidence.
- **Baseline:** `489f4f227125481d5ae194185a82c8ef04a6b109`
- **Evidence type:** Bounded executable parser/interpreter replay, independent finite scope and trace comparisons, and an existing local experimental Git/SQLite gate
- **Updated:** 2026-12-20
- **Decision status:** No implementation or whole-language candidate selected.

## Problem and hypotheses

[PLAN §6.5](../../../PLAN.md#65-synthesis-status) asks which semantics,
types, ownership, effects and security evidence applies to each
integrated candidate on one workload. The [parsed publication comparison](PARSED-PROFILE-PUBLICATION-COMPARISON.md)
runs the exact bounded resource workload through four profiles.
The [two-order actor study](TWO-ORDER-ACTOR-PUBLICATION.md) shows
why one ordered view or the wrong actor roster cannot authorize a
different claim. This experiment holds the exact input, typed source
and provider fixed and compares authentic local packets from **different
profiles**, including cases with equal complete schedule observations.
It also measures differences in effect availability on the unchanged
workload. The [preregistration](SAME-WORKLOAD-ASPECT-COMPOSITION-01/protocol.json)
specifies falsifiers before calling either component.

A missing handler clause may be unused on one input and essential on
another. If an earlier operation has already occurred when a later
clause is refused, that refusal cannot establish rollback. A matching
artifact under one profile cannot establish that the existing local
gate would select it under another profile or after local authority
retires.

## Prior art and alternatives

The [common parsed source](../../language-design/RT-03/RT-03-PARSED-RESOURCE-PROFILES.md)
executes two requests and one cancellation with ordered effects,
nonnegative balance and an explicit disposition for both leases.
The [normalized candidate vectors](../RESEARCH-OPTION-MATRIX-01.md)
explain the four profile meanings. The
[typed caller audit](TYPED-CALLER-PUBLICATION-COMPATIBILITY.md)
qualifies its separately archived graph mutations. The
[owned-effect rollback study](OWNED-EFFECT-ROLLBACK-COMPATIBILITY.md)
uses a different byte-and-release-failure fixture and keeps C1 and
C3 outside that comparison. Neither separate workload supplies a
production correspondence or rollback result here. The
[exact-local-publication audit](PROFILE-PUBLICATION-COMPATIBILITY-AUDIT.md)
provides the implemented gate used unchanged in this experiment.

## Scope and aspect matrix

The exact RT-03 source, admitted domains, fixed order `axb`, six
declared actor orders, profile routes and supplied provider are
unchanged. All four use the same experimental type checker.
The semantic cohort is all 768 archived cases. The catalog cohort
uses the prior balanced selector, one case per combination of starting
balance, cancellation target, grant set and cleanup depth pair. The
48 selected cases cover all 16 job pairs. Local catalog authority
refers solely to the fixture's policy generation and expected current
selection. The source's grant values are part of its synthetic input.

| Candidate and scope | Semantics | Types | Ownership | Effects | Security and authority |
| --- | --- | --- | --- | --- | --- |
| C1 immutable, fixed `axb` | Exact scalar and full result on the fixed delivery | Shared parsed argument and return types, selected typed journal | Retained and released dispositions encoded in the immutable result | Ordered descriptions, using the same public projection as the other routes | Source grant guard checked and exact C1 local packet accepted. No external effects or authority derived from the descriptions. |
| C2 owner, fixed `axb` | Same fixed result under the mutable reference owner | Same parsed type rules and selected branches | Mutable outstanding-role set and exact returned dispositions | Owner produces the ordered events. No C4 clause roster is consulted. | Same source grant guard and exact C2 local selection. This does not establish native aliasing or authority. |
| C3 actor, six supplied orders | Complete views for the six explicitly supplied orders, including the common `axb` view | Same parsed source. Each admitted mailbox list yields its checked type journal. | One modeled mailbox owner and exact per-order lease settlement | Ordered events scoped to each delivered list | Same source grant guard and C3-specific local receipt. No scheduler fairness, authentic inter-actor authorization or roster enforcement follows. |
| C4 synchronous handler, fixed `axb` | Complete observation agrees when all reached clauses are available | Same parsed source. The additional run-time clause guard has a separate outcome. | Same returned lease disposition on success. At a refusal, earlier logical owner transitions may already have occurred. | Each used clause must be available before dispatch, with pre-refusal effects retained in the diagnostic observation | Same source grant guard and C4-specific local receipt. Clause availability does not establish external authorization or rollback. |

These are mutually scoped results from one shared parser and model.
The complete type system, general ownership obligations and security
model of any full candidate remain separate. No profile inherits native
safety or independent proof evidence by matching the fixed-order return.

```mermaid
flowchart LR
    P["Exact typed source and 768 cases"] --> R["Evaluate C1/C2/C4 fixed order and C3 six orders"]
    R --> O["Compare full typed views and lease dispositions"]
    R --> M["Omit one offered primitive clause at a time"]
    M --> D["Check refusal and prior dispatch prefix"]
    O --> G["Archive authentic packets for 48 shared cases"]
    G --> X["Try same-profile and crossed-profile packets"]
    G --> A["Check prior packets under retired local generation"]
```

## Completion criteria and evidence

| Criterion and observable test | Result | Remaining work |
| --- | --- | --- |
| c2 · Relate semantics, types, ownership, effects and security to exact common inputs | 6,912 scoped baseline evaluations match the independent finite oracle and exact historic typed-view digests. The four fixed-order views agree in every case. The existing mistyped role source still refuses. | Four independent maintained front ends and native runtime correspondence remain open. |
| c2 · Distinguish actual effects and ownership from configuration and observation projection | The C4 guard refuses before every unavailable reached primitive. All traces and outstanding logical owners before refusal match an independent control-flow and effect-prefix oracle. Unused omissions leave exactly the baseline result. | Physical ownership and effects, asynchronous interruption and rollback stay open. |
| c2 · Withhold claims based on a different candidate scope or authorization | The unchanged gate refuses all 576 authentic crossed-profile packets and all 192 old-generation retries. The matching cases and every failed comparison retain exact SQLite history. | No remote signature, production publication, scheduler identity or cross-profile authority has been supplied. |

## Experiments and method

**Fixture:** Exact [parsed source](../../language-design/RT-03/PARSED-RESOURCE-PROFILES-01/workload.py),
[archived typed cases](../../language-design/RT-03/PARSED-RESOURCE-PROFILES-01/evidence.json),
[controlled runner](SAME-WORKLOAD-ASPECT-COMPOSITION-01/check.py) and
[independent recomputation](SAME-WORKLOAD-ASPECT-COMPOSITION-01/compare.py).
The runner verifies Git-pinned source and related receipts, then
independently checks the re-evaluated full typed and ordered views.
The comparator derives the expected dispatch prefix from original
public inputs, branch conditions and the selected delivery. The
handler observer records actual primitives received by the owner,
owner state at refusal and preceding observable effects.
**Tool versions:** CPython 3.12.14, Git 2.56.1 and SQLite 3.53.1 on
Linux, with the existing local Git object store and SQLite WAL fixture.
**Expected output:** Byte-identical raw receipts for seeds 37 and 91
and an independently computed summary.

Each baseline result includes the final balance, ordered trace,
retained ownership, typed journal and returned settlement. For each
of the six omitted clause values, all four routes run again on the
same fixed delivery. The clause argument is specific to the handler
and is ignored by the other three route implementations. A rejected
handler evaluation is not offered to the local selection gate.
The gate instead receives authentic packets produced by the baseline
evaluation. For each common case it publishes four exact candidates,
tests all 16 ordered producer/consumer combinations, retires the
local generation and checks the four exact prior packets again.

## Results and evidence classification

The 768 cases give 4,608 C4 omission checks and 13,824 corresponding
unchanged fixed-order observations in C1, C2 and C3. A preceding
settlement or write below is an observed logical event on a
refused C4 route.

| Omitted primitive | Refused on use | Identical if unused | Refused cases with earlier write | Refused cases with earlier settlement |
| --- | ---: | ---: | ---: | ---: |
| `can_update` | 480 | 288 | 0 | 96 |
| `has_grant` | 768 | 0 | 0 | 0 |
| `is_cancelled` | 768 | 0 | 0 | 0 |
| `request_cancel` | 768 | 0 | 288 | 768 |
| `settle` | 768 | 0 | 288 | 0 |
| `update` | 372 | 396 | 0 | 84 |

The results distinguish 3,924 reached refusals and 684 unused
omissions. In particular, refusal for absent settlement occurs after a
write in 288 cases and still leaves the unsettled role outstanding in
the observed model. A claim of automatic rollback would need different
evidence.

The local gate retains 192 exact publications and refuses every
crossed-profile packet. Of the 576 refusals, 288 have exactly equal
complete schedule-to-view dictionaries across the two fixed-order
profiles in the comparison. All comparisons have an equal fixed-order
view, including pairs where one candidate independently promises six
orders. Another 192 matched repetitions are idempotent with current
authority. All 192 repeats under a retired generation return
`authority`. Reopening the catalog preserves the exact selected
objects and one history event per subject.

### Negative results and evidence withheld

The deliberately mistyped role operand is refused before interpretation.
A valid packet for a different profile fails the scope field even if
all of its typed observations agree under the same provider.
The handler omission test discriminates a never-used clause from
a reached operation refused after earlier effects. The four profiles
retain these boundaries under the supplied execution assumptions.
No separate production profile, aliasing theorem or security authority
is inferred from the local results.

## Limitations and decision boundary

A candidate instance here comprises one scoped interpreter execution
policy plus the existing exact local evidence and selection envelope.
The data does not implement or rank full language candidates. C1's
descriptions, C2's local owner, C3's supplied order list and C4's
synchronous guard remain distinct premises. An independently
revalidated new request may build its own scoped packet. The genuine
old packet alone cannot do so. Production claims would require a
maintained source-to-artifact path for the same exact workload,
verified run-time ownership and effect correspondences, and actually
enforced scheduling and authority policies.

## Draft impact and traceability

The [synthesis aspect criterion](../registry/synthesis.json) gains
matched scope controls for all four bounded profiles.
[The plan](../../../PLAN.md#65-synthesis-status) still requires wider
aspect composition under integrated candidate assumptions. The
existing candidate choices and verifier policy remain in effect.

## Reproduction and quality-gate review

Run from the repository root with pinned Git and Python. The
[raw evidence](SAME-WORKLOAD-ASPECT-COMPOSITION-01/raw.json.gz) is shared
because the two seed outputs agree byte for byte. The
[summary](SAME-WORKLOAD-ASPECT-COMPOSITION-01/summary.json) is
recomputed from both runs and the pinned original workload.

```sh
study=research/research-management/planning-and-synthesis/SAME-WORKLOAD-ASPECT-COMPOSITION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" --raw "$out/$seed.json" || exit 1
done
cmp "$out/37.json" "$out/91.json"
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" > "$out/summary.json"
cmp "$study/summary.json" "$out/summary.json"
gzip -dc "$study/raw.json.gz" | cmp "$out/37.json" -
```

Q1–Q5 checks covered exact input provenance, separate profile and
effect premises, independent replay of counts and refusal prefixes,
scope negatives and the retained decision boundary. Hosted Mermaid
rendering and separate external review were not performed.
