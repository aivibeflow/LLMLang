# RT-06 — Exact call dependencies across recursion and native imports

PLAN §3.1 asks how source occurrences map to the exact provider graph. The [guarded call replay](RT-06-SERVER-CALL-REPLAY.md) checks static pins and snapshot-resolved calls in the Toolchain. This follow-up checks a versioned recursive candidate and the real external and indirect calls of the maintained C callback fixture. It asks whether each binding supplies enough dependency information for invalidation and what to do when it cannot name the target.

[ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) establishes immutable implementation hashes and exact call references. The prototype uses typed SPG definition v1 and ordered lowering v1. It leaves current production acceptance of recursive source separate. The Toolchain path imports the published LLMLang archive, using language edition `2.5.8.1.1` and its original report and graph profile. The test binds the native archive bytes in its own receipt. The production import graph row names ABI, linkage and logical library.

```mermaid
flowchart LR
    S["Source call occurrence"] --> P{"Target kind"}
    P --> A["Exact pin or exact selected binding"]
    P --> N["Declared C import and ABI"]
    P --> U["Opaque indirect target"]
    A --> G["Compare caller and callee against independent inventory"]
    N --> G
    N --> R["Check import closure and real native behavior"]
    U --> F["Retain assumptions and decline exact target reuse"]
```

## Recursive candidate

The primary provider decrements a nonnegative integer and follows the selected provider until the zero case; the alternate provider returns the input plus two. One entry selects its first provider by binding. The other entry pins its first call to the primary provider. Before rebinding, both reach a self-edge in the primary provider. After rebinding, the selected entry goes directly to the alternate. The pinned entry still reaches the primary but its nested selected call reaches the alternate. A scalar caller hash cannot express that distinction.

For both entries and snapshots, exact reachable call instructions match an independent enumeration. The result, ordered events and bounded entry failures agree across 96 input and fuel choices per execution strategy, including direct and lowered execution with fuel 1 through 6. When the initial pin stays equal, comparing the old and new reachable closures independently identifies the one removed recursive edge and one new callee edge. Keeping the former or omitting the latter fails exact equality. An exact recursive group is explicitly refused by the tested lowerer. No production recursive admission rule is inferred.

## Native external and indirect calls

The Toolchain produces three expected callee and required-contract pairs from separately examined qualified source occurrences. For two of them, the callee has a graph edge to the native archive import. The third reaches a locally named feedback helper. A cold SQLite import reproduces the original graph rows, callee and import edges, required contracts and assumed verification boundaries. The maintained, independently compiled C tests pass in both catalogs with optimization disabled and enabled. The fixture exercises null and nonnull callbacks and ordered argument evaluation. These are observations of the supplied test archive and caller.

The callback through `c_invoke` has a visible source occurrence and an `unsafe_source` assumption, but no enumerable target or callee edge. The corresponding empty edge roster does not establish absence of calls. An ABI signature and an assumed live function permit a scoped attempt, while naming a concrete callee or a complete target set needs additional evidence. The native archive named in the graph provides two exact declared symbols. The machine ledger retains the actual archive SHA-256. A logical library name alone does not identify the bytes consumed by the linker.

## Invalidation implication

Reuse is sound within a declared input model only if the recorded action key covers each reachable dependency that can affect the requested observation. For an exact local pin, retain all nested selected bindings. For a selected interface, include the exact resolution inputs and a checked candidate set or conservatively include the possible targets. In the recursive prototype, compute a finite fixed point over the known graph and close over nested selected calls before deciding relevance. For native imports, include the artifact bytes, ABI, transitive native link context and applicable assumptions. Prefer recomputation when caller scope, linkage or callback target completeness is unknown. Checking actual execution under one supplied callback only covers that call and carries no general absence result. The [fresh versus primed Toolchain comparison](../../toolchain-and-collaboration/RT-11/RT-11-TOOLCHAIN-INVALIDATION.md) tests proof invalidation against cold checks for the guarded local profile. General recursive source correspondence, dynamic native resolution, production target-set coverage and incremental verification across this full cross-profile closure remain open.

## Reproduce

Use CPython 3.12.14, the locked Toolchain server built with Rust 1.85.1, and Linux x86-64 GCC 14.2 and Binutils 2.44. The [runner](CALL-DEPENDENCY-BOUNDARIES-01/run.py) reuses the native C callback suite and carries exact source, server and archive hashes. The [ledger](CALL-DEPENDENCY-BOUNDARIES-01/evidence.json) records the graph, two qualified native verification call tuples, the indirect scope, artifact identity and all recursive observations. Hash seeds 7 and 37 reproduce the categorical ledger. No latency was measured. The Mermaid flow was inspected against the runner. GitHub rendering remains unverified.

```sh
fixture=research/semantic-representation/RT-06/CALL-DEPENDENCY-BOUNDARIES-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > call-boundaries.json
cmp "$fixture/evidence.json" call-boundaries.json
```
