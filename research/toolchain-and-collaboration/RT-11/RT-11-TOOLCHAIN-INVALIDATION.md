# RT-11 — Real Toolchain proof invalidation after provider and unrelated edits

PLAN §3.2 asks whether reuse after a change preserves the freshly checked result. This experiment compares cold daemon verification with baseline-primed verification on an exact package. The package is the [RT-06 guarded-call fixture](../../semantic-representation/RT-06/RT-06-SERVER-CALL-REPLAY.md), with one exact-pin caller and one snapshot-selected caller. Both call a left or right provider under the same scalar range contract. The four changes are a repeated unedited verify, insertion of an unreferenced function, rebinding the left interface to a compatible body returning 4 and rebinding it to an invalid body returning 11. The allowed result range is 0 through 10.

Each arm imports the same archive into its own new daemon. The primed arm performs one verification of the exact base before the measured change. The fresh arm verifies the edited package for the first time. Both execute normal `verify_workspace` operations. The runner checks that the fresh arm has zero verdict hits. Within each pair it compares the exact call identities, required and provided contract identities, body and refinement dispositions, domain records, replayed witness values and returned impact roster. All valid cases also match the independently enumerated call edges.

```mermaid
flowchart LR
    S["Import identical baseline"] --> F["Fresh daemon"]
    S --> C["Verify baseline in independent daemon"]
    F --> E["Apply fixed edit"]
    C --> T["Apply same fixed edit"]
    E --> V["Full fresh verification"]
    T --> R["Verify using applicable proof receipts"]
    V --> M["Compare exact obligations, calls and dispositions"]
    R --> M
```

The baseline warm-up and edit creation are outside the timing. The operating system page cache stays active. Reuse counts are verdict lookups returned by the production server. They do not count native build reuse or independent obligations.

| Case | Fresh verdict hits/misses | Primed hits/misses | Fresh / primed median verification |
| --- | --- | --- | ---: |
| Unchanged | 0/4 | 4/0 | 1,484 / 233 ms |
| Unreferenced function | 0/5 | 4/1 | 1,576 / 1,059 ms |
| Compatible interface rebind | 0/5 | 3/2 | 1,736 / 1,078 ms |
| Invalid interface rebind | 0/5 | 3/2 | 1,462 / 1,009 ms |

There are seven independent paired daemon executions per edit, alternating order. All 28 comparisons yield equivalent verified subjects and dispositions. Before the invalid candidate could publish, both arms report a source-confirmed result of 11 and refuse commit. For both rebinds, the change receipt reports one affected function. For the unreferenced insertion the receipt reports no affected callers, while the new function still needs its own verdict. The selected caller's exact callee edge changes in the compatible rebind, and the direct pin retains its prior provider. A saved caller body hash by itself would lose that distinction.

![Verification duration in each fresh and primed daemon pair](TOOLCHAIN-INVALIDATION-01/verification.svg)

Each line joins a pair measured under the same source change. It shows all seven paired observations for each fixture, including variation from concurrent research builds on the host. The ledger stores exact dispositions, solver and generation counters and raw timing. The evidence favors fresh validation of changed bindings with reuse only for still-applicable proof inputs. It supports this bounded production proof-cache path. The related RT-06 qualified call fixture still has a native lowering failure. General dependency closure, native artifact invalidation, remote reuse and representative project edits therefore remain open.

## Reproduction

Use CPython 3.12.14 and the locked LLMLang server with Boogie 3.5.5, Z3 4.13.3-1 and Rust 1.85.1. The measured host was Linux 6.18.64 on an Intel Xeon Platinum 8370C, pinned to CPU 4. The [runner](TOOLCHAIN-INVALIDATION-01/run.py) identifies the baseline, server and reused source fixture by digest. The [ledger](TOOLCHAIN-INVALIDATION-01/evidence.json) retains all pairs. Matplotlib 3.10.8 generates the figure. The figure parsed as SVG. The Mermaid flow was checked against the runner. GitHub rendering remains unverified.

```sh
fixture=research/toolchain-and-collaboration/RT-11/TOOLCHAIN-INVALIDATION-01
PYTHONHASHSEED=7 taskset -c 4 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > invalidation.json
python3 -B "$fixture/chart.py" invalidation.json verification.svg
```
