# RT-01 T48 — Public chunk-equivalence organizer controls

The [T48 assignment](../../../agent-test-tasks/examples/T48-equivalent-implementations.md) compares sequential execution with a chunked account processor. The observable result includes the final balance, trace order and first rejection. The [public organizer key](../../../agent-test-tasks/secret.md#t48-equivalent-implementations) adds ten controls for signed prefix extrema, empty chunks, wide summaries and shared defects. This replay qualifies those public controls for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

The runner republishes the [previous exact T48 subjects](RT-01-T48-CHUNK-EQUIVALENCE.md) and checks real native results and summaries against arbitrary-precision arithmetic. A chunk's signed net, minimum and maximum include its empty prefix. The native encoding holds positive and negative totals and extrema separately in U64 words. Executing two chunks together requires shifting the second chunk's prefixes by the first chunk's net.

```mermaid
flowchart LR
    C["Public commands and exact partition"] --> S["Calculate mathematical prefixes and expected records"]
    C --> N["Run native sequential and chunked entry points"]
    N --> T["Compare ordered events, final balance and summary words"]
    S --> T
    H["Seed a common failure-emission omission"] --> E["Test why agreement alone is insufficient"]
    T --> E
```

The runner compares each route independently with required observations. The native shared-fault control removes rejection emissions from the fallback routine both routes use. This tests whether equality between two implementations could conceal a common contract failure.

| Public controls | Reconciliation |
| --- | --- |
| T48.01–T48.03 | Empty chunks emit no event, two zero commands keep their own indices, exact prefix extrema expose the net-only control, and the first failure terminates the recorded stream. |
| T48.04–T48.06 | Repartitioning preserves the trace. Full-width amounts preserve the balance at the unsigned limit, and the native merge produces the required net and shifted extrema. |
| T48.07 | The native reordering control retains the ending balance and reverses the two application events. The ordered comparison refuses it. |
| T48.08 | The native summary merge reproduces the symbolic net and maximum for 2,147,483,649 repeated credits. An independent two-command native prefix observes the expected success then rejection. The run does not allocate or execute billions of commands. |
| T48.09 | Empty chunks consume no indices. Adding an actual zero command in place of one empty chunk preserves the balance while producing an extra event. |
| T48.10 | Both modified native routes return the same balance and the same incomplete trace. Both fail the published observation because the first rejection event is missing. |

All ten controls agree across O0 and O3. These runs compare exact finite arrays, an explicitly symbolic summary and named faults. The [source theorem](RT-01-T48-CHUNK-EQUIVALENCE.md) applies to the mathematical chunk model. General verified production decoding and sealed or participant trial measurements remain open.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The [runner](T48-ORGANIZER-CONTROLS-01/check.py) and [receipt](T48-ORGANIZER-CONTROLS-01/evidence.json) retain the exact key rows by digest, build subjects, tool hashes and all case outcomes. Both hash seeds reproduce the receipt. The diagram was inspected against the implementation. Hosted rendering was not exercised.

```sh
study=research/language-design/RT-01/T48-ORGANIZER-CONTROLS-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" "$RUSTC" > "$out"
cmp "$study/evidence.json" "$out"
```
