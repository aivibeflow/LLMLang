# RT-01 T42 — Public range-copy control replay

The [T42 assignment](../../../agent-test-tasks/examples/T42-range-copy.md) copies a stable borrowed byte range into a disjoint writable range. It requires an exact copy, ordered accesses and a frame that protects bytes outside the destination. This replay checks the [ten existing public organizer rows](../../../agent-test-tasks/secret.md#t42-range-copy) for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption). The cases are development controls. Their known inputs and outcomes preclude use for blind confirmation.

## Method

The [existing operational proof](RT-01-T42-OPERATIONAL-COPY.md) provides the model of legal reads, writes and cursor progression. The runner identifies the ten exact key rows by their Git revision and line digests. It reuses the [T50 archived production ELF](RT-01-T50-LINKED-COPY.md), whose underlying typed copy subject is T42. Its caller checks the entire final backing allocation while the monitor single-steps the fixture's own child and verifies the loaded entry and ordered addresses. The caller can put source and destination into disjoint regions of one backing allocation.

```mermaid
flowchart LR
    K["Pinned public row and ranges"] --> P["Check caller disjointness and proof scope"]
    K --> N["Run the exact loaded copy or named seeded fault"]
    N --> T["Compare ordered accesses and all backing bytes"]
    P --> R["Record caller, frame or evidence disposition"]
    T --> R
```

The frame includes *every* access, even one whose effect is later reversed. To test that rule the runner replaces an alignment NOP in an isolated copy of the ELF with two fixed stores to the following guard byte. The monitor records both executed store instructions and their target. The caller independently confirms that the final guard value is restored. The seeded instructions are admitted only in the local two-byte fixture with a readable and writable guard in its backing allocation.

| Organizer control | Replay or independent check |
| --- | --- |
| T42.01 | Zero bytes return normally with inaccessible source and destination pointers and zero memory accesses. |
| T42.02–T42.04 | End-of-range and multi-byte fixtures produce exact destination values, ordered source reads and destination writes, and unchanged surroundings. |
| T42.05 | Adjacent disjoint source and destination windows in one backing allocation copy successfully. |
| T42.06 | The fixed caller ranges have a common byte. The independent range check rejects the call before any dispatch. |
| T42.07 | The exact shifted Toolchain body writes the source values starting one destination byte late, including the following guard. The resulting full backing bytes differ from the specified copy. |
| T42.08 | The seeded entry executes both out-of-frame stores, with values 0 then 13. The final backing array is correct. The frame check refuses the recorded sequence. |
| T42.09 | A real immediate-return SPG body has a changed implementation and a different evidence binding. The equal initial destination hides its behavior, while a distinct initial destination exposes the omitted writes. |
| T42.10 | The exact 17-byte call succeeds. A theorem limited to counts through 16 does not cover this admitted input. |

The seven reference traces use the exact archived entry, and the actual shifted and immediate-return controls use ordinary fresh Toolchain builds. The evidence-binding check compares identities independently. It does not report that production admitted or refused the archived proof. These results supply no measured participant effect or sealed assignment result.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1, GCC 14.2.0, GNU objdump 2.44 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The [runner and monitor](T42-ORGANIZER-CONTROLS-01/), and the [receipt](T42-ORGANIZER-CONTROLS-01/evidence.json) preserve the exact inputs, subject digests, addresses and outcomes. Both hash seeds reproduce the receipt. The diagram was inspected against the monitor and caller. Hosted rendering was not exercised.

```sh
study=research/language-design/RT-01/T42-ORGANIZER-CONTROLS-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" "$RUSTC" \
  "$(command -v cc)" "$(command -v objdump)" > "$out"
cmp "$study/evidence.json" "$out"
```
