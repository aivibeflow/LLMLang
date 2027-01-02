# RT-06 — Guarded calls across provider rebinding

This PLAN §3.1 study checks whether the current Toolchain's source verification, object graph, and native lowering agree about two guarded calls. It uses LanguageVersion `2.5.8.1.1` at baseline `3a4c5ab8731b097006fc61433a699377cf48122f`. An **exact pin** identifies a callee implementation and the contract required at the call. A **selected call** uses a qualified interface name and resolves the provider in the current snapshot. [Accepted ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) establishes the immutable pinning rule. The experiment compares the pinned and selected forms admitted by the baseline Toolchain. Its finite edge inventory does not establish general source-to-SPG completeness.

Both callers branch on one Boolean; false selects a provider returning 7 and true selects a left provider initially returning 3. All providers and callers have the same public result bound, `0 <= result <= 10`. Revision two binds the left interface to a provider returning 4. Revision three inserts an unreferenced immutable row. The reference enumerates both Boolean inputs and derives each caller's expected edges from the direct pins and the separately specified selection for each revision. Every stage uses full workspace verification and commit. A fresh consumer imports each resulting package and attempts a C shared-library build. A second native test reconstructs both caller bodies with explicit pins to exactly the provider implementation hashes in the verified graph.

```mermaid
flowchart LR
    S["Guarded source and workspace binding"] --> V["Full source verification"]
    S --> G["Snapshot object graph"]
    V --> P["Commit and fresh package import"]
    G --> O["Compare with enumerated edges"]
    V --> O
    P --> N["Native build of original package"]
    O --> M["Explicit-pin counterparts"]
    M --> E["Execute both Boolean inputs"]
```

The native paths answer different questions. The original package tests end-to-end preservation. The explicit-pin route tests the expected branch behavior once the selected providers are materialized as immutable pins.

| Revision | Verified call edges and object callee edges | Explicit-pin native results for true, false | Original package native build |
| --- | --- | --- | --- |
| Base | Both callers refer to the original left and right providers | Pinned 3, 7. Selected counterpart 3, 7. | `BuildFailed`, Rust E0308 |
| Left provider rebound | Only the selected caller's left edge changes | Pinned 3, 7. Selected counterpart 4, 7. | `BuildFailed`, Rust E0308 |
| Unreferenced row inserted | Both callers retain their post-rebind edges | Pinned 3, 7. Selected counterpart 4, 7. | `BuildFailed`, Rust E0308 |

All 12 caller–callee–required-contract tuples and 12 object callee edges match the corresponding reference entries. Both caller rows and their content hashes stay equal through all three revisions. This demonstrates why the selected edge needs snapshot-bound context even when the caller row is unchanged. All 12 explicit-pin native calls agree with the reference. The original package publishes and imports successfully but the native lowering uses a `Result<i64, LlmlangError>` at a site expecting `i64`. The evidence therefore supports source verification and graph lookup for this scope, and records a native preservation failure for qualified guarded calls in this fixture.

The [guarded SPG study](RT-06-SPG-GUARDED-DEPENDENCY-DISCOVERY-2026-11-25.md) independently covers 2,325 finite may-dependency requests. Its archived JSON reproduced byte for byte. Samples alone missed a feasible target in 1,310 requests, while treating an unknown Boolean as false missed one in 420. Full static extraction conservatively included extra edges in 2,090 requests. That model carries typed guarded occurrences. The server replay compares aggregate callee identities and exact required contracts. A build cache can use the current snapshot and required-contract bindings for this verified slice, or fall back to full revalidation for uncertain coverage. Dynamic dispatch, recursion, external calls, arbitrary guards, source occurrence inventories and incremental recomputation against full verification remain open.

## Reproduction

Use the exact baseline to build `draft/build/server/Cargo.toml` with `cargo build --locked`. The replay used CPython 3.12.14, rustc 1.85.1, .NET SDK 8.0.419, Boogie 3.5.5 and Debian Z3 4.13.3-1. Set `DOTNET_ROOT`, `BOOGIE`, `Z3`, and any required shared-library search path for the server. The [runner](SERVER-CALL-REPLAY-01/run.py) records the kernel, server and runner digests. Run against a disposable scratch directory with local daemon support and a native x86-64 linker. No timing is reported because the experiment compares identities, verdicts and values.

```sh
runner=research/semantic-representation/RT-06/SERVER-CALL-REPLAY-01/run.py
PYTHONHASHSEED=7 python3 -B "$runner" "$LLMLANG_SERVER" > replay.json
PYTHONHASHSEED=37 python3 -B "$runner" "$LLMLANG_SERVER" > replay-repeat.json
python3 -B "$(dirname "$runner")/compare.py" replay.json replay-repeat.json
```

Both hash seeds produce identical observations after excluding the six fresh publication receipt IDs. The [comparison script](SERVER-CALL-REPLAY-01/compare.py) removes only those fields. The [machine-readable observations](SERVER-CALL-REPLAY-01/evidence.json) include the three published snapshot IDs, graph rows, compiler diagnostic class, and explicit-pin counterparts. The diagram was checked against the runner's control flow. GitHub rendering remains unverified.
