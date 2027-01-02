# Withdrawal refuses a new build while the previous ELF remains callable

**RT-11 · PRIMED-ARCHIVE-WITHDRAWAL-01 · 2026-12-26**
[Stage 3 compiler-invalidation/c2](../../../research-management/registry/stage-3.json)
remains open. Executable evidence on Linux x86-64, conditional on the
pinned tools and fixture. No design decision requested. [ADR-019](../../../../draft/adr/019-bidirectional-native-library-abi.md)
governs native identity and [ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md)
governs exact call binding.

> Exercise compiler reuse after an edit to a consumed dependency contract. Compare artifacts, invalidated actions and cost with a fresh build and explain every false hit or avoidable miss.

## What changed after withdrawal

Both warm requests for the edited package failed after removing
`librtprobe.a`. Both fresh requests without the library failed too.
All four returned `BuildFailed` naming the missing archive. The timing
journal recorded no rustc stage for those calls. Both warm directories
kept every previous product unchanged. A new process reopened the
edited ELF by pathname after each refusal and still obtained 8 from
`llmlang_c_reenter(7)`. Neither fresh directory contained a product.

Restoring an archive with a different transform at the same location
changed the result to 16 in all four recovery builds. In both warm
runs the same output pathname now resolved to a different inode. The
held descriptor still identified the previous bytes. The probe used
a new process and the reopened pathname. We did not execute code via
the held descriptor.

~~~mermaid
flowchart LR
    R["Repeat v2 with A"] --> W["Remove A and request v2"]
    W --> F["BuildFailed"]
    F --> P["Reopen previous path and obtain 8"]
    P --> B["Install B and request v2"]
    B --> N["Same path, new inode, result 16"]
    R --> H["Keep old descriptor"]
    H --> O["Original bytes survive recovery"]
~~~

The old pathname can outlive a failed request. A caller deciding
whether a build succeeded needs the current response. A hypothetical
cache keyed solely on the request would also fail to distinguish
repeat, withdrawal and recovery. No maintained compiler hit was
observed. Every successful call ran rustc once, including both warm
repeats. There was no observed false hit. Identical outputs alone
cannot establish a safe pre-build hit or an avoidable miss.

## Paired evidence

[First series](first.json.gz) and [clean replay](clean.json.gz) each
contain ten ordered rows, warm then fresh in each pair. Both used one
server executable. Each series authored its own packages. Snapshot
IDs differ between series. Each version 2 request within a series was
identical. Only the required predicate among the provider pins changed
from 40..41 to 41..42 inclusive. The scalar implementation returned 41
throughout. Its exact call and the C transform are separate branches.
The provider and caller were checked at authoring. No proof journal
entries appeared during the builds.

| Phase | Warm input | Fresh input | Deliveries / calls | Native result | rustc stages |
| --- | --- | --- | ---: | --- | ---: |
| Prime v1 | Install A | New A | 4/4 | 8 | 4 |
| Edit v2 | Retain A | New A | 4/4 | 8 | 4 |
| Repeat v2 | Retain A | New A | 4/4 | 8 | 4 |
| Withdraw v2 | Remove A | Absent | 0/4 | Prior warm file only, 8 | 0 |
| Recover v2 | Install B | New B | 4/4 | 16 | 4 |

All eight successful warm/fresh pairs matched in direct ELF and header
byte comparisons. ELF SHA-256 prefixes were `566bfc6d064f` with A and
`d0add06730ef` with B. The header prefix stayed `cc6e4a14d577`.
In each receipt compare zero-based rows 4, 6 and 8. The complete
`before` and `after` objects agree in row 6. Its held records equal
those after recovery in row 8. The new artifact in row 8 is identified
by `raw.structuredContent.artifact` in `after.products`. The earlier
version 1 output also remains in the warm inventory. The receipts
preserve file hashes, archive and header bytes, exact package files,
probes and pair comparisons. Full ELF files were temporary.

## Costs and independent checks

The [audit output](audit-invocation.json) gives costs per attempt in
nanoseconds. Each row below sums five requests including withdrawal,
rounded to milliseconds. Archive time covers preparation and installation.
Compiler time is nested inside RPC time. Fresh state setup and probes
are outside the RPC timer.

| Series | Arm | Archive ms | RPC ms | rustc ms |
| --- | --- | ---: | ---: | ---: |
| First | Warm | 81.740 | 2854.347 | 2399.520 |
| First | Fresh | 306.610 | 2327.455 | 2049.656 |
| Replay | Warm | 113.711 | 1952.605 | 1696.515 |
| Replay | Fresh | 228.175 | 1993.692 | 1782.821 |

The runner recorded 16.769 s and 15.513 s internally, including
9.140 s and 9.479 s for setup through authoring. Outer elapsed times
were 4.948 s for [qualification](qualification.json), 177.656 s for
[the build](qualified-build.json), 17.275 s for [first](first-invocation.json),
16.168 s for [replay](clean-invocation.json) and 0.096 s for audit.
Their unrounded sum is 216.141 s. This excludes acquisition, checkout,
manual analysis and the [original failed preflight](REPORT.md), which
took 0.112 s. No paid runner was used. Fixed warm-first order and one
fixture repeated twice preclude a speedup or population estimate.

The [independent checker](audit.py) reconstructed exact bindings from
package files, verified requests, GNU digests, probes and timing rows
and rejected seven mutations per series. They dropped, duplicated or
reordered attempts, changed the snapshot, substituted a stale recovery
probe, replaced a refusal or flipped the verdict. All 14 controls were
rejected. The checker shares the producer's raw records and the fixture.
An empty compiler journal on refusal is evidence about recorded stages.
There was no separate process tracer.

## Publication and reproduction

PR #1098 contains the [protocol](protocol.md) and [schedule](schedule.json)
at `d0fb715da990e7771cbad0451f77566bc80883d5`, [runner](run.py) and
audit at `023c590405e6527689e015389b48e3b2ae882f51`, and the
[qualification amendment](qualification-protocol.md) at
`230e2443a8d6fa95bc68cd61f0f6f06743dffae1`. Fetching the PR ref
confirmed that amendment and both ancestors before qualification.
The amended budget allowed one new offline build after the initial
failure. Both series used clean detached worktrees at the runner SHA.
Git comparisons checked the frozen protocol, schedule and scripts.
There were no retries under the amendment.

The isolated Cargo home contained all 140 locked archives. The
[local verifier](verify-receipt.py) and [its output](receipt-check.json)
rechecked 158 digests and versions. That script uses the original
machine's absolute paths and publisher metadata. It requires the
qualification checkout and local files. Archived paths, inode numbers
and environment entries describe this host only. The 12 qualified
tool identities matched before the build. The debug binary SHA-256 was
`b7e71f952f8989c818f5ad66ad8eb2125d4604bd5dfa3dda6a02c5bc09a45d94`.
The build emitted seven warnings and exited zero.

To check archived trials from the repository root, use Python 3.12
with assertions enabled.

~~~sh
d=research/toolchain-and-collaboration/RT-11/PRIMED-ARCHIVE-WITHDRAWAL-01
python3 -B "$d/audit.py" "$d/first.json.gz" "$d/clean.json.gz"
~~~

For a new reproduction follow the qualification amendment in its
checkout, then the [build and series commands](REPORT.md#reproduction-and-remaining-work)
in two clean runner checkouts. Set CARGO_BUILD_JOBS=3 for the build.
Keep the qualified tools on PATH, use an absolute fresh output directory
and share the resulting binary across both series. The invocation
receipts record the exact timeout wrappers. New outputs require fresh
filenames.

The remaining c2 test needs a maintained compiler admission route with
explicit hit and invalidation evidence. Repeat this schedule there,
requiring a genuine repeat hit, current dependency resolution before
reuse, refusal on withdrawal and fresh-equivalent recovery. The
observed reuse here was the installed C input through the edit.
