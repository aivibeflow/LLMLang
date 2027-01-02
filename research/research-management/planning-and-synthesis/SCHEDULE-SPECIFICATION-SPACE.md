# Candidate specification space for declared delivery and observation scope

- **Registry study:** `synthesis-specification-space`, criterion c2.
- **Experiment:** SCHEDULE-SPECIFICATION-SPACE-01.
- **Baseline:** `2c4fecc94ca989f2fc2994f4e8e3df7f38f589f0`.
- **Evidence:** Exact parsed model replay and exhaustive finite enumeration.
- **Decision status:** No candidate selected.

## Problem and test

The [owned-result specification model](INTEGRATED-SOURCE-PUBLICATION-CANDIDATES-2026-11-25.md)
enumerates 576 compatible or incompatible combinations around one
fixed source fragment. The
[parsed source-to-publication comparison](PARSED-PROFILE-PUBLICATION-COMPARISON.md)
compares four source profiles with one common envelope. It exercises a
one-order evidence packet and the complete six-order packet. It
does not enumerate the intermediate delivery scopes. Can narrowing
the delivery roster retain a complete, uniquely determined outcome?
What candidate axes can be enumerated independently of additional
runtime, target and publication evidence?

| Check | Observation | Falsifier |
| --- | --- | --- |
| Enumerate all candidate scopes and labelled evidence rosters across the four profiles. | 66 declared scopes and 4,224 scope/evidence pairs. Both exhaustive set comparison and an independent size formula give the same classifications. | Missing, duplicated or misclassified labelled roster. |
| Recheck the pinned source and exact outcomes before testing demands. | 6,912 parsed profile observations match their archived per-order digests and the independent trace checker. All 48,384 input and actor-scope pairs are classified against the three demands. | Changed result, missing order, or a grouping of different full observations as one. |
| Preserve the effect of observation projections and excluded language axes. | Every multiple-order cohort has multiple complete outcomes. The scalar diagnostic is nevertheless uniform on 30,528 of those 43,776 input/scope pairs. | Treating scalar agreement as sufficient for the complete-outcome demand or evidence for an unmeasured axis. |

## Candidate axes and evidence

The [preregistered protocol](SCHEDULE-SPECIFICATION-SPACE-01/protocol.json)
keeps pure, linear-owner and handler profiles at their one archived
fixed order. The actor profile admits each of the 63 nonempty
subsets of the six orders of the same two requests and cancellation.
Each candidate compares its exact declared roster with the 64
labelled evidence subsets including the empty packet. One complete
outcome includes the exact balance, ordered trace, branch journal
and ownership settlement. A schedule-indexed demand expects each
named outcome. The scalar diagnostic observes only final balance
and cannot serve as publication evidence. Each demand is checked
separately from whether the packet names exactly the declared set.

```mermaid
flowchart LR
    A["Four execution profiles and exact parsed inputs"] --> B["Declare one fixed order or nonempty actor subset"]
    B --> C["Compare all 64 labelled packet scopes"]
    B --> D["Rebuild complete outcomes and scalar balances"]
    C --> E["Separate exact, missing, extra and disjoint scope"]
    D --> F["Check complete, schedule-indexed and diagnostic demands"]
```

These are finite candidate classes. Equal outcomes under two
different schedules do not make their labels interchangeable for a
schedule-indexed guarantee. Treating a strict superset as sufficient
would require a separately defined supported projection and
explicit reissue for the narrower claim. This study evaluates
exact label equality under the earlier envelope assumption.

If the declared roster has size *k*, there is one exact packet, one
empty packet, (2^k-2) nonempty proper subsets and (2^{6-k}-1)
proper supersets. The other packets are incomparable. Recomputing
those counts independently matches the actual roster comparisons.

| Profile | Exact | Empty | Nonempty proper subset | Proper superset | Incomparable |
| --- | ---: | ---: | ---: | ---: | ---: |
| Actor | 63 | 63 | 602 | 602 | 2,702 |
| Each of the other three profiles | 1 | 1 | 0 | 31 | 31 |

## Observed equivalence classes

Across the actor cohorts, every distinct delivery in a scope
produces a different exact observation. Each of the 4,608
single-order input/scope pairs can meet a demand for one complete
outcome if the declared order is actually enforced and exact
evidence is present. Each multiple-order scope can meet a
schedule-indexed demand in the model. A request for one complete
outcome cannot use that same scope in this fixture. For each input,
an independent binomial calculation from the scalar and full
outcome partitions agrees with explicit subset enumeration.
For example, 9,120 of the 11,520 two-order input/scope pairs produce
one balance and two different complete outcomes.

| Declared orders | Input/scope pairs | One complete outcome | One scalar balance |
| --- | ---: | ---: | ---: |
| 1 | 4,608 | 4,608 | 4,608 |
| 2 | 11,520 | 0 | 9,120 |
| 3 | 15,360 | 0 | 10,560 |
| 4 | 11,520 | 0 | 7,440 |
| 5 | 4,608 | 0 | 2,928 |
| 6 | 768 | 0 | 480 |

For the full six-order scope, 480 inputs produce one scalar balance
and 288 produce two. Those counts match the earlier independently
recorded source-to-publication results. The
[retained receipt](SCHEDULE-SPECIFICATION-SPACE-01/evidence.json)
names a first distinct-trace, equal-balance witness for every
multiple-order size and preserves all counts by exact scope size.
The schedule policy should therefore be a declared requirement
before comparing candidate implementations on this workload.

## Exclusions and decision boundary

- The fixed profiles were checked only on their archived declared
  order. Giving one of them another schedule changes its
  specification and requires a new integrated comparison.
- The restricted common grammar fixes typing, lexing, numeric
  behavior, effect operations and resource representation. The
  [rest of the language option matrix](../RESEARCH-OPTION-MATRIX-01.md)
  cannot be factored through this schedule partition without
  corresponding sources and observations.
- The narrowed scopes have no separate physical scheduler,
  cancellation-progress proof, compiled ABI, remote reuse or
  coordinated publication evidence. The earlier full catalog checks
  remain distinguishable from this enumeration. Authority and
  exact provider evidence are independent requirements for any
  later publication.
- The result is an exhaustive bounded scope comparison. It makes
  no ranking across whole specifications and preserves the
  remaining requirements in
  [the synthesis registry](../registry/synthesis.json).

## Reproduction and review

The [runner](SCHEDULE-SPECIFICATION-SPACE-01/check.py) verifies the
exact Git blobs of all parsed source and evidence inputs. Use
CPython 3.12.14 and Git. The two seeds reproduced the same ledger.
All data are finite categorical counts. The table and diagram
were checked against the computed partitions. No timing,
production schedule enforcement or hosted rendering was measured.
Independent schedule counts supplement the source trace oracle.
Separate reviewer sign-off remains outstanding.

```sh
study=research/research-management/planning-and-synthesis/SCHEDULE-SPECIFICATION-SPACE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```
