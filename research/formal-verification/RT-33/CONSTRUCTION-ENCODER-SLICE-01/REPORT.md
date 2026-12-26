# RT-33 — Detached construction query encoder slice

Study: `vcg-08-paired-benchmark/c4` (partial, unchanged).

The [protocol](PROTOCOL.md) and exact scripts were fetched from the published PR head `c91c6ed946bcf14f424810521b204812eec44d78` and matched the preregistered scripts before measurement. The source being measured is the pinned `state_solver.rs` from `bc31783af0a3a690fe7b2d70046ba52172c9eb74` (SHA-256 in [raw.json](raw.json)). The first private compilation-only preparation caught a lifetime parameter in the extraction delimiter; the corrected extraction and source-identity check were published before any timing.

## Result

Both arms produced the exact 100- and 99-byte assertion blocks respectively, identical to the independently reconstructed expected queries of the [earlier ordinary record-certificate study](../RT-33-VCG-RECORD-CHECKER-PHASE.md). All twelve fresh-process observations survived the registered audit. The independent finite-domain oracle finds no violating U8 input for the non-strict comparison, and only zero for the strict comparison. No solver was called in this trial.

| Arm | Assertion bytes | First invocation, median [min, max], µs | Steady per-call process medians, median [min, max], µs |
| --- | ---: | ---: | ---: |
| items >= reserved | 100 | 8.668 [6.909, 10.766] | 2.263 [1.433, 2.691] |
| items > reserved | 99 | 9.341 [7.044, 10.884] | 2.424 [1.780, 3.181] |

Six process pairs, with alternating arm order; each process measured ten batches of 1,000 calls plus its first invocation. An invocation renders a single assertion query from a preconstructed JSON state job. The steady figures summarize six per-process medians, not 60,000 independent observations. The distributions overlap; the one-character difference is not established as a causal performance difference.

```mermaid
flowchart LR
    A["Preconstructed U8 JSON job"] --> B["Extracted stock argument and field substitution"]
    B --> C["Exact stock term rendering"]
    C --> D["Exact negated query formatting"]
    D --> E["100 or 99 byte wire"]
    E --> F["Independent byte / bounds audit"]
```

The timed region is the middle of this diagram, excluding JSON setup and audit; steady batches include allocation, formatting, output disposal and timer overhead. Linux 6.18.64 x86-64, Intel Xeon Platinum 8370C CPU @ 2.80GHz, processor affinity CPU 0 (lowest eligible). Rust 1.85.1 release profile / LLVM 19.1.7 and pinned third-party packages (see [observed lock](observed-Cargo.lock)). lscpu topology and cgroup v2 CPU quota were unavailable in this environment; no host isolation or fixed frequency was established. These are local observations on December 26, 2026 UTC; they are not matched host observations against the earlier RPC trial.

## Audit and replay

The [raw capture](raw.json) retains every first and batch elapsed duration, exact returned string and the generated/source/binary hashes. The [summary](summary.json) is derived from these values. Each of the five registered negative controls (swapped query, missing process, altered batch length, zero duration, changed source identity) was rejected; see [controls.py](controls.py) and [controls.txt](controls.txt).

From this directory using the pinned Rust compiler and a new local output directory:

```sh
python3 -B run.py /path/to/new/output
python3 -B audit.py /path/to/new/output/raw.json
python3 -B controls.py /path/to/new/output/raw.json
```

The harness selects exact source slices but is a different executable. It excludes proof wrappers, caches, whole-workspace preparation, RPC, solver communication, and all other rule shapes. Its first call is not a cold daemon; its repeated calls are not warm certificate replay. It does not measure independent encoding memory. It cannot partition earlier RPC elapsed time by subtraction, and does not establish an in-server native encoding span. **c4 remains open**; maintained matched instrumentation of actual synthesis, cold/warm replay, additional families and memory measurements are still required.
