# RT-07 — Flat-store correspondence for the Dafny P04 link update

[PLAN §2.6](../../../PLAN.md#dafny-language-and-verification-transfer-study-cross-cutting-stage-2) compares equivalent Dafny and LLMLang proof obligations. The [Dafny reference](DAFNY-ACCEPTANCE-01/Cases.dfy) links two distinct vacant endpoints. The [typed native study](RT-07-DAFNY-P04-NATIVE-LINK.md) previously checked bounded production executions and proved preservation for an abstract two-field update. This follow-up relates the two exact published source bodies to the abstract update via signed indexing, an explicit flat memory representation and an ordered store model. The accepted language decisions are unaffected.

## Source and proof binding

Node indices are elements of `Fin n`, the natural numbers below the arena size `n`. Two adjacent I64 cells per node encode the previous and next indices at `2i` and `2i + 1`. An empty link uses `-1`. The signed address theorem checks both index calculations and the increment for every valid index when `n ≤ 2^62`. This is an index arithmetic bound. A real caller must further provide a live, sufficiently large aligned allocation, valid endpoints, exclusive access to its writable cells, and a target pointer model for which these element offsets are valid. For Dafny's reference precondition the endpoints are distinct as well. Publication is conditional with `ASSUMPTIONS_RECORDED` for the unsafe primitive.

~~~mermaid
flowchart LR
    S["Read exact published body and signature"] --> T["Recognize fixed ordered I64 stores"]
    T --> V["Check physical cells and the full physical frame"]
    L["Entry arena represents reciprocal vacant links"] --> V
    V --> P["First store: no reciprocal representation"]
    P --> R["Second store: abstract attach with reciprocity"]
    N["Independent native graph oracle at O0 and O3"] --> E["Compare final observations and defects"]
    R --> E
~~~

The diagram follows the two supported bodies through the same first store. The reference executes the second store before returning zero. The unilateral mutant returns zero after the first store. The intermediate clause is a theorem in the sequential model. The native study observes completed calls only.

The replay checks the whole canonical token sequence against a small separately written shape, reopens each Toolchain snapshot and checks the exact implementation, typed signature and primitive disposition against the earlier evidence. It generates two Lean instances with the inspected implementation hashes. This focused adapter gives a reproducible binding for these subjects. A certified frontend or a general simulation theorem would extend coverage to other code shapes and reduce the trusted translation assumptions. The recognizer is ordinary Python outside the Lean kernel and accepts only these fixed bodies from the typed Toolchain. Seven altered shapes are declined, covering the stride, cell offset, stored value, pointer operand, return value, reorder and an extra store. The native study's third, conditional deletion mutant is outside this recognizer's two shapes.

## Checked properties

| Scope | Checked result |
| --- | --- |
| Signed cell calculations | Both addresses fall in the arena and fit I64 under the size premise. Even and odd cells are disjoint. |
| First store | With the right node's previous field vacant, the resulting memory cannot represent any reciprocal graph. This covers both the reference prefix and the complete unilateral mutant. |
| Completed reference | The two writes implement the abstract attachment. Entry reciprocity and vacancy imply final reciprocity. |
| Physical frame | Every cell except the two exact write addresses keeps its entry value in the store model. |

The kernel checked both generated instances with warnings treated as errors. Its axiom reports contain only standard logical axioms. The native replay reproduced the complete prior receipt byte-for-byte, including all 80,388 calls over three variants and O0/O3. The third variant demonstrates why reciprocity and endpoint checks alone cannot establish a frame. The first-store theorem makes the separate atomicity concern explicit. The proof covers completed sequential observations under the memory premises. It does not establish pointer provenance, concurrent publication or observation semantics, compiler-wide preservation, or machine-code proof attachment. General source transfer and matched guidance trials remain open.

## Reproduce

The [model](DAFNY-P04-ARENA-PROOF-01/Arena.lean), [generated subjects](DAFNY-P04-ARENA-PROOF-01/Subjects.lean), [replay](DAFNY-P04-ARENA-PROOF-01/run.py) and [receipt](DAFNY-P04-ARENA-PROOF-01/evidence.json) record the exact source and executable digests and the axiom reports. Use the same pinned Toolchain and solver environment as the native study, CPython 3.12.14 and Lean 4.36.0. Python hash seeds 37 and 91 produce identical receipts. The data and finite denominators for the native rerun are in the [native receipt](DAFNY-P04-NATIVE-LINK-01/evidence.json). The table reports proof scope and has no simulated or measured series to plot. Mermaid source was inspected against the proof stages. Hosted rendering remains unchecked.

The [body record migration](RT-07-DAFNY-NATIVE-TRANSFER.md#body-records-and-replay-identity) changed input paths and file digests. Use the following comparison for current runs.

~~~sh
root=research/formal-verification/RT-07
proof="$root/DAFNY-P04-ARENA-PROOF-01"
PYTHONHASHSEED=91 python3 -B "$proof/run.py" "$LLMLANG_SERVER" "$LEAN" --generated p04-subjects.lean > p04-proof.json
python3 -B "$root/DAFNY-NATIVE-TRANSFER-01/check.py" --compare "$proof/evidence.json" p04-proof.json
cmp "$proof/Subjects.lean" p04-subjects.lean
PYTHONHASHSEED=91 python3 -B "$root/DAFNY-P04-NATIVE-LINK-01/run.py" "$LLMLANG_SERVER" "$LEAN" > p04-native.json
python3 -B "$root/DAFNY-NATIVE-TRANSFER-01/check.py" --compare "$root/DAFNY-P04-NATIVE-LINK-01/evidence.json" p04-native.json
~~~
