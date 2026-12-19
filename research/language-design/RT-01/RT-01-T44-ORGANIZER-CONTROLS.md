# RT-01 T44 — Public in-place-sort controls

The [T44 assignment](../../../agent-test-tasks/examples/T44-in-place-sorting.md) requires sorting the selected half-open interval, preserving each value's count, accessing only the granted cells and avoiding allocation in the called path. The [organizer key](../../../agent-test-tasks/secret.md#t44-in-place-sorting) tests each guarantee separately. This replay qualifies the ten public control rows for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

The runner retrieves the exact key rows from Git, republishes the previously inspected [range-sort subjects](RT-01-T44-UNSIGNED-SORT.md) and replays their Lean model. At O0 and O3 it compares the ordinary and instrumented native outputs with a separate ordered-slice oracle. Native instrumentation records each array read and write in the monitored variant. The tests use the order, multiset and frame checks independently because one property can hold while another fails.

```mermaid
flowchart LR
    A["Exact public fixture and reference subject"] --> O["Compare final range and value counts"]
    A --> T["Record instrumented read and write events"]
    A --> H["Exercise a delegating helper and observe its allocation"]
    O --> V["Check each guarantee separately"]
    T --> V
    H --> V
    S["Bind the exact model observation scope"] --> V
```

| Organizer controls | Observation |
| --- | --- |
| T44.01–T44.02 | Empty and singleton intervals leave the backing array unchanged and emit zero instrumented access events. |
| T44.03–T44.06 | Signed extremes, interior offsets, reverse order and repeated values produce the required full backing arrays. Every recorded access lies inside the selected interval. |
| T44.07 | The injected output has the same length, set and sum and is ordered. The two frequency maps differ. |
| T44.08 | The separate monitored native control reads, changes and restores the previous backing cell. The final backing array is correct, while all three accesses at index zero violate the selected frame. |
| T44.09 | The explicit helper allocates 16 bytes for two I64 values, invokes the actual native sort on that temporary array, and copies the ordered values back. The final array agrees with the reference while the helper violates the allocation-free requirement. |
| T44.10 | The sortedness-only scope has a different identity. The sorted pair with a lost value supplies a distinguishing counterexample for the omitted multiplicity claim. |

Both native builds produce the same ten dispositions. The allocation record covers the explicit allocation made by the host demonstration. General production detection remains open. The scope control tests a research evidence binding and a counterexample. It does not claim a production proof-cache verdict. The probe records are source instrumentation, with ordinary native results checked separately. These public controls supply neither blind confirmation nor participant results.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1, Lean 4.36.0 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The [runner](T44-ORGANIZER-CONTROLS-01/check.py) and [receipt](T44-ORGANIZER-CONTROLS-01/evidence.json) retain exact source and tool identities, the ten key-row digests, both build dispositions and the Lean axiom reports. Hash seeds 37 and 91 reproduce the receipt. The diagram was inspected against the experiment. Hosted rendering was not exercised.

```sh
study=research/language-design/RT-01/T44-ORGANIZER-CONTROLS-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" "$RUSTC" "$LEAN" > "$out"
cmp "$study/evidence.json" "$out"
```
