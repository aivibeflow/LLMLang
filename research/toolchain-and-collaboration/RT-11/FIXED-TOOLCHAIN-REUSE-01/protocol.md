# RT-11 · Native compiler reuse on a fixed Linux toolchain

Prospective experiment FIXED-TOOLCHAIN-REUSE-01, base
`aa6074dbf2ea2333acca53531f2267a66abe8d3c`.
[Stage 3 compiler-invalidation/c2](../../../research-management/registry/stage-3.json)
stays open. No proposed change to [ADR-019](../../../../draft/adr/019-bidirectional-native-library-abi.md)
or [ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md).

> Exercise compiler reuse after an edit to a consumed dependency contract. Compare artifacts, invalidated actions and cost with a fresh build and explain every false hit or avoidable miss.

## Question and boundary

Can the maintained [Linux backend](../../../../draft/src/server/native.rs)
reuse a complete rustc cdylib action after a consumed edit, including
switches back and forward between two published versions?
The [prior study](../PRIMED-ARCHIVE-WITHDRAWAL-01/QUALIFIED-REPLAY.md)
found a compiler launch on every delivery. This trial adds
[server admission](../../../../draft/src/server/native/shared_action.rs),
real version reversals and an independent launch journal. The first
novel edit must invalidate one whole action. The rollback must reuse
the previously compiled original. Redo must reuse the edited action.
An immediate repeat alone cannot pass.

~~~mermaid
flowchart LR
  S["Snapshot and exact call"] --> L["Lower and stage current archive"]
  L -->|missing| F["BuildFailed before lookup"]
  L -->|resolved| K["Source, flags and staged library bytes"]
  K -->|hit| M["Restore private ELF bytes"]
  K -->|miss| C["Observed rustc launch"]
  C --> M2["Retain successful ELF and mode"]
  M2 --> P["Publish ELF and generated header"]
  M --> P
  P --> A["Compare with fresh daemon and invoke both exports"]
~~~

The cache does not skip validation, call resolution, header generation
or native archive processing. The unit counted is a single generated
translation unit including linking. This experiment makes no claim of
function-level incremental codegen, cross-process persistence, proof
reuse, arbitrary toolchain changes, concurrent hit rates or speedup.

## Inputs and decisions fixed before collection

Use the exact published tree for all inputs, including the [fixture](../STATIC-IMPORT-CONTRACT-01/fixture.json)
(versions 1 and 2), [authoring harness](../ORDINARY-COMPILED-ACTION-BOUNDARY-01/run.py),
[static export, archive and probe helpers](../PRIMED-ARCHIVE-WITHDRAWAL-01/run.py)
and [ordered schedule](schedule.json). The caller names the provider
implementation and required contract. Change the required range from
40–41 to 41–42 while keeping provider result 41, provided guarantee,
unused declaration and exported interface constant. Check both package
table sets, exact caller bodies and verified calls using the prior
[receipt checker](../PRIMED-ARCHIVE-WITHDRAWAL-01/audit.py). Status on
the actual build remains unchecked. Reject a missing binding witness.

Each pair starts with the same long-lived warm daemon, then a new
empty daemon and separate state directory. Both enable the same cache
and use relative `package.rs`. A development build without optimization
exposed temporary source paths in the default backend ELF. Comparing
against that different compiler invocation is outside this trial.
Fresh imports the selected packages and independently prepares each
present C archive. Compare complete ELF and header bytes before
advancing. Preserve receipts, GNU digests, header bytes, archived
inputs, requests and responses, timing events, launch source, flags,
staged archive bytes, old file descriptors and subprocess probe output.

| Pair | Selected version and input | Warm | Fresh |
| --- | --- | --- | --- |
| Prime | 1 A | Miss | Miss |
| Edit | 2 A | Miss | Miss |
| Rollback | 1 A | Hit | Miss |
| Redo | 2 A | Hit | Miss |
| Repeat | 2 A | Hit | Miss |
| Withdraw | 2 absent | Refuse | Refuse |
| Recover | 2 B | Miss | Miss |
| Repeat B | 2 B | Hit | Miss |

The [observer](observe.py) logs each package invocation before exec of
the same rustc. Compare the normalized compiler command, source bytes
and staged library digests of misses with their fresh counterparts.
Ignore only server-created staging and output paths. Require the new
caller symbol and stable provider symbol in source, unchanged staged
archive through edit and changed archive with identical source at
recovery. Reconstruct each journal key from the state path and the independently observed compiler program, length-framed arguments, source and staged archive bytes. Require matching action history for every hit. The prior
warm file must remain unchanged and callable after refusal, with no
fresh delivery. Require probes [41, 8] for A and [41, 16] for B.
The retained warm file is never evidence of a successful new build.

Pass only if each complete series satisfies [audit.py](audit.py),
including negative controls switching the edit request, adding a
launch, replacing a miss event, replacing a refusal, substituting a
stale probe and substituting a stale product. Require three warm and
seven fresh launches, four warm hits and two refusals per series.
A stale delivery, missing refusal, false hit, avoidable miss or byte
mismatch falsifies the corresponding prediction. Preserve all failures.
For every discrepancy reconstruct the first differing source, flags,
archive, admission or publication event, and mark unresolved attribution
explicitly. Missing prerequisites, inconsistent records, timeouts and
failed controls are inconclusive. No exclusions, substitutions or retries.

Report archive preparation, RPC, key, restore, miss and nested rustc
nanoseconds by pair and arm, setup and total separately. Never add
nested intervals. Include observer overhead in compiler time. Fixed
warm-first order, shared host caches and two series of one graph
support descriptive costs only.

## Execution budget and reproduction

Only after the coordinator confirms the exact full SHA is reachable
on the shared branch, use a clean detached checkout at that SHA and
a new absolute output directory outside it. Record the ref, SHA, tree,
tool paths, versions and digests, command transcript and exit statuses.
Use Linux x86-64, Python 3.12, Rust/Cargo 1.85.1 (actual binaries first
on PATH), GNU cc/binutils, .NET 8 runtime, Boogie 3.5.5 and Z3 4.13.3.
Use the server Cargo.lock offline with isolated Cargo home. Keep PATH,
compiler, system libraries, wrappers, sysroot and linker immutable.
Use no paid execution. One build up to 1200 s, two series of 300 s
each, one audit up to 120 s. Stop on failure. No selective reruns.
The runner requires assertions, records failures after opening the
exclusive destination and gives each probe 30 s and each RPC 90 s
within the series budget. Preserve external logs even on hard kill.

~~~sh
set -eu
d=research/toolchain-and-collaboration/RT-11/FIXED-TOOLCHAIN-REUSE-01
test "$(git rev-parse HEAD)" = "$PIN"
export CARGO_TARGET_DIR="$OUT/target" CARGO_PROFILE_DEV_DEBUG=0
timeout 1200 cargo build --offline --locked -j 3 --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
server="$CARGO_TARGET_DIR/debug/llmlang-server"
for label in first replay
do
  timeout 315 python3 -B "$d/run.py" "$PIN" "$server" "$OUT/$label.json.gz"
done
timeout 120 python3 -B "$d/audit.py" "$PIN" "$OUT/first.json.gz" "$OUT/replay.json.gz" > "$OUT/audit.jsonl"
~~~

[smoke.py](smoke.py) is an unmeasured development test runnable with
`python3 -B "$d/smoke.py" "$server"`. It uses unrelated c_provider and
c_consumer_transform packages, optimization changes and deliberately
overwritten output. It does not run the registered graph or count as
evidence. Any amendment affecting measurement requires prior publication.
