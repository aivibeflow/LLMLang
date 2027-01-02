# RT-11 · STATIC-SEARCH-ORDER-01

Pre-registration for [build-action-authority/c2](../../../research-management/registry/stage-3.json),
Stage 3. Exploratory evidence under [ADR-019](../../../../draft/adr/019-bidirectional-native-library-abi.md)
and [ADR-073](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/073-unified-imports-and-foreign-calling-conventions.md).
The ordering tested here comes from the [Linux static resolver](../../../../draft/src/server/c_abi.rs#L683).

> Classify actions by determinism. Compare action encodings and dependency discovery against a clean rebuild and test remote reuse after changing an input, registry order, tool identity or authority.

Can two directories containing the same set of authorized static
archives produce different deliveries solely because the daemon's
LIBRARY_PATH order changes? Does a malformed higher-priority state
file block both valid alternatives? What inputs must a candidate
lookup record to distinguish the observed outcomes?

[Prior static tests](../RT-11-STATIC-ARCHIVE-ACTION-IDENTITY.md)
changed the selected archive. The [runtime study](../RT-11-NATIVE-RUNTIME-CLOSURE-2026-11-25.md)
changed dynamic loading. The [withdrawal series](../PRIMED-ARCHIVE-WITHDRAWAL-01/QUALIFIED-REPLAY.md)
cleared LIBRARY_PATH. Here every request has at least one valid static
provider and the prior provider stays available when a candidate
appears earlier. No remote cache is implemented or simulated.

## Frozen subject and controls

Use [inputs.json](inputs.json), [runner](run.py) and [audit](audit.py).
The reference tree is a53a71b89ee2c938afec571e81e7862e8d7f1949.
Use the [qualified server](../PRIMED-ARCHIVE-WITHDRAWAL-01/qualified-build.json)
built at 023c590405e6527689e015389b48e3b2ae882f51. Require its
SHA-256 and equal draft Git trees at build, reference and measurement.
Use the [qualified tool environment](../PRIMED-ARCHIVE-WITHDRAWAL-01/qualification-protocol.md)
including identical compiler, ar, ld and objcopy digests. No rebuild.
Materialize every version 2 provider and consumer file from the pinned
[first receipt](../PRIMED-ARCHIVE-WITHDRAWAL-01/first.json.gz).
Import provider then consumer via ordinary HTTP MCP in each daemon.
Require the frozen snapshot IDs and optimized Linux x86-64 c_shared
request. Check imports and package hashes independently.

~~~mermaid
flowchart LR
    Q["Same build_package request"] --> S{"State file exists?"}
    S -->|Yes| V["Validate selected archive"]
    S -->|No| P["First existing file in ordered absolute search path"]
    P --> V
    V -->|Regular| B["Compile and probe both exports"]
    V -->|Malformed| F["Require BuildFailed"]
~~~

Run two persistent daemons sequentially, left-first then right-first.
For each phase build warm then in a fresh daemon with the same logical
order and a newly compiled copy of the entire current layout. No changes
to package, build flags or search order within a daemon. Reuse the
installed files on warm phases except the single specified write.
All slots use librtprobe.a. A through D add 1, 9, 17 and 25 respectively
to argument 7. Use a C executable linked directly to each provisioned
valid path as a separate oracle. The expected scalar export is 41.
Compare the produced ELF and header in full before teardown.

| Phase | Change | Left first | Right first |
| --- | --- | --- | --- |
| initial | Right A only | 8 | 8 |
| equal | Add left A | 8 | 8 |
| diverge | Left B | 16 | 8 |
| change | Right C | 16 | 24 |
| invalid | Malformed state file | Refuse | Refuse |
| override | State D | 32 | 32 |

The equal phase tests a byte-identical earlier candidate. Its actual
selection cannot be inferred from behavior alone. Direct C linking
shares the system toolchain. The independent checker fixes the expected
matrix separately from the runner. No process tracing is assumed.

## Decision rule and budget

Predict 20 deliveries and four regular-archive validation refusals per
series. Require one passed rustc stage per delivery, no recorded
compiler stage on refusal, unchanged inputs, no new products on error,
identical raw files across each successful pair and across both series
for each provider, a single header and four distinct successful ELF
digests. Reject a prediction on any contradictory observation, preserving
the raw attempts. A setup failure, missing evidence or timeout leaves
the affected claims unavailable. Record provision including direct C
probes, RPC, compiler and total costs separately. No speed claims.

For each series compare the 12 warm cases once per unordered pair
(66 pairs). Outcomes are exact ELF/header digests or the expected
refusal. Hash sorted compact JSON with SHA-256 using these projections
with fixed tools and logical slot names.

* Request alone.
* Request plus the slot-to-digest map including absences, ignoring order.
* Request plus order and the initial right-hand path's current digest.
* Request plus the ordered prefix of slot names and digests through the
  first existing file, including earlier absences and the state slot.

Count aliases (equal key, different outcome) and splits (different
key, equal outcome). Require at least one alias for each of the first
three projections and none for the prefix. Report splits even for the
prefix since a byte-identical shadow can change lookup provenance.
These finite projections omit other inputs and authority. Keep c2 open
pending actual remote admission and invalidation. Never infer a hit
from an identical delivery. Reject dropped, duplicate, reordered,
wrong-subject, reversed-search, stale-probe, altered-input and
flipped-verdict records independently on both series.

After publication and confirmation of ancestry, run one series and
one clean replay in separate clean worktrees at the same published
revision with the same binary. Cap each at 300 seconds, each RPC at
90 seconds and each external tool at 30 seconds. One 120 second audit.
No retries, paid infrastructure or product changes. Stop on setup
failure and retain all available records. From each repository root
use an absolute output path outside the checkout, first then clean.
Run the audit once after both.

~~~sh
d=research/toolchain-and-collaboration/RT-11/STATIC-SEARCH-ORDER-01
timeout 300 python3 -B "$d/run.py" "$server" "$out/first.json.gz"
timeout 300 python3 -B "$d/run.py" "$server" "$out/clean.json.gz"
timeout 120 python3 -B "$d/audit.py" "$out/first.json.gz" "$out/clean.json.gz"
~~~
