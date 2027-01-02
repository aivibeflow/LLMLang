# RT-33 — Boogie 3.5.5 package identity and named verification replay

The [archive routes audit](../../research-management/RT-00/RT-00-VERIFICATION-ARCHIVE-ROUTES.md) distinguishes two Boogie versions. The [older Why3/Boogie named-goal study](RT-33-WHY3-BOOGIE-ADAPTER-2026-11-25.md) used Boogie 3.5.8. The later [paired scalar comparison](RT-33-NATIVE-VCG-PAIRED.md) and [Why3 differential](RT-33-VCG-WHY3-DIFFERENTIAL.md) identify Boogie 3.5.5 and retain the hash of its executable shim. The manifest, package bytes and installed managed entrypoint are separate parts of that dependency identity. This study connects the public 3.5.5 package to the installed tool and repeats the six named Boogie obligations that have a matched Why3 comparison.

## Package and runtime correspondence

```mermaid
flowchart LR
    A["Public NuGet 3.5.5 archive"] --> B["Compare two local archives and 48 extracted tool files"]
    A --> C["NuGet signature and content hash"]
    B --> D["BoogieDriver.dll declared in tool settings"]
    E["Archived shim identity and .NET host trace"] --> D
    D --> F["Replay six named obligations through shim and managed entrypoint"]
    F --> G["Compare emitted SMT queries and replay in pinned Z3"]
```

Archive identity, SDK content identity, host dispatch and named proof outcomes each supply a different link. The signature branch records the separate availability of revocation information.

| Layer | Observation |
| --- | --- |
| Public archive | `boogie.3.5.5.nupkg` contains 2,872,146 bytes. SHA-256 is `f3efd91c962f680a771285860ca7550d6304bf543c31d4eccc353dc45a4a0469`. The download's `x-ms-meta-sha512` matches the SHA-512 of the delivered bytes. |
| Nuspec | `Boogie`, version `3.5.5`, package type `DotnetTool`, declared source commit `d90c6c9ef7e0e244cef55ddd0557e28a1a1301d8`. |
| Local package store | Both cached archive files, the extracted nuspec and all 48 files under the tool payload tree match their archive counterparts byte for byte. The archive has 54 members including package metadata and its signature. |
| NuGet verification | SDK 8.0.419 reports a NuGet.org repository signature and exits 0. `NU3018` and `NU3028` record unconfirmed revocation for the repository signature chain and timestamp chain. |
| NuGet content hash | The SDK's `PackageArchiveReader.GetContentHash` reports the same content hash as local `.nupkg.metadata`. The local `.nupkg.sha512` sidecar differs from both this SDK content hash and the raw archive SHA-512. Its provenance remains unresolved. |
| Runtime dispatch | The shim hash agrees with both archived receipts. The .NET host trace shows it loading the same installed `tools/net8.0/any/BoogieDriver.dll` named by the package settings. The runtime is `Microsoft.NETCore.App 8.0.25` and both launch forms report Boogie `3.5.5.0`. |

The SDK API gives a package content identity distinct from the signed archive's raw bytes. This explains the difference between those two hashes. The unexplained sidecar value is recorded separately. No local tool store file was changed. A successful `/version` or an HTTP availability check alone would leave the archive and extracted payload unbound. Reinstalling could replace the installation being checked. The replay uses the existing store and checks its content directly.

## Named obligation interoperability

The runner reads the two archived receipts and exact six Boogie sources from LLMLang revision `d2b334e129dc8646e2e41bbe5727c3366ee2e4cd`. It checks the archived body procedure names and digests. For each source, both paths select one body procedure with `/proc:<name>`, use one partition worker and a five-second verification limit, and log the solver invocation by procedure. The initial SMT queries through the first `check-sat` agree byte for byte across the two launch paths. The same pinned Z3 independently replays each recorded query. For the three SAT queries, the script reads the integer input and evaluates the archived source arithmetic and contract in Python, including signed-I64 overflow.

| Cohort | Named Boogie result on both paths | Replay of first solver query |
| --- | --- | --- |
| Three reference bodies | One verified procedure and zero errors each | Three UNSAT queries |
| Three fault bodies | Zero verified procedures and one failed postcondition each | Three SAT queries with source-confirmed witnesses |
| Absent procedure name on a reference input | Exit 0, zero verified procedures and zero errors | No named solver log |

An exit code of zero therefore also occurs when the named obligation is missing. The replay checks positive named coverage and the result independently of process success. The original division control falls outside the matched Why3 cohort. This experiment repeats only the Boogie route and its first solver queries. It makes no additional claim about Why3 results, general translation soundness, timing, or production admission.

## Reproduce

Use CPython 3.12.14, the archived Boogie 3.5.5 shim and tool store, .NET SDK 8.0.419 with runtime 8.0.25, and the pinned Z3 4.13.3 executable and shared library search path on Linux x86-64. The [runner](BOOGIE-NUGET-355-01/check.py) records package member hashes, NuGet output, runtime identity, named first-query bytes and arithmetic witnesses in the [ledger](BOOGIE-NUGET-355-01/evidence.json). Package signer revocation observations depend on network and trust-store conditions. Identical verification environments and hash seeds 37 and 91 reproduce the recorded ledger. No timing samples are collected. The Mermaid source was checked against the recorded routes. Hosted rendering remains unverified.

```sh
study=research/formal-verification/RT-33/BOOGIE-NUGET-355-01
scratch=$(mktemp -d)
curl --fail --silent --show-error --location \
  --dump-header "$scratch/headers" --output "$scratch/boogie.3.5.5.nupkg" \
  https://api.nuget.org/v3-flatcontainer/boogie/3.5.5/boogie.3.5.5.nupkg
PYTHONHASHSEED=37 python3 -B "$study/check.py" \
  --package "$scratch/boogie.3.5.5.nupkg" --http-headers "$scratch/headers" \
  --shim "$BOOGIE" --dotnet "$DOTNET_ROOT/dotnet" --z3 "$Z3" --output "$scratch/evidence.json"
cmp "$study/evidence.json" "$scratch/evidence.json"
```
