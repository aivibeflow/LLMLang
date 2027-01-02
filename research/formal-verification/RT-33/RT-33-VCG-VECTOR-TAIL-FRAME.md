# RT-33 — Generic vector-tail frame obligations and an exact consuming call

- **Registry study** `vcg-04-modular-generation`, c3 and c4.
- **Experiment** VCG-VECTOR-TAIL-FRAME-01.
- **Baseline** `49759f5d61aa5b67f3c2facf296bab3777e38148`.
- **Evidence** Ordinary Toolchain authoring and publication, bound verification roles, exact generated solver assertions and independent finite interpretation.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and scope

Does the ordinary generic vector-tail verifier keep length, appended
value and prefix preservation as separate claims, and can a concrete
caller consume the exact selected generic rule? The
[maintained vector fixture](../../../draft/build/server/tests/to_vec_target.py)
already compares normal append with prefix overwrite. The
[projected call experiment](RT-33-VCG-PROJECTED-CALL.md) measures a
different record effect. The [returned-field experiment](RT-33-VCG-RETURNED-FIELD.md)
studies preservation in a newly returned record. This experiment
follows the maintained generic vector operation through actual
source, emitted formulas, separate proof roles and a consuming call.

The [preregistered protocol](VCG-VECTOR-TAIL-FRAME-01/protocol.json)
starts with the maintained `moves_to_vector_tail(output, value)`
contract. The positive body reserves room and pushes the moved
element. The changed-write body reserves room and overwrites index
zero. A third body uses `1 + 0` in the reserve expression and
retains the original push. This change preserves the reserve
quantity at the source level and alters the recognized verifier
shape. The separate caller initially tries a generic function
in its own package. After the ordinary authoring refusal, the
protocol records a separate concrete U8 follow-up before that
test runs.

~~~mermaid
flowchart LR
    S["Stored generic provider and exact public rule"] --> V["Ordinary sequence verifier"]
    V --> W["Length, nominal tail equality and prefix projection"]
    W --> G["Provider conformance and public refinement"]
    G --> P["Required provider publication"]
    C["Ordinary concrete U8 forwarder"] --> E["Exact call edge and compatibility obligation"]
    P --> E
    E --> R["Consume verified provider role and call refinement"]
    O["Independent finite vector projection"] --> W
~~~

One exact guarded integer formula describes the initial length
and a selected old-prefix probe. The element sort is uninterpreted.
The query's total `before` and `after` maps carry values at
integer addresses, including addresses outside the occupied prefix.
A move into the tail needs the length increasing by one, equality
between the incoming value and the final value at the old length,
and preservation of every occupied old slot. The formula admits a
single unconstrained probe in the guarded implication for that
prefix. Evaluating tail equality alone at unoccupied addresses
can agree by coincidence.

## Results

| c3/c4 check | Falsifying result | Observed result and remaining scope |
| --- | --- | --- |
| Ordinary body/public roles for the reference | A missing role, wrong selected subject, omitted formula conjunct or bad publication. | The exact generic append generates `body_conformance` and `public_refinement` for the same contract. Both verify and the ordinary package publishes. The captured formula includes all three conjuncts. Detached replay of that exact wire is UNSAT. |
| Ordinary changed write and unsupported equivalent form | Any required commit treats wrong or unresolved evidence as sufficient. | The overwrite routes to the same sequence profile, reports `UNKNOWN` with a countermodel and fails publication. Detached replay of its exact wire is SAT. The `1 + 0` reserve variant emits no mixed query, reports `UNSUPPORTED` and separately fails required publication. |
| Exact consuming call and separate generic boundary | Changed selected provider, missing compatibility obligation, or unsupported generic caller treated as ordinary proof. | The non-stdlib generic caller fails with `ValidationFailed`. The separately authored concrete U8 caller publishes. The stored SPG edge and its `call_compatibility` obligation identify the exact caller and provider implementation and required provider contract. The reported provider body check and `call_refinement` both verify with zero fresh mixed solver requests on that call. |
| Independent finite component comparison | A missing or differently evaluated length, nominal tail or prefix conjunct. | The independent map interpretation agrees with the exact emitted formulas in all 392 rows. Reference has no violations. Overwrite violates length in all 196 rows, nominal tail equality in 96, and prefix equality at the probe in 28. These component counts can overlap. |

The [ordinary evidence](VCG-VECTOR-TAIL-FRAME-01/ordinary.json)
retains authored implementation and contract identities,
exact queries, obligation rows and publication dispositions.
The [independent audit](VCG-VECTOR-TAIL-FRAME-01/audit.py) reads the
actual emitted integer and opaque equality terms and compares each
conjunct to a separately constructed total-map assignment. The
[full finite ledger](VCG-VECTOR-TAIL-FRAME-01/evidence.json)
covers 196 rows per supported body. It crosses all lists of length
0 through 3 over two opaque labels, both incoming labels, both
total-map default labels and every probe from zero to the initial
length. The four empty-vector overwrite rows are retained as
formula projections. The invalid empty-vector write was not
executed. The other rows model valid positional operations and
describe no allocation, alias or ownership execution.

The concrete caller declares no separate behavioural result
contract. Its checked call scope consumes the verified generic
provider relation. The proof-role and call records do not prove a
native move-once property or assert a new caller postcondition.
The test records solver-backed verification and finite relational
evidence. It emits no independent production certificate.

## Reproduction and remaining work

Use CPython 3.12.14, Linux x86-64, the prepared server built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and pinned Z3 4.13.3.
The [ordinary runner](VCG-VECTOR-TAIL-FRAME-01/check.py)
pins the source and builtin tree and records actual solver inputs
without changing them. The
[canonical body templates](VCG-VECTOR-TAIL-FRAME-01/bodies.json)
store the exact source variants. The experiment trusts the
prepared Toolchain's generic source resolver and sequence encoder
outside the checked fixture, pinned Z3 for its solver verdict,
and ordinary process and package observations. The finite audit
independently checks the observed formula and exact opaque frame
components. The results are categorical. The workflow and tables
describe that boundary without a timing chart.

~~~sh
study=research/formal-verification/RT-33/VCG-VECTOR-TAIL-FRAME-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER"     > "$out/ordinary-$seed.json" || exit 1
  PYTHONHASHSEED="$seed" python3 -B "$study/audit.py" "$out/ordinary-$seed.json" "$Z3"     > "$out/audit-$seed.json" || exit 1
  cmp "$study/ordinary.json" "$out/ordinary-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/audit-$seed.json" || exit 1
done
~~~

Both seeded runs reproduced byte-identical ordinary and finite
receipts. The [Stage 2 criteria](../../research-management/registry/stage-2.json)
remain open for general loops, termination ranks and recursive
obligations. A follow-up can attach a maintained caller's own
postcondition to the selected footprint, then isolate a return
or frame requirement in the caller and obtain distinct supported
obligations for that refinement. Q1–Q4 exercise the scoped
provenance, finite comparison and concrete controls. Q5 preserves
the grouped criteria and existing policy. Hosted Mermaid rendering
and separate human review remain pending.
