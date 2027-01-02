# POB-003 — Ordered permutation on a bounded carrier

- **Registry study:** `contract-corpus-routing` · c3
- **Experiment:** `POB-003-BOUNDED-SORT`
- **Status:** Completed for all 40 seed inputs. Typed slice proof and the broader criterion remain open.
- **Outcome:** Ordinary scalar reference published. The deduplication and descending permutation controls failed body conformance.
- **Baseline:** `8f7706cee61229491b278cf917d22e83fbd6c400`, with the maintained Toolchain at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`
- **Evidence type:** Executable ordinary admission, exact submitted backend programs and exhaustive bounded ABI observations
- **Updated:** 2026-12-20
- **Decision status:** Exploratory. The implementation and evidence gates are unchanged.

## Problem and hypotheses

[POB-003 O1](cases/POB-003.json) requires an ordered permutation. A
deduplicating sort can satisfy ordering while violating multiplicities.
A descending sort preserves multiplicities while violating the specified
ordering. The question is whether the ordinary Toolchain distinguishes
both faults under a complete finite contract, with an independently
checked result for every seed input. The [census](CURRENT-ROUTE-CENSUS.md)
classified this case as finite or related evidence only. The new study
adds a scoped ordinary anchor and tests whether a body that reads a
genuine typed slice can establish the same finite relation.

The preregistered falsifiers are an incorrect reference output, an
accepted full claim for either seeded fault, an unbound proof role or
padding that changes the result. The benchmark seed is unchanged.
[Protocol](POB-003-BOUNDED-SORT/protocol-initial.json)

## Prior art and alternatives

The [historical benchmark oracle](oracles.py) compares sorting and
deduplication on 40 logical inputs. This experiment keeps that mutation
and separately reverses the comparison direction to isolate ordering.
[POB-001](POB-001-BOUNDED-SUM.md) used an explicit scalar carrier and
an actual slice loop to establish separate proof and native scopes.
POB-003 uses the same finite input domain but requires an injective
representation of the full output word. A sum or order-only witness
would lose multiplicity information. The actual slice route here reads
from the declared logical prefix before comparing the selected cells.
Both routes expose a packed I64 result.

## Formal model and assumptions

Let `n` be the logical length of a three-cell carrier `(a,b,c)`.
Every cell lies in {−1, 0, 1}. The lengths 0, 1, 2 and 3 contribute
1, 3, 9 and 27 logical words. Every length has 27 carrier inputs with
arbitrary in-alphabet padding, giving 108 carriers. The body returns
a four-digit base-four representation. The first digit is output
length. A payload digit of 1, 2 or 3 encodes −1, 0 or 1, respectively.
An unused payload digit is 0. The empty word is encoded as 0.
The complete declared contract contains four domain bounds and
one implication per logical input, with result specified by its
exact ascending word. Unused input cells are absent from that word's
implication.

The independent audit enumerates permutations and selects the unique
monotone result. It decodes the observed output and compares adjacent
ordering and multiplicities separately for every input. Its permutation
enumeration is independent of the branch ordering in the implementation
and of the count-based contract construction. The deduplication variant
selects distinct values in increasing order. The descending variant
retains every occurrence.

```mermaid
flowchart LR
    W["40 logical words and all 108 padded carriers"] --> C["Exact packed sorted-permutation relation"]
    W --> S["Scalar nested-branch bodies"]
    S --> P["Ordinary body and public-refinement obligations"]
    P --> B["Reference publishes; dedup and descending refuse"]
    W --> T["Actual slice-read bodies"]
    T --> U["Strong slice proof unsupported or authoring refused"]
    T --> N["Separate body-identical slice ABI observations"]
    S --> N2["Separate scalar ABI observations"]
    P --> A["Independent permutation and byte-level backend audit"]
    C --> A
    N --> A
    N2 --> A
```

The actual slice native observations use the body-identical
short-circuit publication under a plain contract. The nested scalar
native observations likewise use plain equivalents of their own exact
strong-contract source. Neither native artifact is the ordinary proof
subject for the other tier.

## Experiments and method

**Fixture:** [Seed](cases/POB-003.json), [initial](POB-003-BOUNDED-SORT/protocol-initial.json),
[short-circuit](POB-003-BOUNDED-SORT/protocol-short-circuit.json) and
[final protocol](POB-003-BOUNDED-SORT/protocol.json), with their
[initial](POB-003-BOUNDED-SORT/bodies-initial.json),
[short-circuit](POB-003-BOUNDED-SORT/bodies-short-circuit.json) and
[nested source bodies](POB-003-BOUNDED-SORT/bodies.json). The runner pins
actual helper, server, source and solver inputs.
**Tool versions:** CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5.0 and Z3
4.13.3 on Linux x86-64.
**Expected output:** Main runs give one scalar ordinary publication,
two confirmed source refusals and three typed authoring refusals.
Each selected native ABI body has 108 values at each optimization.

The ordinary runner reads back the canonical body, binding, public and
provided contract, obligation roles and required commit outcome. Pass-through
wrappers archive exact Boogie and Z3 inputs. The independent auditor
reads the selected Boogie procedures by their reported identifiers and
extracts each actual lower-level guard and guarantee. Across 750
diagnostic carriers it verifies which are admitted. For every admitted
carrier it checks the exact emitted result relation over all 256 packed
result codes and independently interprets each emitted body. The Z3
traffic is retained with exact mixed line endings. It is not promoted
to a separately certified proof.

The immutable short-circuit bodies enter the native classification in
the checked scalar eligibility implementation. The preserved
[implementation](../../../draft/src/server/native.rs) identifies
short-circuit boolean operations as outside the checked scalar fragment
in this edition. Replacing each source conjunction with nested `if`
statements leaves the specified relation fixed and reaches the ordinary
scalar backend. The typed profiles preserve real index reads in both
shapes. Nested typed source is refused before proof generation, while
short-circuit typed source gets an ordinary `UNSUPPORTED` body result.

## Completion criteria and observations

| Scoped criterion | Observed result and independent check | Remaining work |
| --- | --- | --- |
| O1 · Exact ordinary scalar role and publication | Reference body conformance and public refinement verified. Deduplication and descending body conformance were rejected with source-confirmed witnesses. Equal declared public contracts refine themselves in both negative controls. The required commit withheld both. | This establishes the complete finite scalar relation. A checked proof for actual aggregate input still requires a maintained typed route. |
| O1 · Typed proof admission | In the short-circuit profile, all three typed claims reached `UNSUPPORTED` at body conformance and required publication refused. In the nested profile, ordinary authoring refuses the first array expression without reaching either proof generation or required commit. | Establish a typed prefix-to-sorted-word proof and independently check generated typed obligations. |
| O1 · Full logical and physical-carrier comparison | Reference meets both checks on all 40 words and their 108 carriers. Independently interpreted scalar backend results and the selected native O0/O3 outcomes agree with the mathematical oracle. | Scope is bounded returned values. No physical access trace or arbitrary-length sorting proof was measured. |

The following counts are per variant in each selected tier and mode.
Each subset has the same denominator of 40 logical words and 108
physical carriers. A difference is an O1 failure.

| Variant | Ordering failures on words / carriers | Multiplicity failures on words / carriers | First finite witness |
| --- | ---: | ---: | --- |
| Ascending reference | 0 / 0 | 0 / 0 | None |
| Ascending deduplication | 0 / 0 | 24 / 30 | `[-1,-1] → [-1]` |
| Descending permutation | 30 / 42 | 0 / 0 | `[-1,0] → [0,-1]` |

The ordinary solver supplies a source-confirmed witness of `[1,1,1] →
[1]` for deduplication and `[-1,0] → [0,-1]` for descending order.
The latter carrier includes padding 1. The two faults establish
independent ordering and multiplicity checks. The per-seed selected
native matrix totals 1,296 observations across the two modes, three
bodies in each tier and all 108 carrier inputs. The ordinary proof
audit separately interprets 324 admitted carrier/body combinations.
The tables convey counts and denominators without timing comparisons.

### Negative and unsupported routes

The [initial receipt](POB-003-BOUNDED-SORT/initial.json.gz) records
refusal of mutable scalar source at authoring for the reference and
descending bodies. The initial deduplication body and the three slice
bodies returned `UNSUPPORTED` through the ordinary proof route. The
[immutable short-circuit receipt](POB-003-BOUNDED-SORT/short-circuit.json.gz)
records all six `UNSUPPORTED` body outcomes and the successful separate
plain ABI runs. The nested shape reaches the standard scalar proof route.
Its slice bodies remain unproved, with an earlier authoring diagnostic.
The positive reference is not inferred from absence of a counterexample
in any unsupported route.

## Limitations and decision boundary

The ordinary proof is for exact I64 carriers and exact finite relations.
The separate native slice observations do not establish soundness of a
typed proof generator or provide source-to-binary equivalence. The study
does not prove a general sorting algorithm over arbitrary lengths or an
actual typed slice output contract. It qualifies the Stage 1 criterion
with ordinary scalar evidence and retains the typed gap.

## Draft impact and traceability

See [Stage 1](../../research-management/registry/stage-1.json),
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
The proof input and identity records are observations about the maintained
route. The experiment adopts no semantic or external-tool policy.

## Reproduction and quality-gate review

Run from the repository root with the pinned executable paths and
existing solver environment. The artifact SHA-256 values can vary across
ordinary runs. The two archived main receipts and the decoded comparison
record both retain exact route and witness outcomes.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-003-BOUNDED-SORT
out=$(mktemp -d)
for profile in initial short-circuit; do
  PYTHONHASHSEED=37 python3 -B "$study/check.py" --profile "$profile" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" \
    "$out/wire" > "$out/$profile.json" || exit 1
done
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" \
    "$out/wire" > "$out/replay-$seed.json" || exit 1
  python3 -B "$study/audit.py" "$PWD" "$out/replay-$seed.json" "$out/wire" \
    --initial "$out/initial.json" --short-circuit "$out/short-circuit.json" > "$out/audit-$seed.json" || exit 1
  cmp "$study/audit.json" "$out/audit-$seed.json" || exit 1
done
```

[Seed 37](POB-003-BOUNDED-SORT/replay-37.json.gz),
[seed 91](POB-003-BOUNDED-SORT/replay-91.json.gz),
[archived backend inputs](POB-003-BOUNDED-SORT/wire) and
[recomputed finite comparison](POB-003-BOUNDED-SORT/audit.json)
support the bounded verdicts. Q1–Q5 review covered preregistration,
exact graph and backend subject traceability, independent enumeration
and recomputation, proposition-specific negative controls, and limits
on typed evidence. Hosted diagram rendering and external review were
not performed.
