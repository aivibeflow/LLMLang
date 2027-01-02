# RT-11 · PRIMED-ARCHIVE-WITHDRAWAL-01

Pre-registration for [compiler-invalidation/c2](../../../research-management/registry/stage-3.json).
The parent test stays open.

> Exercise compiler reuse after an edit to a consumed dependency contract. Compare artifacts, invalidated actions and cost with a fresh build and explain every false hit or avoidable miss.

Does the ordinary build refuse a withdrawn input after the edited
consumer has already delivered an ELF and header at the requested
destination? Can it subsequently deliver changed code? The
[previous refusal](../STATIC-IMPORT-CONTRACT-01/REPORT.md) used a fresh
catalog. The [single-package control](../ARCHIVE-ACTION-IDENTITY-01/protocol.json)
discarded prior products. A caller might still hold a usable old file
even when the current request fails. Measure both facts separately.

## Frozen inputs and order

Use [schedule.json](schedule.json) and resolve every referenced input
at its baseline commit. Follow the [prior fixture protocol](../STATIC-IMPORT-CONTRACT-01/protocol.md)
and [qualified exports and authoring](../STATIC-IMPORT-CONTRACT-01/run.py)
for versions 1 and 2 only. Author once per series with the ordinary
verifier, retain exact implementation and required contract pins, rules,
package files and verification responses. Check the consumed premise
changes from 40..41 to 41..42 inclusive with provider result 41 and
unchanged unused premise. Apply ADR-039 exact binding and ADR-019
artifact identity. The static C input is a separate branch.

Use the locked offline debug llmlang-server and HTTP MCP daemon from
the [ordinary harness](../ORDINARY-COMPILED-ACTION-BOUNDARY-01/run.py).
Fix one Linux x86-64 toolchain across both series. Clear LIBRARY_PATH
before daemon launch. Record cc -print-file-name=librtprobe.a and
exclude a resolving system fallback as unavailable before starting.
Use make_archive with basename rtprobe. Run each pair warm first,
then in a new empty state with a new daemon and separately compiled
scheduled input if present. Import exact provider then consumer on
each fresh arm and only at prime and edit on the persistent warm arm.
Use build_package with the fixture build object plus consumer snapshot_id.
Keep optimization enabled. Require identical requests from edit onward.

~~~mermaid
flowchart LR
    A["Prime v1 with A"] --> E["Edit to v2 with A"]
    E --> R["Repeat v2 and retain products"]
    R --> W["Remove only installed A and request v2"]
    W --> B["Install B and request v2"]
~~~

Hold read descriptors for the warm repeat products through withdrawal
and recovery. Never clear the delivery directory. Before and after
each call inventory product paths, inode, length and SHA-256, recording
absence explicitly. Include held descriptors and reopened paths
separately. Preserve archive bytes and metadata, raw requests and
responses including errors, timing and proof journal slices, tool and
server identities, header bytes, ELF hashes, GNU sha256sum observations
and exact byte comparisons while both products exist. Probe both
exports in new processes for each delivered pair and surviving warm
repeat paths after refusal. Preserve differences and probe failures.

## Decision and independent check

Predict eight successful deliveries per series. Require identical raw
ELF and header bytes within each successful pair, identical repeat and
edit products within each arm, and a changed ELF on recovery. Require
contract_observation 41 throughout and reenter(7) equal to 8 for A
and 16 for B using the llmlang_c_ prefix. Require both withdrawals to
return BuildFailed identifying the missing librtprobe.a before rustc,
without a successful delivery or new product. Record removal versus
retention of prior files separately. A surviving unchanged file alone
does not count as a hit. A success with absent input, stale recovery,
unexpected refusal, new output on refusal or byte discrepancy refutes
the corresponding prediction. Investigate each discrepancy separately.

Predict one rustc stage per success, zero per refusal. Report timing
journal stages, proof activity, monotonic RPC and archive preparation
costs by arm including failures, setup and total elapsed separately.
Require explicit admission evidence to count a compiler hit. Classify
retained input, recompilation and possible redundant work separately.
Missing telemetry leaves the affected comparison unresolved. No speed
or general cache safety inference.

A separate checker must reconstruct the ten ordered attempts from raw
records, bind snapshots and exact calls, rehash archives, compare GNU
digests with file records, derive expected probes from C inputs and
recompute stage counts, costs and verdicts. Require rejection of dropped,
duplicated, reordered, wrong-snapshot, stale recovery, substituted
refusal and flipped-verdict records. Preserve all failures. One series
and one clean checkout replay, no retries, 90 s per RPC, 30 s per probe
or archive tool, 300 s per series excluding one shared offline server
build capped at 15 minutes. Missing prerequisites or incomplete pairs
remain unavailable. Publish the protocol first and verify ancestry on
PR #1098 before any observation. Report via the repository template
with the published SHA and update study links with the evidence.
