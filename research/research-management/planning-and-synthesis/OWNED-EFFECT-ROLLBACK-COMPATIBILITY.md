# Owned-state and handled-effect compatibility for checked rollback

- **Registry study** `synthesis-vector-compatibility`, c2.
- **Experiment** SYNTHESIS-OWNED-EFFECT-ROLLBACK-01.
- **Baseline** `d398b421bec056fb77623fd530581dceac4bc60f`.
- **Evidence** Native and local-handler replay, independent finite oracle and exact scope comparison.
- **Decision status** Exploratory under [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md) and [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

## Question and scope

The [parsed profile comparison](PARSED-PROFILE-PUBLICATION-COMPARISON.md)
matches four restricted candidates through one publication
gate for a command-order fixture. The
[typed caller comparison](TYPED-CALLER-PUBLICATION-COMPATIBILITY.md)
requires matching observations and scope when evidence moves
between candidates. This study asks whether a native
owned-state route and an effect handler retain the same ordered
evidence for a write, rollback and release with independent
failure dispositions.

Both use the exact
[archived byte contract and 784 inputs](../../compiler-and-translation/RT-13/RT-13-ORDERED-ROLLBACK-CROSS-BACKEND-2026-11-25.md).
[C2 and C4](../RESEARCH-OPTION-MATRIX-01.md#4-integrated-candidate-vectors)
are candidate vectors. The C2 slice is the original compiled
C++ observer with local state and a Boolean for the outstanding
ownership obligation. The C4 slice uses a Python generator
resumed once for each explicit request. Its scoped handler
maintains the state, owner and public effect order. The
generator holds the primary result and cleanup errors.
The comparison covers those mechanisms on a matched profile
and supplies no complete LLMLang type or safety evidence.

Each input gives an initial byte, delta and four supplied
outcomes for acquisition, write, restore and release. A failed
write already changes the state. A successful restore puts
the initial byte back. Release is attempted after acquisition,
including when the request fails its range check or an earlier
effect fails. A failed release leaves an owner. Acquisition
failure leaves none. The observed tuple contains primary
error, cleanup bitset, optional value, final byte, retained
owner and ordered effects. Compatibility binds that tuple
to the exact contract and ordered input domain. It supplies
no authority to publish or substitute one runtime for another.

```mermaid
flowchart LR
    A["Pinned contract and 784 input rows"] --> C["C2 slice · compiled owner and state"]
    A --> H["C4 slice · local effect requests and resumptions"]
    A --> O["Independent declarative outcome table"]
    C --> M["Match all six observation fields"]
    H --> M
    O --> M
    M --> S["Exact co-observation scope only"]
```

The [preregistration](OWNED-EFFECT-ROLLBACK-01/protocol.json)
fixes expected distinctions and falsifiers. The
[independent table](OWNED-EFFECT-ROLLBACK-01/check.py)
selects the outcome and trace from the supplied dispositions.
It shares the contract constants with both candidates.

## Results

| Check | Actual result | Remaining evidence |
| --- | --- | --- |
| C2 native and C4 handler, same full scope | Each matches all 784 rows and the pinned archived C++ full trace hash. | Same exact observable typed source and host provider in ordinary LLMLang. |
| Actual release-event omission in both routes | Each differs on the same 392 acquired rows. Only the effect list changes. Both changed traces match the prior C++ fault. | External event evidence and the real consumer's applicability policy. |
| Actual failed-release owner discard in the handler | 196 differences in the owner field alone. The error bit, value, byte and complete event list remain equal. | A typed caller receiving and settling that real outstanding obligation. |
| Exact scope checks | The full scope record matches. Dropping the ordered list, reversing the input order, or omitting the candidate receipt withholds the comparison. | Separate checked subject, authority and publication bridge. |

![Mismatch counts for the three executed controls; both event omissions change 392 rows and the owner omission changes 196 rows](OWNED-EFFECT-ROLLBACK-01/controlled-differences.svg)

The first witness for both kinds of fault starts from byte 0
with delta −255, successful acquisition and failed release.
The reference returns a range failure and release error, retains
one owner, and observes acquisition, range refusal and release
failure in that order. The event omission drops only the last
event. The owner fault keeps that event and discards the
outstanding owner. The 392 acquired cases each require a release
attempt. Half of them have a failed release by construction.
Each replay checks 3,920 actual observations across five
routes, with 784 distinct inputs. The
[raw rows](OWNED-EFFECT-ROLLBACK-01/observations.jsonl)
retain both candidates, both effect omissions, the ownership
mutation and the independently predicted observation.

## Decision boundary and dependency edges

This exact, serial compatibility bridge refines
[DEP-004, DEP-007 and DEP-016](../RESEARCH-DEPENDENCY-MAP.md)
and tests their use in the runtime premises of DEP-018 and
DEP-019 and the compatibility profile of DEP-039. A successful
release disposition can leave the same scalar fields when the
required event record has disappeared. An observed release
failure can also leave the entire trace unchanged when the
caller loses its obligation to retry. A projection sufficient
for one consumer must not silently stand in for the exact
ordered ownership claim of another.

DEP-030 remains open. Both providers consume supplied
outcomes and use local state. No real I/O, capability
identity, asynchronous cancellation, parallel delivery,
multiple resumptions, proof checking or publication authority
is exercised. C1 and C3 receive no eligibility claim through
this pair. The [synthesis criterion](../registry/synthesis.json)
remains open for other integrated profiles and a maintained
source-to-evidence bridge. The next scoped test can keep these
six observations while substituting an ordinary LLMLang
provider and a real failed release with a retained owner.
It should check the exact caller contract and publication
evidence for that same subject.

## Reproduction

Use Git, CPython 3.12.14 and GCC 14.2.0 on Linux x86-64.
The [runner](OWNED-EFFECT-ROLLBACK-01/check.py) verifies
the Git-pinned sources, the exact generated C++ and the
archived trace identity. It compiles one ELF at a time.
The [scoped handler](OWNED-EFFECT-ROLLBACK-01/handler.py)
is the independent executed route. Seeds 37 and 91 reproduce
the [ledger](OWNED-EFFECT-ROLLBACK-01/evidence.json) and raw
rows byte for byte. The [separate audit](OWNED-EFFECT-ROLLBACK-01/audit.py)
recomputes the affected fields and chart from the raw rows.

```sh
study=research/research-management/planning-and-synthesis/OWNED-EFFECT-ROLLBACK-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --checkout "$PWD" --cxx /usr/bin/g++ \
    --observations "$out/raw-$seed.jsonl" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/observations.jsonl" "$out/raw-$seed.jsonl" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$study/observations.jsonl" --chart "$out/controlled-differences.svg"
cmp "$study/controlled-differences.svg" "$out/controlled-differences.svg"
```

The workflow diagram was checked against the runner. Hosted
rendering and independent human review remain pending.
