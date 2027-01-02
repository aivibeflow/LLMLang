# RT-07 — Ordered physical stores and budgeted passes for Dafny P03

[PLAN §2.6](../../../PLAN.md#dafny-language-and-verification-transfer-study-cross-cutting-stage-2) asks which Dafny proof obligations transfer to LLMLang. [Dafny P03](DAFNY-ACCEPTANCE-01/Cases.dfy) sorts an array subrange, preserves multiplicities and leaves the surrounding cells unchanged. The [native P03 study](RT-07-DAFNY-P03-NATIVE-SORT.md) checks every pass boundary in a finite corpus and proves an abstract selection trace correct. This follow-up fills in the scan and store steps required by that abstract trace for the two exact published LLMLang bodies.

## From the two source loops to the model

The outer loop visits each active position in the selected range until the range is exhausted or the pass budget is reached. The inner scan starts one cell to the right of the current position. It replaces the candidate only for a strictly smaller value. The saved candidate and current values are the inputs of two ordered writes, and a candidate at the current position skips both writes. The reference stores the saved current value in the candidate cell. The source mutant instead stores the minimum in both cells.

~~~mermaid
flowchart LR
    A["Published typed loop and two saved-value stores"] --> S["Check full body shape and second store operand"]
    S --> C["Relate absolute minimum scan to the active suffix"]
    C --> W["Check ordered physical stores and their frame"]
    W --> B["Compose completed passes under the budget"]
    B --> P["Check range permutation, final order and pass count"]
    W --> F["Duplicate minimum: sorted result with a lost occurrence"]
    N["Native pass-boundary oracle at O0 and O3"] --> E["Compare every final array and pass count"]
    P --> E
    F --> E
~~~

The model splits the allocation into the untouched prefix, the selected range and the untouched suffix. Inside the selected range, it views the active part as a list and records one completed pass when it fixes its next minimum. Lean checks that shifting the base of the scan preserves its candidate comparisons and selected offset. A separate theorem relates the ordered physical stores at the absolute head and candidate cells to the local update, with the outside frame. The checked signed arithmetic bounds assume nonnegative parameters and a representable `start + len`. The interpretation requires a live aligned I32 allocation covering the range and exclusive access for the call. These premises remain separate from the compiler's unsafe-source disposition of `ASSUMPTIONS_RECORDED`.

The replay reopens the published snapshots, checks the exact canonical body and full typed signature, and selects the second-store mode from a complete token pattern. It declines eight changed shapes covering the range, budget guard, scan start, scan guard, comparator, first store destination and the two outer increments. Lean checks the generated instances against the identified subjects. The pattern is an ordinary Python adapter, and its mapping to the list model remains a trusted source interpretation. A certified parser and a compiler simulation theorem would reduce that trusted boundary and cover other loop shapes.

## Findings

| Scope | Checked or observed outcome |
| --- | --- |
| Reference, every budget | Each checked pass uses a minimum of its active list and its two stores preserve permutation. The full interpreted run preserves permutation and both outside frames and returns the smaller of budget and selected length. |
| Reference, complete run | When the budget covers the selected length, every pass supplies the premises of the abstract selection trace, so the selected output is nondecreasing. |
| Duplicate-write subject | With a budget of two and input `[2, 1]`, the complete modeled run returns `[1, 1]`. It is still ordered and loses the occurrence of `2`. |
| Native replay | The archived 317,824 calls across two variants and O0/O3 replayed byte-for-byte. The reference had zero multiplicity failures. The fault had 29,791 per optimization, with 8,697 on complete calls. All calls preserved the outside frame. |

The proof keeps ordering, multiplicity, the write frame and the pass budget distinct. In particular, equality of the physical frame and an ordered result would both accept the exhibited mutant. The proof concerns the mathematical source interpretation and the native replay concerns observable completed calls. The study leaves compiler-wide preservation, arbitrary aliasing, concurrent access and matched agent trials open.

## Reproduce

Use the [native study's locked tools](RT-07-DAFNY-P03-NATIVE-SORT.md#reproduce). The [Lean model](DAFNY-P03-ORDERED-PASSES-01/Passes.lean), [generated subject instances](DAFNY-P03-ORDERED-PASSES-01/Subjects.lean), [replay](DAFNY-P03-ORDERED-PASSES-01/run.py) and [receipt](DAFNY-P03-ORDERED-PASSES-01/evidence.json) preserve exact identities, tool digests and the logical axiom reports. Python hash seeds 37 and 91 produce identical proof receipts. The [native ledger](DAFNY-P03-NATIVE-SORT-01/evidence.json) retains all the finite denominators and digests. The table repeats exact archived counts and adds no measured series to plot. Mermaid source was inspected against the proof and replay stages. Hosted rendering remains unchecked.

The [body record migration](RT-07-DAFNY-NATIVE-TRANSFER.md#body-records-and-replay-identity) changed input paths and file digests. Use the following comparison for current runs.

~~~sh
root=research/formal-verification/RT-07
proof="$root/DAFNY-P03-ORDERED-PASSES-01"
PYTHONHASHSEED=91 python3 -B "$proof/run.py" "$LLMLANG_SERVER" "$LEAN" --generated p03-subjects.lean > p03-proof.json
python3 -B "$root/DAFNY-NATIVE-TRANSFER-01/check.py" --compare "$proof/evidence.json" p03-proof.json
cmp "$proof/Subjects.lean" p03-subjects.lean
PYTHONHASHSEED=91 python3 -B "$root/DAFNY-P03-NATIVE-SORT-01/run.py" "$LLMLANG_SERVER" "$LEAN" > p03-native.json
python3 -B "$root/DAFNY-NATIVE-TRANSFER-01/check.py" --compare "$root/DAFNY-P03-NATIVE-SORT-01/evidence.json" p03-native.json
~~~
