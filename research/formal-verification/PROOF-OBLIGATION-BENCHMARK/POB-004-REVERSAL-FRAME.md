# POB-004 — Segment reversal and its outside frame

- **Registry study** — `contract-corpus-routing`, criterion `c3`
- **Benchmark** — [POB-004](cases/POB-004.json), obligation O1
- **Local ID** — `POB-004-REVERSAL-FRAME`
- **Status** — Completed for the finite ABI comparison and the fixed-receiver transition
- **Baseline** — `8f7706cee61229491b278cf917d22e83fbd6c400`
- **Evidence** — Ordinary verification and required publication, exact Boogie and SMT inputs, and ordinary native execution
- **Decision status** — Exploratory
- **Updated** — 2026-12-20

## Problem and model

Reversing `[start,end)` preserves length, mirrors the original elements
inside the range and leaves all other positions unchanged. The last
property is its outside frame. An implementation can agree inside the
range and still violate the contract. The [route census](CURRENT-ROUTE-CENSUS.md)
identified the lack of an ordinary exact route for this case. The
[bounded sum study](POB-001-BOUNDED-SUM.md) separately established a
finite scalar route and a native slice traversal. Reversal adds
mutation and an observable outside frame.

The benchmark includes all lists of length zero through three over
{-1, 0, 1} and all legal endpoint pairs. Its 40 lists yield 334
list-and-range inputs. A three-cell ABI carrier varies every padding
cell independently, giving 540 inputs. The observer reads all three
cells through an injective base-three encoding with digits `cell + 1`.
Length stays fixed for the actual slice view and the carrier. The
oracle uses position `start + end - 1 - i` for an inside element and
position `i` otherwise. It checks padding separately.

The typed implementation reverses a mutable slice using two moving
indices. One control reverses the whole logical list as required by
the benchmark. A second control performs the correct reversal and
then writes zero to the first logical position outside the range if
one exists. The scalar projection emits the same result through
straight-line arithmetic and conditional returns. A fixed-receiver
route separately expresses the inside and outside relations as two
before/after state rules on three named fields and operates on
`[0,2)`. That state contract places no alphabet restriction on the
receiver's I64 fields.

```mermaid
flowchart LR
    C["334 logical ranges, 540 carriers"] --> A["Strong scalar projection"]
    C --> B["Strong mutable slice request"]
    A --> D["Reference published, whole-list control rejected"]
    B --> E["Strong authoring refused"]
    B --> F["Exact same body with plain contract"]
    F --> G["O0/O3 inside and outside observations"]
    H["Fixed explicit receiver over a, b, c"] --> I["Separate inside and outside state rules"]
    I --> J["Reference passes both, overwrite fails outside rule"]
```

The diagram separates proof subjects from the plain native build.
A result from one path supplies no proof of correspondence to another.

## Ordinary proof and refusal

| Route | Reference | Control | Scope |
| --- | --- | --- | --- |
| Scalar carrier | Boogie body conformance and public refinement verified. The required commit published. | Whole-list mutation fails body conformance. Equal declared contracts still refine, and commit returns `VerificationFailed`. | The audit interprets each exact submitted body on all 540 admitted inputs and checks the wire precondition over 27,000 diagnostic inputs. |
| Fixed receiver | Both operation-exit rules verified. The derived ordered writes are `a, b`, reading only `a, b`. The required commit published. | With one extra write to `c`, the inside rule still verifies and the outside rule fails. The ordinary report has `c: -1 → 0` and unchanged zero inside values for that witness. | An exact exclusive record receiver at `[0,2)`, with explicit before/after roles. |
| Mutable slice | Strong authoring returns `ValidationFailed` and reports “expected a floating-point operand” for an I64 subject. | Both typed mutation controls receive the same authoring disposition. | No typed obligation, proof or required publication decision for these exact strong slice requests. The diagnostic does not identify a proven cause. |
| Plain mutable slice | All carrier results and padding agree with the finite oracle at both optimization levels. | Both controls execute and give the distinct mismatches below. | The separate plain package reports `NO_OBLIGATIONS` and native build reports `unchecked`. |

The scalar whole-list counterexample has `n=3`, `start=0`, `end=2`
and input `(-1,0,-1)`. It returns `(-1,0,-1)` while the complete
contract requires `(0,-1,-1)`. The ordinary receipt marks this case
`confirmed-source`. The independent execution of the emitted body
reconstructs the same counterexample. The direct SMT capture for the
record contains the reference outside goal comparing the old field to
itself and the control goal comparing its new literal zero to that old
field. It also contains the inside goal with the mirrored values.

The [initial records](POB-004-REVERSAL-FRAME/initial-37.json.gz) preserve
the scalar reference authoring refusal with conjunction guards and
both unsupported record-transition requests with an annotated local.
The [follow-up protocol](POB-004-REVERSAL-FRAME/protocol.json) replaced
the scalar source guards with the injective key `4*start+end` over the
same domain, and removed the redundant local annotation in both record
bodies. All predicates, every slice body and the scalar negative body
were retained. The amended shapes reached their ordinary verification
gates. This observation distinguishes two exact attempted frontends
without generalizing about the earlier rejections.

## Native finite results

The columns count failures on the logical case and, separately, on its
possibly repeated carrier inputs. A failure counts once per case per
column. The whole-list counts overlap. The frame-only control has zero
inside mismatches.

| Variant | Any, logical / carrier | Inside, logical / carrier | Outside, logical / carrier | Both, logical / carrier |
| --- | ---: | ---: | ---: | ---: |
| Reference | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| Reverse whole list | 204 / 264 | 96 / 120 | 192 / 252 | 84 / 108 |
| Overwrite only outside | 196 / 288 | 0 / 0 | 196 / 288 | 0 / 0 |

Each pair of counts has denominators 334 and 540. The [two ordinary
replays](POB-004-REVERSAL-FRAME/replay-37.json.gz) ([seed 91](POB-004-REVERSAL-FRAME/replay-91.json.gz))
agree at O0 and O3. Across both seeds, the native matrix contains
2,160 observations per variant and 6,480 in total. The raw receipts
retain changing artifact digests. The exact Boogie and SMT captures
agree across both seeds. The finite oracle also checks that every
padding cell is unchanged in all three variants. The table directly
represents the discrete results; the experiment does not measure timing.

## Reproduction and limits

The [preregistered inputs](POB-004-REVERSAL-FRAME/protocol-initial.json),
[combined canonical bodies](POB-004-REVERSAL-FRAME/bodies.json),
[initial bodies](POB-004-REVERSAL-FRAME/bodies-initial.json),
[runner](POB-004-REVERSAL-FRAME/check.py) and
[independent audit](POB-004-REVERSAL-FRAME/audit.py) are archived with
the exact [submitted files](POB-004-REVERSAL-FRAME/wire/) and the generated
[audit ledger](POB-004-REVERSAL-FRAME/audit.json). The initial archive
also includes [seed 91](POB-004-REVERSAL-FRAME/initial-91.json.gz).
Use the ordinary x86-64 Linux Toolchain, Boogie 3.5.5 and Z3 4.13.3
with their existing runtime libraries. The prepared server was built
from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The runner validates
the server checksum and records the exact source, binary and proof
inputs.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-004-REVERSAL-FRAME
out="$(mktemp -d)"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" \
    "$BOOGIE" "$Z3" "$out/$seed-wire" > "$out/$seed.json" || exit 1
  gzip -n -c "$out/$seed.json" > "$out/$seed.json.gz"
done
diff -qr "$out/37-wire" "$out/91-wire"
diff -qr "$study/wire" "$out/37-wire"
python3 -B "$study/audit.py" "$PWD" "$out/37-wire" "$out/37.json.gz" "$out/91.json.gz" |
  cmp "$study/audit.json" -
```

The scoped checked relation is an old/new frame for a fixed record and
a result relation for the scalar carrier. The ordinary typed sequence
proof, a proof for variable lengths beyond the fixture, a claim about
physical reads or stores, and a source-to-machine proof remain outside
this evidence. The [Stage 1 criterion](../../research-management/registry/stage-1.json)
remains open. A next experiment needs the ordinary typed sequence route
to express both the mirror relation and outside frame, and capture
a submitted obligation in which the outside-only mutant is rejected.
The diagram and evidence links were checked locally. Independent human
review and hosted Mermaid rendering remain pending.
