# RT-11 — Native rebuilds after editing a shipped package

PLAN §3.4 asks whether build history changes elapsed time or correctness after a local body edit or a change to a dependency. The [earlier native pipeline study](RT-11-NATIVE-REBUILD-REPLAY.md) checks unchanged builds of the checked-in syscall Hello World and body and shared-contract edits of generated workloads. This follow-up makes actual versioned changes to the shipped package through Toolchain MCP and compares fresh and primed catalog routes.

The example writes its greeting via the pinned Linux syscall provider. The first edit changes the literal output to `Hello, LLMLang!\n` in a replacement body with the original provided contract and public interface. The change set rebases the binding using the exact prior implementation hash and removes the replaced function using its exact row content hash. The second edit republishes the syscall provider with an unused constant and pins the new provider version in the unchanged app. A stale expected provider version must cause a conflict before the valid update. This dependency edit adds an unused member and tests whether unrelated additions affect the observed result. A change to the used `write` contract would require different evidence.

```mermaid
flowchart LR
    P["Exact shipped app and dependency archives"] --> F["Fresh catalog"]
    P --> W["Catalog primed by verifying and building baseline"]
    F --> E["Apply same versioned edit per route"]
    W --> E
    E --> V["Verify and commit with recorded assumptions"]
    V --> N["Native x86-64 build"]
    N --> O["Compare stdout, process exit and full-device failure"]
```

Each route uses its own catalog. Priming and creation of the edit are outside the measured verify, commit and native stages. The five paired trials per edit use seeded route order and the same shared host with the two pinned CPUs. The OS page cache stays active. The oracle checks exact stdout and exit status on success and exit 1 for writes to Linux `/dev/full`, with empty stderr in both cases.

## Results

All 20 edited app runs passed both process outcomes. Each of the ten dependency edit routes also refused the stale pin. In every pair, the app's persisted function and binding tables and manifest had identical bytes. Published snapshot IDs and complete ELF hashes differed in all pairs. The runner remaps the generated Rust source path as in the prior native comparison. This run retains the exact observed artifact differences by digest. Their causes and section-level attribution remain open. Scope is Linux x86-64 and the two specified observations, with `ASSUMPTIONS_RECORDED` in the Toolchain report.

| Edit | Verification fresh / primed medians | Commit fresh / primed medians | Native build fresh / primed medians |
| --- | ---: | ---: | ---: |
| Greeting body | 785 / 554 ms | 458 / 462 ms | 912 / 940 ms |
| Unused dependency member | 655 / 684 ms | 559 / 634 ms | 970 / 955 ms |

![Paired stage times for the two edited shipped workloads](SHIPPED-EDIT-REPLAY-01/timings.svg)

Every line joins a fresh and primed sample for the same edit and stage. Verification on the greeting edit was faster in every primed pair. The dependency edit shows wider spread, including a fresh verify near 1.19 s and a primed verify near 1.09 s. Verification records zero verdict hits and misses in both cases, so the timing change has no observed proof verdict reuse. Each of the 20 native requests ran three Rust compiler events. This coverage supports performance measurements and behavioral agreement for these edit routes. It leaves native artifact reuse, equivalent binaries, and changes to a consumed dependency contract open. Keep the fresh and primed observations separate from the generated scalar benchmark that exercised actual solver reuse.

## Reproduce

Use CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5 with .NET 8.0.419, Z3 4.13.3 and Linux 6.18.64. The host was shared and other research jobs were active. The [ledger](SHIPPED-EDIT-REPLAY-01/evidence.json) includes every timing and compiler event, exact pinned fixture hashes, seed 413 and the executed server, compiler and wrapper digests. Use Matplotlib 3.10.8 for the plot. The SVG was parsed as XML and the Mermaid was inspected against the runner. GitHub rendering remains unverified.

```sh
fixture=research/toolchain-and-collaboration/RT-11/SHIPPED-EDIT-REPLAY-01
PYTHONHASHSEED=37 taskset -c 0,1 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > shipped-edits.json
python3 -B "$fixture/chart.py" "$fixture/evidence.json" timings.svg
cmp "$fixture/timings.svg" timings.svg
```
