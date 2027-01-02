# RT-11 — Byte-identical ordinary C shared-library rebuilds after a contract edit

**Study** `compiler-invalidation`, criterion `c2`. **LLMLang baseline** `3970ac7ac8e7a0e2df70bf5278aca3b5629460a8`. **Disposition** Exact native deliverable comparison. Ordinary compiler reuse remains unobserved.

[PLAN §3.2](../../../PLAN.md#32-incremental-analysis-and-invalidation) asks whether an ordinary compiler can skip applicable work, invalidate work that consumes a changed contract, and deliver the same result as a fresh build. The [earlier Rust archive replay](RT-11-CONSUMED-CONTRACT-NATIVE-ACTION.md) found full compiler execution on repeat, with path-bearing archive bytes. The [local package reuse experiment](RT-11-NATIVE-PACKAGE-REUSE.md) avoided compilation on matching requests through a separate research adapter. This study tests whether the ordinary C shared-library route recompiles even when a clean build can reproduce the entire delivered ELF and header byte for byte. [Preregistered scope](CONSUMED-CONTRACT-SHARED-LIBRARY-01/scope.md)

## Exact comparison

The reused fixture is a nullary I64 provider returning 41 under an unchanged provided Contract and implementation identity. The consumer's accepted call edits its exact required interval from [40, 41] to [41, 42] while retaining its own result guarantee [40, 42]. One ordinary C export exposes the existing consumer interface. Authoring verifies both valid cases. The caller implementation, required Contract and emitted Boogie query change. The same too-weak [40, 43] control returns UNKNOWN and the ordinary package commit refuses it. The provider operation, provided claim and callee implementation pin remain exact.

A clean catalog imports the edited provider and consumer packages. A second catalog builds the original pair first, imports the same edited packages and builds the edited request twice. The second edited request uses the same exact snapshot, target, artifact kind, optimization and runtime profile. The previously delivered ELF and header are still at their normal paths. An observer records every compiler invocation and passes its arguments through to the pinned compiler unchanged. A separate fresh process opens the resulting shared library and calls the exported symbol as a nullary signed 64-bit C function. The expected fixture result is 41.

~~~mermaid
flowchart LR
    A["Actual provider, exact caller and required Contract"] --> V["Verified package authoring"]
    V --> F["Fresh catalog builds edited snapshot"]
    V --> W["Primed catalog builds original then edited snapshot"]
    W --> Q["Exact edited request repeats with both files present"]
    F --> E["Compare full ELF and header, call C export"]
    W --> E
    Q --> E
    Q --> R["Count rustc and compare incumbent files"]
~~~

## Observed work and outputs

| Ordinary request | Native compiler invocations | Generated Rust bytes supplied | Full deliverables |
| --- | ---: | ---: | --- |
| Primed catalog, original snapshot | 1 | 26,282 | ELF and header match the edited builds |
| Clean catalog, edited snapshot | 1 | 26,282 | ELF 3,550,272 bytes, header 162 bytes |
| Baseline-primed catalog, edited snapshot | 1 | 26,282 | Exactly the clean ELF and header |
| Same edited request, incumbent files present | 1 | 26,282 | Exactly the incumbent ELF and header, both file inodes replaced |

The same complete ELF SHA-256 `c4c61811de4d316dd2ad32c45e3a6358296177a438004a09232901b193a144f4` and header SHA-256 `af481990a696822d486f88c6818264898dd8711b643e02e8cdf8ba8d780b6efd` occur in every row. There is no runtime or debug companion on this route. All four independent processes observe 41. The original and edited translation-unit digests differ, despite having the same lengths and delivered bytes. The edited source and compiler arguments agree across all three edited builds after replacing only private input/output path operands. Complete artifact bytes were compared without path rewriting. Seeds 37 and 91 give the same complete ledger.

The ordinary server creates a temporary artifact destination, lowers the package and invokes compilation before resolving the delivered path. The native compiler writes a fresh Rust translation unit and invokes the selected compiler, and the server publishes the staged header and ELF using rename. No incumbent output lookup is on this path. The observed replaced inodes agree with that source boundary. The separate verification journal records no build-verification event for this fixture, and the build response is `unchecked`. Verification before package publication still applies. [Ordinary build entry](../../../draft/src/server/lib.rs#L2604) · [Native compiler path](../../../draft/src/server/native.rs#L4604) · [Publication](../../../draft/src/server/lib.rs#L2701)

The exact repeat supplies a scoped opportunity to investigate avoiding one native action. All invocations still execute. The result identifies no admitted compiler reuse and therefore no false cache hit. It does not justify cross-contract reuse from equivalent ELF bytes. The earlier and later proofs apply to distinct required premises, and a prior delivery does not carry the later's applicability. The cost comparison counts compiler invocations and input bytes at the normal build boundary. The table reports the complete structural counts. No latency or production speedup estimate is inferred.

## Remaining test and reproduction

Criterion `c2` remains open. It needs a normal Toolchain artifact or compiler action reuse boundary with a supported action key and exact deliverable admission, then a matched clean replay that observes an actual skip and an actual invalidation of the consumed premise. An exact request match and a changed-dependency diff are both represented by these controls. A different tool profile or an unchecked cache aside changes the scope. The experiment changes no production API, verification gate or architecture decision. [ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md) · [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)

Run on Linux x86-64 with CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5, .NET 8.0.419 and the prior replay's Z3 4.13.3-1. The server built at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` has the same server, library and Cargo lock Git identities as the report baseline. The runner checks compiler, verifier and prior fixture digests before use. Set the usual verifier runtime variables for these executables. The diagram was checked against the actual request order. GitHub rendering was unverified. [Runner](CONSUMED-CONTRACT-SHARED-LIBRARY-01/run.py) · [Compiler observer](CONSUMED-CONTRACT-SHARED-LIBRARY-01/trace_rustc.py) · [Ledger](CONSUMED-CONTRACT-SHARED-LIBRARY-01/evidence.json)

~~~sh
study=research/toolchain-and-collaboration/RT-11/CONSUMED-CONTRACT-SHARED-LIBRARY-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" "$RUSTC" \
  > /tmp/rt11-consumed-contract-shared.json
cmp "$study/evidence.json" /tmp/rt11-consumed-contract-shared.json
~~~
