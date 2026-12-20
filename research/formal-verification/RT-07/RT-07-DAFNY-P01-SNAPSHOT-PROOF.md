# RT-07 — Two-phase snapshot correspondence for Dafny P01

[PLAN §2.6](../../../PLAN.md#dafny-language-and-verification-transfer-study-cross-cutting-stage-2) compares equivalent Dafny and LLMLang verification obligations. [Dafny P01](DAFNY-ACCEPTANCE-01/Cases.dfy) copies entry values to the destination even if the source and destination overlap, and preserves all data outside the destination. The earlier [overlap study](RT-07-DAFNY-P01-NATIVE-OVERLAP.md) checked a direction-dependent alternative. The [native snapshot comparison](RT-07-DAFNY-NATIVE-TRANSFER.md#exact-p01-shifted-write-comparison) used separate scratch storage and reproduced the original Dafny destination-shift fault. This study binds the two exact typed snapshot bodies to a checked two-phase memory model.

## Physical observations and proof

The model represents observable bytes as a function from element indices to U8 values. Both loops use indices `0 ≤ i < n`. Phase one reads entry data at `src + i` and writes scratch at `i`. Phase two reads the completed scratch at `i` and writes data at `dst + i`, or `dst + i + 1` for the deliberate fault. The source body returns zero. A frame specifies the cells that retain their entry values. The model proves that either phase changes only its write interval. The signed bound checks every executed source, target and loop increment. Memory allocation sizes and validity are separate caller premises.

~~~mermaid
flowchart LR
    A["Read exact published body and typed signature"] --> S["Recognize both loops and the destination expression"]
    D["Entry data and disjoint scratch allocation"] --> P["Stage each entry byte in scratch"]
    S --> P
    P --> C["Read scratch and write the selected destination"]
    C --> R["Check copied bytes, data frame, scratch frame and status"]
    C --> M["Shifted destination: wrong byte and frame violations"]
    O["Pinned native whole-buffer oracle at O0 and O3"] --> E["Compare complete observations"]
    R --> E
    M --> E
~~~

Lean checks a general loop-prefix effect by induction. Adding the next write changes exactly one index, which extends the already copied interval by one element. In phase one, the input data is unchanged. In phase two, scratch is unchanged. Composing the effects therefore preserves entry-data observations for every overlap of the two data ranges. The reference preserves all cells outside the logical destination and all scratch cells outside the staged prefix. It deliberately permits writes within that scratch prefix. The witness `[8, 1, 0]` with source zero, destination one and length one yields `[8, 1, 8]` under the shifted interpretation, losing the desired write at index one and moving it outside the destination to index two.

The reference requires live readable and writable byte storage for the admitted ranges, disjoint data and scratch allocations, offset sums that fit I64, and no concurrent interference. Zero length performs neither loop body, so there are no modeled reads or writes. The checked interpretation covers U8 data, while Dafny's original array uses mathematical integers. The Toolchain reports `ASSUMPTIONS_RECORDED` for the raw pointer use. This approach matches the original Dafny staging strategy and makes its storage premise explicit. The direction-aware LLMLang alternative avoids scratch by requiring direction-specific noninterference, which is a different source proof.

## Exact binding and rerun

The [replay](DAFNY-P01-SNAPSHOT-PROOF-01/run.py) checks whole canonical token sequences, reopens the two exact Toolchain snapshots, checks typed signatures and statuses, and generates the [checked instances](DAFNY-P01-SNAPSHOT-PROOF-01/Subjects.lean) for the reference and shifted subjects. It declines seven altered shapes involving the scratch address, source address, reset, guard, second-phase read, increment and return status. The Python recognizer and choice of model are outside the Lean kernel. The [Lean source](DAFNY-P01-SNAPSHOT-PROOF-01/Snapshot.lean) and [receipt](DAFNY-P01-SNAPSHOT-PROOF-01/evidence.json) record the theorems and their standard logical axioms.

The [native ledger](DAFNY-P01-SNAPSHOT-FAULT-01/evidence.json) reproduced byte-for-byte, with 885 enumerated cases and one null-empty control per optimization and variant. The shifted subject disagreed with the required full output in 458 cases per optimization. Across these cases the destination and frame failure sets overlap. Both variants staged the right source bytes and preserved the unused scratch suffix. The archived machine-readable counts and result digests describe the bounded replay. This follow-up adds no measured series to plot.

Use the locked server at revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, CPython 3.12.14 and Lean 4.36.0. Hash seeds 37 and 91 produce byte-identical proof receipts. Mermaid source was inspected against the stages and the flow is described above. Hosted rendering remains unchecked. General compiler correspondence, pointer lifetime and model-assisted proof guidance remain open.

The [body record migration](RT-07-DAFNY-NATIVE-TRANSFER.md#body-records-and-replay-identity) changed input paths and file digests. Use the following comparison for current runs.

~~~sh
root=research/formal-verification/RT-07
proof="$root/DAFNY-P01-SNAPSHOT-PROOF-01"
PYTHONHASHSEED=91 python3 -B "$proof/run.py" "$LLMLANG_SERVER" "$LEAN" --generated p01-subjects.lean > p01-proof.json
python3 -B "$root/DAFNY-NATIVE-TRANSFER-01/check.py" --compare "$proof/evidence.json" p01-proof.json
cmp "$proof/Subjects.lean" p01-subjects.lean
PYTHONHASHSEED=91 python3 -B "$root/DAFNY-P01-SNAPSHOT-FAULT-01/run.py" "$LLMLANG_SERVER" > p01-native.json
python3 -B "$root/DAFNY-NATIVE-TRANSFER-01/check.py" --compare "$root/DAFNY-P01-SNAPSHOT-FAULT-01/evidence.json" p01-native.json
~~~
