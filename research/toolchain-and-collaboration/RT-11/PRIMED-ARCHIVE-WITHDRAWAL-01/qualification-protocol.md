# RT-11 · PRIMED-ARCHIVE-WITHDRAWAL-01 · prerequisite qualification

Stage 3 compiler-invalidation/c2 remains open. This is a prospective
budget amendment to the [protocol](protocol.md) after the recorded
[offline failure](REPORT.md). It preserves the original result and
decision rule. Reference tree 58a180fd0d417ba07ec6fd048cd21878bca1366d.
Dependency preparation is operational setup. The formal qualification
and new server budget require prior publication on PR #1098.

## Frozen inputs

Follow the [server setup](../../../../draft/build/server/README.md)
and [CI](../../../../.github/workflows/llmlang-server.yml) on Linux
x86-64 with Python 3.12, Rust and Cargo 1.85.1, GNU binutils including
objcopy and a C compiler. Select SDK 8.0.428 within CI's 8.0.x using
the [previous RT-11 version](../ORDINARY-COMPILED-ACTION-BOUNDARY-01/REPORT.md).
Keep isolated Cargo, NuGet, pip and .NET state in a new directory.
Use the available Rust installation read-only. No global installation,
alternate mirrors, floating upgrades, verification bypass or paid CI.

* Fetch the [server lock](../../../../draft/build/server/Cargo.lock)
  with cargo fetch --locked --manifest-path draft/build/server/Cargo.toml
  from crates.io. Verify each cached registry archive against the exact
  name, version and SHA-256 from the lock. Require all 140 plus successful
  offline locked Cargo metadata resolution. Lock SHA-256
  ea9db76288df58b696d713508d2745c8d8a7d12e8b1469bfe78a54035547f6aa.
* Microsoft .NET 8 release metadata at
  https://dotnetcli.blob.core.windows.net/dotnet/release-metadata/8.0/releases.json
  must identify the SDK 8.0.428 linux-x64 tar.gz. Verify its SHA-512
  before extraction. Accept the official builds.dotnet.microsoft.com
  or dotnetcli.blob.core.windows.net copy of the same exact object.
* Use [NuGet Boogie 3.5.5](../../../formal-verification/RT-33/RT-33-BOOGIE-355-NUGET-REPLAY.md)
  from https://api.nuget.org/v3-flatcontainer/boogie/3.5.5/boogie.3.5.5.nupkg
  with SHA-256 f3efd91c962f680a771285860ca7550d6304bf543c31d4eccc353dc45a4a0469.
  Install using dotnet tool install Boogie --version 3.5.5 with an
  isolated tool path and only the verified local NuGet package source.
* Use https://pypi.org/pypi/z3-solver/4.13.3.0/json to select the
  Linux x86-64 wheel from files.pythonhosted.org. Check the PyPI
  SHA-256 before local pip installation with --no-index --no-deps.
  SDK and wheel checks share their respective publisher metadata.

## Gate and time limits

~~~mermaid
flowchart LR
    C["Locked offline Cargo metadata"] --> Q["All prerequisites qualified"]
    V["Verified SDK, Boogie and Z3"] --> Q
    Q --> B["One separately authorized offline build"]
    B --> R["Original paired trials and audit"]
~~~

Cap preparation at 900 seconds including discovery and downloads.
Allow one fetch per published object per official route, up to 180 s
each, no Cargo network retries. A transport failure may leave partial
files. Exclude those files. No build or RPC during preparation.

After publication, allow a single 120 s offline qualification pass.
Record platform, resolved paths, versions, file hashes, lock comparison,
metadata exit and elapsed times. Independently recompute digests with
GNU sha256sum or sha512sum and inspect the installed package versions.
Require rustup which rustc to resolve the selected compiler, cargo and
rustc 1.85.1, dotnet --version 8.0.428, boogie /version 3.5.5.0,
z3 --version 4.13.3, resolved cc, ar, ld, objcopy and sha256sum, and
no system fallback for librtprobe.a with LIBRARY_PATH unset. Any missing
input, version or digest mismatch, unresolved metadata, timeout or
nonzero exit blocks the build. Record the first failed gate and any
independently available checks. No retries or substitutions.

Only after the gate passes and the main thread confirms publication
and execution, budget one new 900 s locked offline debug server build
in a fresh target directory at 023c590405e6527689e015389b48e3b2ae882f51.
Require the published [runner](run.py) and [audit](audit.py) bytes and
the [schedule](schedule.json) from protocol commit
d0fb715da990e7771cbad0451f77566bc80883d5. Run one 300 s series and one
300 s clean replay sharing that binary, preserving the original per-call
limits and all controls. Allow 120 s for one audit. No retries. Keep
preparation, qualification, build and study costs separate. No inference
about native reuse follows from setup success or failure alone.

## Offline gate entry point

The [qualification script](qualify.py) takes the isolated directory and
a new JSON receipt path outside the checkout. Run from the clean root
of the published qualification revision with assertions enabled. Use a
dedicated environment with CARGO_HOME set to the isolated cargo folder,
DOTNET_ROOT to sdk, DOTNET_CLI_HOME to dotnet-home and NUGET_PACKAGES to
nuget. Disable .NET telemetry and workload update notifications. Put
sdk, boogie, solver/bin and the selected Rust tools on PATH. Keep the
official SDK as sdk.tar.gz, the NuGet package and wheel under their
published names at the isolated root, the SDK unpacked under sdk, the
Boogie tool under boogie and the pip target under solver.

~~~sh
d=research/toolchain-and-collaboration/RT-11/PRIMED-ARCHIVE-WITHDRAWAL-01
python3 -B "$d/qualify.py" "$isolated" "$isolated/qualification.json"
~~~

Pin the SDK SHA-512 to
`33212bb99a2bf003973d41106c7e8fe94208a12958ff601d4a476be379403c85a7dc9183a6ec64dfb44ded7102965be09f35add1758e68e9251bae7891d7b7bf`
and the z3-solver 4.13.3.0 manylinux x86-64 wheel SHA-256 to
`794843e4946ade1561e40a75ffc1163b45d36b493fd6cc269ad1d6a65bddb8e5`.
These are publisher metadata pins selected during setup. Compare all
48 Boogie tool payload files and the installed Z3 executable to archive
bytes. Require a complete receipt with qualified true and exit zero.
A missing or interrupted receipt is unavailable. Qualification covers
local availability only. A successful version query cannot establish
verification or build behavior.
