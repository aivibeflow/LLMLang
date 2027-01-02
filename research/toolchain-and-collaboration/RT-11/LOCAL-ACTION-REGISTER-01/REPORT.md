# RT-11 — Local action register against fresh native delivery

**LOCAL-ACTION-REGISTER-01 · [build-action-authority/c2](../../../research-management/registry/stage-3.json) · Open.**
A request-only cache would serve a stale library after a transitive C
header edit. The local reference register distinguished the edit and
returned exact bytes on every allowed hit. No remote admission was exercised.

## Route and decision boundary

At b3c485a19078af0482d7580e595b808df4476f01 the five files in the
[route audit](../RT-11-CURRENT-BUILD-ROUTE-BOUNDARY.md) match its
92b6a902e0b8005b3ae7ff07ba16d696de6dd718 tranche. The strict
[Build request](../../../../draft/src/server/lib.rs#L3215-L3233)
selects a committed snapshot. The [compiler](../../../../draft/src/server/native.rs#L4604-L4698)
stages archives and invokes local rustc. The server publishes the
result after compilation. HTTP permission to request this build confers
no authority to publish a remote result. No maintained offer or lookup
was found on this route. The [earlier external cache](../RT-11-ACTION-BAZEL-CONSUMER.md)
answers a different question.

~~~mermaid
flowchart LR
  P[Exact packages] --> M[Local MCP build]
  C[C source and delta.h] --> A[Installed archive]
  A --> M
  M --> T[Staged Rust and archives plus compiler and link observations]
  T --> K[Reference key]
  M --> O[ELF and header]
  O --> R[Baseline register]
  K --> R
  R --> G[Policy and inventory check]
  G --> F[Compare with fresh local files]
~~~

The reference decision happens **after** discovery and compilation.
There is no substitution into the Toolchain and no compilation saved.

## Action classes and representation

* For these fixed packages and profile, lowering, C preparation,
  archive selection and optimized link were repeatable by content in
  paired trials. Rust changed with the consumed contract. The optimized
  ELF stayed equal. The header edit changed the staged library and ELF.
  Generated paths, timing and proof records are state dependent. The
  [unoptimized profile](../RT-11-UNOPTIMIZED-SHARED-ELF.md) is path
  sensitive and excluded. Executable debug companions and extra runtime
  providers would require different output inventories.
* [Producer](run.py) hashes sorted compact JSON using SHA-256. The weak
  key covers the request. The larger key adds both package file trees
  by relative path and digest, ordered components, host, actual server
  and named helper binaries, driver bytes, compiler environment and
  argv, SysV ABI, emitted Rust, C dependency file inputs, installed
  archive and all three staged archives. The edition belongs to the
  package, distinct from component order and tool identity. Whole trees
  include incidental proof metadata and may cause unnecessary misses.
  Version 2 advances both coordinates and the exact required interval
  from [40,41] to [41,42] as in the [fixture](../STATIC-IMPORT-CONTRACT-01/REPORT.md).
* The [driver](driver.py) runs real rustc with fixed PATH and LC_ALL.
  Each build recorded 56 external file identities from read-only opens
  and successful execs, including linker, startup objects and libraries.
  Raw linker arguments retain transient paths. The key uses compiler
  arguments with stage and output placeholders, relative C paths and
  derived dependency contents. It omits raw linker argv, transient
  objects and procfs. GCC preparation flags are fixed by the helper and
  runner, outside the key. This trace cannot establish hermeticity,
  negative lookups, immutable reads, server/helper environment closure
  or exact linker choice before execution. C dependency discovery uses
  -MD. The server sees the resulting archive, not the upstream header.
* [Register](register.py) trusts in-process state. It permits local
  first publication only, checks current writer and reader, generation,
  exact order, subject and both output digests. Policy is mutable and
  rechecked independently of content. Reversal is a reference policy
  input only. There is no edit to the real component registry. No
  credentials, signatures, transport or distributed atomicity are modeled.

## Observations and costs

[First](first.json.gz) and [clean](clean.json.gz) each compare five
pairs of independent daemon builds. All 10 pairs matched on key,
ELF and header digests. Both exports returned 41 and 8 respectively,
except the four builds with DELTA 9 where the latter returned 16.
All 20 receipts were unchecked with empty build proof journals.
Required workspace commit checks ran once during fixture preparation.
No explicit verify_workspace, repeated authoring on replay or proof
cache inference entered these decisions.

| Fresh candidate against baseline | Request key | Reference result per series | Fresh bytes |
|---|---|---|---|
| Repeat | same | hit | equal |
| Consumed edit | different | miss | equal |
| delta.h edit | same | miss | ELF differs |
| Driver comment | same | miss | equal |
| C to C.UTF-8 | same | miss | equal |

Among four weak matches per series one would be false. Across both
series the register gave 0 false returns in 6 hits including two
incumbent rechecks per series, 8 changed-action misses, 8 policy denials
and 8 rejections for missing header, foreign ELF, corrupt header or
wrong subject. Unauthorized fresh publication and overwrite failed.
Equal deliverables after three changes illustrate conservative misses.
No production remote rate can be estimated.

[Costs and chart](costs.txt) list pair sums in ms for C preparation,
instrumented RPC and whole arm, then lookup microseconds in receipt
order. Successful series took 22.94 and 18.86 s, including setup within
the runner. A [failed setup](setup.json.gz) took 1.23 s before any
build because the restricted PATH omitted required verifier tools.
The total across those attempts was 43.03 s excluding server compilation
(about 98 s), analysis and publication. Lookup times exclude discovery,
key construction and comparison with fresh delivery. Ordered runs,
tracing, shared host caches and one machine preclude speedup inference.

## Reproduction and review

[Protocol](protocol.md) published and branch checked at
f1b56f6b10bda786fe10b857f688cb079e1eb498. Initial setup used
8e47102dd05e001ddafb15c28ba0d17e27a360e0. First success added the
author environment and retained packages. Clean instrumentation
amendment published and checked at 19d0d54e0ac40d20024884bdbaf03e91c236ff88
before detached replay using the same server and authored inputs.
The [oracle](audit.py) independently encodes keys, checks the call,
compiler and linker selection, pair inventories, arithmetic and decisions,
and rejects dropped, duplicate, stale, wrong-request and flipped evidence.
GNU sha256sum independently read both delivered files on clean replay.
Hashes of external files and package trees remain observation inputs.
Receipts preserve digests in place of full ELF files. The oracle checks
the ld -l name separately from the actual opened archive pathname.

Use Linux x86-64, Python 3.11+, Rust 1.85.1, GCC 14.2, binutils 2.44,
strace with child tracing, locked dependencies and normal server verifier
environment. Use a new scratch directory and keep its author path for
subsequent runs. Recreated server paths and package metadata may change keys.

~~~sh
d=research/toolchain-and-collaboration/RT-11/LOCAL-ACTION-REGISTER-01
git diff --exit-code 92b6a902 b3c485a1 -- draft/src/server/{lib,main,http,native,c_abi}.rs
python3 -B "$d/audit.py" "$d/first.json.gz" "$d/clean.json.gz" | cmp "$d/costs.txt" -
out=$(mktemp -d)
cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server --target-dir "$out"
timeout 180 python3 -B "$d/run.py" "$out/debug/llmlang-server" "$out/local.gz" "$out/author"
python3 -B "$d/audit.py" "$out/local.gz"
~~~

Keep c2 open. Require maintained pre-hit discovery or a hermetic worker
image, authorized independent producer identity with revocation, current
registry admission and atomic complete publication. Then test an actual
remote hit without recompilation, rerun all mutations including missing
dependencies against a primed entry, and compare delivered files with
a clean build. No change to ADR-019, product or verification gates.
