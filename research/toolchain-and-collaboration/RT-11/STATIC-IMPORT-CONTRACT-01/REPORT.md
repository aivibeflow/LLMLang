# Static archive reuse across a consumed contract edit

**RT-11 · STATIC-IMPORT-CONTRACT-01 · Stage 3 compiler-invalidation/c2 · Open**
Exploratory executable evidence at d1d19c4e8336fc9198ed859508c5dab35d874704.
No product or policy change. [Registered test](../../../research-management/registry/stage-3.json)

> Exercise compiler reuse after an edit to a consumed dependency contract. Compare artifacts, invalidated actions and cost with a fresh build and explain every false hit or avoidable miss.

The ordinary server reused an installed precompiled **input** through
the edit. It ran rustc again in all 30 successful builds. The key new
finding is that even the same published snapshot, build request,
emitted Rust, reported native imports and artifact pathname can deliver
different code. Replacing the archive changed one exported result from
8 to 16 in every run. An admission decision based only on those
identities would have served stale code in all three replacements.
No such production admission happened.

## Design and scope

The [earlier study](../ORDINARY-COMPILED-ACTION-BOUNDARY-01/REPORT.md)
did not exercise [static archive staging](../../../../draft/src/server/c_abi.rs#L577).
Here two exports share a Linux x86-64 ELF. One consumes the exact
scalar contract. The other calls the separately compiled transform.
The latter is an independent branch of the build, never a claim that
the C compiler consumed LLMLang contracts.

~~~mermaid
flowchart LR
  C["Exact provider and required contract"] --> A["Scalar caller"]
  A --> R["Stock rustc and linker"]
  O["Installed librtprobe.a"] --> S["Resolve, inspect and stage"]
  S --> R
  R --> E["ELF and header"]
  E --> T["Probe both exports in fresh processes"]
~~~

The [fixture](fixture.json) uses versions 1 and 2 only. The required
interval moves from [40,41] to [41,42]. Provider body and guarantee,
public interface and foreign binding stay fixed. The exact call
embeds the required hash, so the caller identity and binding selection
necessarily change with it. Both package coordinates advance. There
is no independent caller-only estimate. The exact repeat fixes all
those identities. Replacement changes only the installed C implementation
from x+1 to x+9. The last comparison turns optimization off. Target,
Rust compiler and host stay fixed. No cross-target or compiler upgrade
claim follows.

For each warm request a fresh daemon imports the same exact packages
and gets its own newly compiled and archived C input. The warm arm
reuses its installed file on edit, repeat and optimization change
(same inode, mtime and bytes). The [maintained helper](../../../../draft/build/server/tests/c_import_target.py)
builds the input. No compiler driver modifications or synthetic hits.
A final missing-library request in each fresh empty catalog fails
with BuildFailed.

## Findings and cost

[Initial receipts](first.json.gz), [diagnostic repeat](raw.json.gz)
and [clean checkout](clean.json.gz) each include ten successful builds
and the refusal. The scalar status was VERIFIED in all six authoring
checks, each with one verdict hit and two misses. The foreign boundary
was ASSUMED and overall status PARTIALLY_VERIFIED. Build receipts were
unchecked with zero build-verification journal events. Proof cache
statistics therefore supply no evidence of native reuse.

| Consumed edit, ms | Warm | Fresh |
|---|---|---|
| External C compile and archive | skipped in all three | 36.56 / 36.05 / 35.73 |
| rustc including link | 317.76 / 273.90 / 289.71 | 262.92 / 329.01 / 310.62 |
| Entire build RPC | 350.73 / 304.72 / 326.87 | 292.06 / 356.81 / 340.48 |

[All observations](costs.txt) give phase, arm, external preparation,
rustc and RPC in ms, in the above file order. Zero means skipped.
The RPC includes compilation and source observation, excludes preparation,
import and probes. Setup, authoring, refusals and diagnostics were
untimed. Warm always ran first. These are descriptive repeats on one
host, with uncontrolled OS cache and no speedup inference.

* All 15 pairs matched both exports and complete headers. The scalar
  result stayed 41. All 12 optimized pairs matched raw ELF digests.
  The contract edit changed emitted source despite identical optimized
  deliverables. Replacement changed the ELF despite identical source.
* All three unoptimized pairs differed in raw ELF. The two diagnostic
  runs each found 258 unequal bytes, none in .text. The captured blocks
  show distinct embedded package.rs paths, build IDs, different length
  and layout fields and shifted unwind data. Thus a build-ID-only
  explanation fails. The warm and fresh directory names also differ
  in length. We did not prove causation for every offset or reconstruct
  the initial run's missing offsets. No normalization grants equality.
* No stale external result across nine retained-input comparisons.
  Three exact repeats redundantly recompiled. The server made no
  observable compiled-action admission or invalidation decisions.
  Native false-hit and avoidable-miss rates remain undefined. The
  fresh rebuild checks delivery, sharing the implementation and tools.
  The independent arithmetic probes cover only the stated inputs.

## Integration still needed

[Build](../../../../draft/src/server/lib.rs#L2640) proceeds from validation
and lowering to [compile](../../../../draft/src/server/native.rs#L4604),
which resolves archives internally before invoking rustc. A maintained
lookup would need current resolution and selected archive content
**before** admitting an incumbent, plus the consumed caller closure,
target, toolchain, flags, path policy and complete output inventory.
Keep validation current. Expose action dispositions and costs. Rerun
this schedule expecting a genuine repeat hit, invalidation on consumed
change and replacement, and refusal for missing input even with a
primed incumbent. The present refusal tested a fresh catalog only.
No direct server cache was available to perform that test.

## Provenance and reproduction

[Protocol](protocol.md) and fixture published at
3a49421c7b77d3f3c6e8d3c6893a9de245efdb06, diagnostic amendment at
9d5874283df8b0fe628227990969c0654af0cc66. Both remote branch tips
were checked with git ls-remote before their trials. Initial runner
b03463863db980762860c1fab4a9e2ceb9259008. Two premature starts lacked
the unfinished server binary. The unqualified C call failed scalar
parsing [without](syntax.json.gz) and [with](expression.json.gz)
explicit return. Qualifying the interface as action_consumer::transform
used the maintained native resolver. No failed setup reached build.
The independent [audit](audit.py) reconstructs the edge, binding,
request, file and cost comparisons and rejects omission, duplication,
stale behavior, wrong request, duplicate compiler stage and changed
verdict. Archived ELF evidence consists of hashes and diagnostic
windows, not full binaries. GitHub rendering was not checked.

Use Rust 1.85.1, Debian GCC 14.2 and the normal legacy verifier
environment. Exact versions and binary digests are in each receipt.
From a clean checkout with locked dependencies available run

~~~sh
d=research/toolchain-and-collaboration/RT-11/STATIC-IMPORT-CONTRACT-01
out=$(mktemp -d)
cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server --target-dir "$out"
PYTHONHASHSEED=37 python3 -B "$d/run.py" "$out/debug/llmlang-server" "$d/local.json.gz"
python3 -B "$d/audit.py" "$d/local.json.gz"
python3 -B "$d/audit.py" "$d/first.json.gz" "$d/raw.json.gz" "$d/clean.json.gz" | cmp "$d/costs.txt" -
~~~

The clean replay used the same separately built pinned server.
Byte offsets, path lengths and times may vary.
