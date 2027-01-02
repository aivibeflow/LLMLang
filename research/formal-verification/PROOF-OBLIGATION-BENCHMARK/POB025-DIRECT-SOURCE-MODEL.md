# POB-025 source-derived model for direct ByteSlice indexing

- **Registry study ID** `contract-corpus-routing`, criterion c3.
- **Experiment** `POB025-DIRECT-SOURCE-MODEL-01`.
- **Baseline** `b7613b228c28ca207c9b0a1570a987d4fd9a68c7`.
- **Preregistration** `e84c75e3509c` and the [frozen protocol](POB025-DIRECT-SOURCE-MODEL-01/protocol.json).
- **Status** The detached source model has checked proofs and counterexamples. The original ordinary O1 and O2 remain open.
- **Decision status** Exploratory within [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Problem and prior evidence

[POB-025](cases/POB-025.json) requires an in-bounds computed index
(O1) and the element at the requested index (O2). A guard can
prevent every invalid load while declining a valid request. A
valid index can select a different element with the same byte.
These are distinct outcomes for the ordinary verifier to
explain.

The [typed witness study](POB-025-TYPED-INDEX-WITNESSES.md)
observed selected addresses and values in native runs. The
[copy-address study](POB025-COPY-ADDRESS.md) retained actual
sequence-copy obligations and an ordinary refusal for the
direct result record with a signed index. The source files for
the record and sequence routes are byte-identical between that
study's baseline and this one. The record route translates
closed unsigned scalar expressions and has no subscript term.
The ByteSlice sequence route can bind the first matching byte
under its own signature and rule. Those are separate
observations from this restricted direct-source model. No new
ordinary request or solver assertion was captured.

## Source scope and checks

The input is the prior ordinary signature `(bytes: ByteSlice, i:
I64)` with a result record containing unsigned 8-bit `slot`
and `byte` fields. The [recognizer](POB025-DIRECT-SOURCE-MODEL-01/check.py)
accepts only the complete known record body with the original
admission guard, computed signed expression, second bounds
guard, and one return that uses the same computed index in the
record slot and subscript. It pins the original case, typed
authoring specification and exact reference and shifted bodies.
The [algebraic body](POB025-DIRECT-SOURCE-MODEL-01/bodies.json)
uses the same source template with the case's alternative
`length - (length - i)`. The recognized signed expression
generates an actual Lean definition in each case.

```mermaid
flowchart LR
    S["Pinned typed record bodies"] --> R["Complete-body recognizer"]
    M["Omitted guard or retargeted field"] --> R
    R -->|Unknown source| X["Refuse model generation"]
    R -->|Recognized| T["Derived index and guarded list read"]
    T --> B["Check computed-index bound"]
    T --> W["Check actual slot and returned byte"]
    T --> E["Enumerate model outputs"]
    I["Independent finite list oracle"] --> C["Compare every row"]
    E --> C
```

The model represents immutable ByteSlice values with a
`List UInt8`. Original admission means a length at most three,
a nonnegative signed request and a request lower than length.
The second guard applies the same index-range condition to the
computed index. Original refusal returns slot sentinel 255 and
candidate refusal returns slot sentinel 254. The model retains a
separate optional actual address of type `Fin bytes.length`.
The `Fin` type carries a proof that its natural index is lower
than the length. On a reached load the model also proves that
conversion of the nonnegative index preserves its integer value
and fits in the record's U8 slot. An additional lemma bounds the
signed arithmetic before conversion. The model treats
mathematical slice length and indexing as the meaning of this
restricted source template.

| Original criterion | Detached test and falsifier | Result and remaining scope |
| --- | --- | --- |
| c3, POB-025 O1 | Check the selected index before the second guard and separately check every reached load. An admitted positive model with a bad computed index or an out-of-range reached load falsifies the result. | Lean checks the reference and alternative bound for the length profile. At a last-element shifted request the selected index fails the bound and the guard prevents access. An ordinary emitted O1 obligation for the same typed direct body is still missing. |
| c3, POB-025 O2 | Independently compare the actual slot and byte at the requested index. A wrong address with an equal byte must fail. | Lean checks the exact reached location and byte for both positives. A shifted load at a different equal-valued position fails the address check. An ordinary emitted O2 obligation linking the requested index, actual address and byte is still missing. |

## Results

Both models were checked for all UInt8 contents under the length
profile. The proofs assume original admission and derive the
index equality needed by the algebraic O2 proof from the
translated arithmetic. The checked shifted examples include
`[128]` with request 0, which selects 1 and stops before a
load, and `[128,128]` with request 0, which reads slot 1 and
gets the same byte as the requested slot 0. Removing the second
guard, splitting the returned slot or subscript away from the
computed index, changing the arithmetic outside the three
profiles or appending executable text all cause the recognizer
to refuse the body. No unchecked load is executed.

The finite comparison independently walks each array to check
the calculated address and value. It uses every array of length
zero through three over bytes 0, 128 and 255 and every request
from −1 through 3. Each profile has 102 admitted and 98 outside
inputs. The outside inputs reach the original sentinel and
are kept separate from O1 and O2. The `computed` column for
these inputs is a diagnostic evaluation of the pure arithmetic,
which the guarded body itself does not reach.

| Profile | Computed index in bounds / 102 admitted | Second-guard refusals | In-bounds loads | Requested slot and byte | Wrong address with equal byte |
| --- | ---: | ---: | ---: | ---: | ---: |
| Reference | 102 | 0 | 102 | 102 | 0 |
| Algebraic alternative | 102 | 0 | 102 | 102 | 0 |
| Shifted | 63 | 39 | 63 | 0 | 21 |

All 600 [raw rows](POB025-DIRECT-SOURCE-MODEL-01/rows.tsv)
agree with the independent Python oracle. The shifted profile
has 63 wrong-address loads, of which 42 produce different bytes.
The [receipt](POB025-DIRECT-SOURCE-MODEL-01/evidence.json) retains
the model and body digests, formal axiom output, directional
counts and concrete witnesses. The categorical counts and
distinct levels of evidence are visible in the table, so this
comparison does not use a quantitative chart.

## Reproduction and decision boundary

Run CPython 3.12.14 with Lean 4.34.0 on Linux x86-64. The two
Python hash-seed runs produce identical archived model results
and summary. Both runs check the Lean theorems and negative
examples. The receipt records the exact Lean revision and
executable hash. The positive [model](POB025-DIRECT-SOURCE-MODEL-01/model.lean)
and [proofs](POB025-DIRECT-SOURCE-MODEL-01/proofs.lean)
use the Lean kernel, its standard library and its listed axioms.
Checking the result across the finite carrier also depends on
the Lean evaluator and independent Python execution. No theorem
contains `sorryAx`.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-DIRECT-SOURCE-MODEL-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --repo "$PWD" --lean "$LEAN" \
    --raw "$out/$seed.tsv" > "$out/$seed.json" || exit 1
  cmp "$out/$seed.tsv" "$study/rows.tsv" || exit 1
  cmp "$out/$seed.json" "$study/evidence.json" || exit 1
done
```

The recognizer's agreement with LLMLang source, slice layout
and code generation remain outside the proof. This model
suggests a specific ordinary comparison for the
[residual criterion](C3-RESIDUAL-REVIEW.md). Generate one typed
condition for selected-address bounds and another for the
source result's requested address and byte, with the failure
path explicit. Require evidence for the exact body and run the
same shift through the ordinary commit gate. A scalar projection
or a proof of a neighboring copy routine does not exercise that
test. The experiment changes no verification policy or
benchmark status. The diagram and links were checked locally
against the code and archived rows. Hosted rendering and human
review remain unmeasured.
