# RT-01 — Shipped length API migration under a common native oracle

[PLAN §7.1](../../../PLAN.md#71-performance-and-scalability) asks for matched build, edit and migration workloads. The shipped [syscall Hello World](../../../draft/examples/0009-syscall-hello-world/) is a small package with a native entry point, an exact provider closure, and visible success and failure behavior. Its history changes two calls from `builtin::len` to `slice::len`, moves the provider versions, and preserves the entry's signature and contract hashes. This complements the [T04 business-rule edit](RT-01-MATCHED-SCALAR-BUILDS.md), which deliberately changes a public result.

## Comparison boundary

Use the three exact exported directories from the parent of [the migration commit](https://github.com/aivibeflow/LLMLang/commit/3030a92c533500fd02012a62acadc0a19cf3994d) and from that commit, 147 files per version. Each route starts an isolated in-memory Toolchain service on Linux x86-64 and imports builtin, syscalls and the application. The **historical** daemon is built from the parent revision that shipped the old API. The **later** daemon is the same pinned test binary used for the scalar comparison. Import success establishes archive readability and exact snapshot identity. Native build and process execution check separate layers.

```mermaid
flowchart LR
    A["Shipped pre-migration archive"] --> H["Parent Toolchain"]
    A --> L["Later Toolchain"]
    B["Shipped post-migration archive"] --> L
    H --> O["Shared Linux process oracle"]
    L --> O
    L --> R["Retired builtin: build refusal"]
    P["Authored C++, Rust and Go length edits"] --> O
```

The successful rows use one running process per output condition. The independently specified observation is a literal 14-byte message including its newline, empty stderr and exit 0. When stdout points at Linux `/dev/full`, the expected result is empty stderr and exit 1. The test exercises a real failing sink. It samples neither partial write nor interrupted write schedules.

| Route | Archive or source condition | Observation |
| --- | --- | --- |
| Historical LLMLang | `builtin::len`, builtin 0.4.21, syscalls v6.12-28 | Exact snapshot import, native build and both process checks pass |
| Later LLMLang | Same archived closure | Exact snapshot import, then `MissingImplementation` for retired `builtin__len` |
| Later LLMLang | `slice::len`, builtin 0.4.22, syscalls v6.12-29 | Exact snapshot import, native build and both process checks pass |
| C++17, Rust 2021 and Go | Three authored local length-wrapper replacements | Each before/after pair passes both process checks |

Eight successful artifacts per replay yield 16 process observations. The older, still readable LLMLang package keeps the same signature and provided-contract hashes through migration, while its implementation hash, dependency snapshots and application snapshot change. This illustrates a reproducibility choice. Retain the historical Toolchain for historical rebuilds, or migrate callers and check the new closure and behavior. Using the current compiler for the old archive reaches an explicit unsupported operation. The design can preserve readability while constraining build replay to the applicable tool.

The matched C++, Rust and Go edits switch from a local wrapper to the language's normal size/length operation. They are authored controls with native compiler entry points, with no claim about a migration in those ecosystems. The experiment samples one project and two sink states. It establishes no generic migration cost, cross-version contract proof, portability, or speed difference. We report categorical outcomes and use the table rather than a timing chart.

## Reproduction

Use the historical Toolchain tree at `4974ba56a5b1b61172349c66a8053b6b13cae845` and the later server tree as pinned at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. Build each with its locked manifest, Rust 1.85.1 and a separate Cargo target directory. Replay on Linux with CPython 3.12.14, kernel 6.18.64 in the recorded run, GCC/G++ 14.2.0, Rust 1.85.1, Go 1.27.5, Boogie 3.5.5 and Z3 4.13.3-1. For the provider and verifier setup see the [T04 qualification](RT-01-T04-NATIVE-QUALIFICATION.md). Fresh builds may produce different binary digests. Compare the archive manifests, application identities, refusal and process observations separately from the tool executable identities.

```sh
CARGO_INCREMENTAL=0 cargo build --locked --manifest-path \
  "$HISTORICAL_TREE/draft/build/server/Cargo.toml"
CARGO_INCREMENTAL=0 cargo build --locked --manifest-path \
  "$LATER_TREE/draft/build/server/Cargo.toml"
fixture=research/language-design/RT-01/SHIPPED-LENGTH-MIGRATION-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$HISTORICAL_SERVER" "$LATER_SERVER" \
  /usr/bin/g++ "$(command -v rustc)" "$(command -v go)" > migration-37.json
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$HISTORICAL_SERVER" "$LATER_SERVER" \
  /usr/bin/g++ "$(command -v rustc)" "$(command -v go)" > migration-91.json
cmp migration-37.json migration-91.json
```

The [runner](SHIPPED-LENGTH-MIGRATION-01/run.py) and [receipt](SHIPPED-LENGTH-MIGRATION-01/evidence.json) retain exact tool and fixture digests, archive identities and all outcomes. The Mermaid diagram was checked against the actual branches. Hosted rendering was not checked.
