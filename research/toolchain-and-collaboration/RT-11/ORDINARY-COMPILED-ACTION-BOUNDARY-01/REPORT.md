# Ordinary compilation after consumed and unconsumed contract edits

**Stage 3 study** `compiler-invalidation/c2`, RT-11. **Disposition** Partial.
**Source** `0bbc76a77fbe5ed0aae50bbfc78520784130edfa`, verified Draft
#1098 head. **Preregistration** `45fc5b2876d05fe80030a139d383ea99f7c28408`,
verified on the evidence branch before execution.
[Protocol](protocol.md) · [Raw captures](raw.json.gz) ·
[Independent audit output](summary.json)

## Maintained route and difference from earlier evidence

The r12 [linked-edit replay](../RT-11-REPRODUCIBLE-LINKED-EDIT.md)
observed reuse of stock Rust products in a downstream Rust consumer of
LLMLang-produced archives. The r13
[split-delivery controls](../RT-11-SPLIT-DELIVERY-CONTROLS.md)
used synthetic Rust and independently exercised debug artifact behavior.
Neither measured admission of a cached action by LLMLang. The earlier
r4 [ordinary C replay](../RT-11-CONSUMED-CONTRACT-SHARED-LIBRARY.md)
established reproducible complete delivery after a consumed edit, and
r5 [candidate reuse](../RT-11-VERIFIED-CONSUMED-ACTION-REUSE.md) supplied
an experimental adapter. The new control changes a provider declaration
that the client does not consume, then contrasts that change with an
exact repeat and a genuine consumed edit on the pinned maintained path.

Ordinary `build_package` resolves the published consumer's dependency
closure, lowers its selected native call, and refreshes the call
obligations in the transient SPG before invoking compilation.
Version 2 changes the consumed Contract and caller implementation ID.
The emitted Rust consequently changes the caller symbol while retaining
the provider symbol. In this scalar C shared-library profile the
required Contract affects the selected call and its identity. A separate
build-time proof invocation is absent. The ordinary package publisher
verified each fixture before builds.
[Native selection and lowering](../../../../draft/src/server/lib.rs#L1071) ·
[Compiler launch and artifact staging](../../../../draft/src/server/lib.rs#L2604)

~~~mermaid
flowchart LR
  P["Verified package and exact dependency"] --> L["Ordinary native lowering"]
  C["Changed consumed Contract"] --> L
  U["Changed unconsumed declaration"] --> L
  L --> R["Rust emitted and compiler invoked"]
  R --> D["ELF and C header delivered"]
  D --> I["Compare complete digests and call C export"]
~~~

All 12 requests followed the route in the diagram. The native driver
was the stock pinned Rust compiler. The only timing records came
from the maintained daemon, and a read-only observer sampled its
temporary emitted source. The experiment replaced neither compiler
nor verifier.

## Observations

| Action | Dependency-action prediction | Maintained observation |
| --- | --- | --- |
| Baseline and clean builds | No incumbent in the selected store | One compiler invocation per request |
| Consumed edit | Invalidate the prior action if it names the consumed call | New caller and required Contract, different emitted Rust, one compiler invocation |
| Unconsumed edit | Same projected compiler action after ordinary validation; different whole snapshot | Same exact caller, callee, Contract and emitted Rust as version 2, one compiler invocation |
| Exact repeat | Same request and both incumbent files available | One compiler invocation, both incumbent files replaced |

The audit independently recovered the consumed edge from authoring and
exported records. The unconsumed declaration changed identity while
the required Contract did not. The exact consumer dependency coordinate
advanced in both edits. The conditioned action prediction is scoped to
these fixed known inputs. A general dependency-discovery or artifact
authority policy remains untested.

The emitted Rust was 26,282 UTF-8 bytes (26,281 Unicode code points) in all 12 cells. Its complete digest
differed between baseline and consumed cases and agreed among both
clean arms, their warm mates, and the exact repeats. The complete raw
ELF and header digests matched across all cells, with sizes 3,550,272
and 162 bytes. All 12 independent C ABI probes returned 41. The observed
provider code is identical across fixture versions, so matching output
alone would not expose a stale consumed input. The exact SPG and emitted
caller comparison supplies that discriminator. Both exact repeats
replaced their ELF and header inodes while their prior file descriptors
were held open.

## Cost and attribution

| Request | MCP build wall median [min–max], ms | Native compiler stage median [min–max], ms |
| --- | ---: | ---: |
| Baseline warm prime | 590.36 [406.06–774.67] | 569.04 [384.71–753.36] |
| Consumed edit, warm | 496.88 [344.98–648.77] | 474.27 [326.96–621.58] |
| Consumed edit, clean | 385.16 [359.48–410.84] | 367.07 [345.44–388.69] |
| Unconsumed edit, warm | 470.74 [466.10–475.38] | 442.17 [438.30–446.04] |
| Unconsumed edit, clean | 476.32 [419.72–532.93] | 447.30 [384.02–510.57] |
| Exact repeat | 465.84 [437.76–493.91] | 445.09 [419.40–470.78] |

Each row contains two observations on one host. The build interval
excludes authoring, import, and post-build native observation. The
native stage includes driver and linker work. The sampling observer
runs during the build, and kernel page cache was uncontrolled.
There were zero build-verification events for this profile. The paired
times describe the work performed and give no estimate of realized
reuse savings. The audit refused four altered-evidence controls.

## Missing input and remaining criterion

The pinned ordinary build selects a fresh staging directory, lowers,
invokes the compiler, and renames output over the destination. There
is no compiled-action lookup on this route. There were zero observed
action admissions, so false hits and avoidable cache misses could not
be classified. The two exact repeats measure redundant rebuilds for
this exact local fixture. The two unconsumed warm builds measure the
cost of recompiling an unchanged translation under a different
snapshot; safely avoiding that work requires a compiler action
projection with independently checked closure.

The smallest missing input is a maintained build option or entry
point that admits a previously compiled result under the actual
dependency-action key, reports lookup disposition and invalidation,
and checks the complete delivered ELF and header inventory. That
route would allow an exact eligible hit, a changed consumed action
that must invalidate, and comparison against independent clean
delivery. This experiment supplies compatible clean/changed/unused
controls for that future comparison. The criterion remains open.
[Stage 3 criterion](../../../research-management/registry/stage-3.json)

## Reproduce

The prepared executable has SHA-256
`70823ae56b6038707a768520efd091b3ef590924517001aed16266ee63f169d8`.
The runner checks that its pinned source revision and Draft #1098 have
identical server, library and server build Git trees. The recorded
Linux x86-64 run used Python 3.12.14, Rust 1.85.1, GNU ld 2.44,
.NET 8.0.428, Boogie 3.5.5.0 and Z3 4.13.3. Use the prepared server
from the preceding ordinary recovery studies and the normal verifier
environment. Raw receipts retain tool fingerprints and generated Rust.
Published artifacts are evidence files and scripts.

~~~sh
study=research/toolchain-and-collaboration/RT-11/ORDINARY-COMPILED-ACTION-BOUNDARY-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" --server "$LLMLANG_SERVER" \
  --rustc "$(rustup which rustc)" --scratch "$out/runs" --output "$out/compiled.json.gz"
python3 -B "$study/audit.py" "$out/compiled.json.gz"
python3 -B "$study/audit.py" "$study/raw.json.gz" | cmp "$study/summary.json" -
~~~

Exact time, snapshot and file inode values can vary. The audit checks
each result against its own receipts and independently recomputes
the reported action and deliverable relationships. GitHub Mermaid
rendering was not exercised.
