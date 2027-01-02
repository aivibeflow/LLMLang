# RT-06 — Native link inputs under retained and cold Toolchain state

[PLAN §3.1](../../../PLAN.md#31-semantic-dependency-model) compares Toolchain dependency integration with full recomputation. The [guarded call replay](RT-06-SERVER-CALL-REPLAY.md) tests pins and selected interface bindings. The [warm-versus-cold verification study](../../toolchain-and-collaboration/RT-11/RT-11-TOOLCHAIN-INVALIDATION.md) checks exact obligations with alternating hosts. The [recursive and callback replay](RT-06-CALL-DEPENDENCY-BOUNDARIES.md) identifies a known recursive closure and one opaque possible target class. This experiment changes a declared static C archive with no change to the LLMLang manifest, source or conditional verification subject, and compares recomputed native outputs in retained and newly imported catalogs.

## Exact scope

One package declares a Linux x86-64 System V function imported from a static archive and exports one scalar caller. The test builds two ordinary archives under one logical name. Both implement the exact same symbol, type and calling convention. They add 31 or 47 to a test input, with a finite input range from −16 to 16. The public imported contract is deliberately empty. Its assumption record makes no claim that the two providers return equal values. The difference tests what verification applies to and what native artifact inputs must identify.

```mermaid
flowchart LR
    A["One immutable caller and native import declaration"] --> V["Read exact edge and conditional verification scope"]
    P["Selected physical C archive and target"] --> N["Recompute native link"]
    A --> N
    R["Retained and independent cold catalogs"] --> V
    R --> N
    N --> O["Check every admitted C ABI output"]
    V --> K["Include observed physical inputs in action applicability"]
    O --> K
```

The runner imports the identical immutable snapshot into fresh SQLite catalogs for both provider states and keeps one additional catalog primed across the provider change. It checks exact caller/callee, required-contract, import and assumption identities. Both catalog types then invoke the normal link at O0 and O3 for the same exact archive assignment. Each run compares every native output against its independently enumerated arithmetic expectation.

All eight linked executions agree with their build-profile reference on all 264 checked calls. For each optimization, the retained and cold catalogs agree on the new archived provider's results as well as the old provider's results. Every one of the 33 results in the old range changes when the physical archive changes. The source graph, named ABI/import report, caller and exact conditional proof tag are identical across the two assignments. The externally recorded archive digests distinguish the link inputs. Both verification reports retain `ASSUMPTIONS_RECORDED`. The C library's behavior is outside the stated public clause set.

## Dependency policy by covered profile

| Profile | Full-comparison evidence and conservative policy |
| --- | --- |
| Exact local pin | Guarded source and cold recomputation agree on the exact calls and obligations. Keep the pinned provider and all reachable dependencies; an unrelated row need not invalidate the caller. |
| Snapshot-resolved interface | In the paired verification trials, changed current bindings refresh the relevant obligations. Store selection inputs and current exact provider. The earlier guarded mixed fixture still fails its original qualified native lowering and only its explicit-pin native counterpart runs. |
| Recursive selected target | The candidate model independently enumerates the reachable active group and finds a nested rebind despite the same first pinned edge. Use fixed-point closure for known groups. The tested exact recursive native lowering refuses some groups; there is no general production recursive reuse claim. |
| Declared static native import | Full linking on either catalog matches for the same exact archive. The proof tag alone can survive a changed archive because it is conditional. Include declared ABI, exact resolved archive, environment/link configuration and applicable proof assumptions when reusing a native result. |
| Opaque callback and incomplete resolution | The separate callback test has an executable caller and a recorded assumption, with no enumerable target edge. An empty graph projection cannot justify a claim of no dependencies. Use conservative recomputation or explicit target-set evidence. |

Inside a fixed admitted profile, an exact reusable result requires a deterministic action over the same relevant inputs and a receipt whose subject and premises apply in the current context. Holding just the declared caller and import identities fixed does not hold the native inputs fixed. An exact closure can conservatively miss reuse when two archived libraries are behaviorally equivalent for the relevant observation. Transfer in that case needs explicit equivalence and proof or test evidence. Dynamic native resolution, arbitrary callback target completeness, the verified source-to-machine correspondence and full distributed action closure remain open.

## Reproduce

Use Linux x86-64, CPython 3.12.14, GCC 14.2.0, Binutils 2.44, and the locked Toolchain test executable at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with Rust 1.85.1 and the Boogie/Z3 pair used by the [guarded replay](RT-06-SERVER-CALL-REPLAY.md). The [runner](NATIVE-INPUT-RECOMPUTATION-01/run.py), [provider source](NATIVE-INPUT-RECOMPUTATION-01/provider.c) and [ledger](NATIVE-INPUT-RECOMPUTATION-01/evidence.json) bind exact inputs and records. The hash-seed replay checks output, graph, import and assumption identities; fresh native artifact byte identities may depend on the build workspace. No timing was measured. The Mermaid flow was checked against the independent fresh and retained routes. Hosted rendering remains unverified.

```sh
fixture=research/semantic-representation/RT-06/NATIVE-INPUT-RECOMPUTATION-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > native-recomputation.json
```
