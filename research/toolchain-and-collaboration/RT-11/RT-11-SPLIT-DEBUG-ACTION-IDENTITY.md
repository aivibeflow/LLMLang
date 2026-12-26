# RT-11 — Tool identity in ordinary split-debug deliveries

- **Registry study:** `build-action-authority`, criterion c2
- **Experiment:** `SPLIT-DEBUG-ACTION-IDENTITY-01`
- **Status:** Completed for the selected ordinary ELF packaging comparison. The criterion remains open.
- **Outcome:** The documented packaging tool is a necessary discriminator in the compared exact-action inputs.
- **Baseline:** `bca03c57a5e3ea9eee960cc7916637c314990f41`, with the locked server built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`
- **Evidence type:** Executable Toolchain build, matched binary transformation and independent ELF and runtime checks
- **Updated:** 2026-12-20
- **Decision status:** No production action-store integration or policy selected.

## Problem and hypotheses

A Linux executable build returns a stripped ELF and, separately, a debug
sidecar containing symbols and debug information. The primary stores a
GNU debuglink with the name and checksum of the sidecar. The published
sidecar filename includes the exact sidecar SHA-256. An action-result
record for the complete delivery needs to distinguish tools that actually
change either file even when the original ELF and its behavior are fixed.

The [preregistered test](SPLIT-DEBUG-ACTION-IDENTITY-01/protocol.json)
asks whether two ordinary packaging implementations produce different
deliverable bytes with exactly the same pre-split ELF. Same-tool direct
repetitions are a determinism control. Runtime output and `.text` are
separate oracles. If matching inputs already distinguish the choices
without tool identity, or exact outputs agree between the tools, the
measured collision from omitting the tool would not hold. A mismatching
debuglink, an absent tool invocation or a changed semantic snapshot would
invalidate the corresponding ordinary observations.

## Prior art and alternatives

The [static archive action comparison](RT-11-STATIC-ARCHIVE-ACTION-IDENTITY.md)
changes an input archive selected before rustc. The
[remote result recovery comparison](RT-11-ACTION-RESULT-BACKUP-RECOVERY.md)
checks complete outputs retrieved from an authenticated loopback service.
The [native rebuild study](RT-11-NATIVE-REBUILD-REPLAY.md) separates
path-sensitive native bytes from behavior. This experiment isolates the
packaging tool, a second implementation choice downstream of the pinned
compiler. It operates through the ordinary `OBJCOPY` environment variable
read by [`split_debug`](../../../draft/src/server/native.rs).

Primary code and observed behavior alone are insufficient to compare all
delivered bytes. The comparison keeps the primary ELF, its executable
`.text` section and the exact debug companion separate. A direct
transformation of one retained pre-split ELF supplies a tool-only
control alongside the ordinary clean comparison. Ordinary builds are
used unchanged. The observation wrapper delegates to the selected real
tool with the Toolchain's arguments.

## Formal model and assumptions

The fixture is the checked-in
[syscall hello world](../../../draft/examples/0009-syscall-hello-world)
with the checked-in `builtin` and `syscalls` packages. All five
`build_package` requests per seed use the same pinned snapshot, target
`linux-x86_64` and optimization setting `false`. Two GNU calls use one
catalog. That catalog is then stopped and reopened with LLVM. Two further
calls each import exactly the same package inputs in fresh catalogs, one
for each tool.

Each normal compile invokes rustc, generates an unstripped ELF and uses
two packaging passes. The first pass extracts the debug companion. The
second strips the primary and embeds the debuglink. The pre-split
digest is recorded immediately before the first pass. Every returned
pair is hashed and executed immediately. The independent ELF reader
reads the section bytes, checks that the primary is stripped, validates
the sidecar by filename and checksum and measures exact `.text` bytes.
The independent runtime check requires exit 0, stdout `Hello, world!\n`
and empty stderr.

```mermaid
flowchart LR
  S["Exact shipped snapshot and build request"] --> R["Pinned rustc"]
  R --> U["Capture unstripped ELF"]
  U --> G["GNU ordinary split and clean comparison"]
  U --> L["LLVM ordinary split and clean comparison"]
  U --> C["Retain one ELF and replay both tools twice"]
  G --> V["Check primary, SHA-named debug sidecar, debuglink and execution"]
  L --> V
  C --> V
```

Direct replay copies the original bytes and mode into one common scratch
path for all four runs. It uses the same two options and
the same primary basename as the ordinary invocations. The hash-bearing
debug name is derived from the first result and supplied to the second
step, so it is a dependency between the steps. The action encoding
comparison represents this dependency using logical path operands. One
study-local encoding includes the pre-split ELF identity, the normalized
two-stage command sequence and the delivery basename. Its comparison
adds the exact invoked tool image SHA-256. The encoding is used only
to compare the resulting equivalence classes.

## Completion criteria and evidence

| Existing criterion and scoped check | Falsifier | Observed outcome and evidence | Remaining work |
| --- | --- | --- | --- |
| `build-action-authority/c2` · Compare the ordinary package action and a clean rebuild across a real tool identity change | Changed semantic snapshot, missing actual tool calls, or different matched direct inputs | Within each seed all five ordinary calls import the same snapshot, invoke the same Rust source and one compiler, and each delegates both packaging steps. The tool substitution is isolated in the exact single-input direct control. Raw [seed 37](SPLIT-DEBUG-ACTION-IDENTITY-01/replay-37.json), [seed 91](SPLIT-DEBUG-ACTION-IDENTITY-01/replay-91.json) and [comparison](SPLIT-DEBUG-ACTION-IDENTITY-01/summary.json). | Check a production action-store integration with authoritative tool and runtime closure and independently rebuilt complete deliveries. |
| `build-action-authority/c2` · Distinguish artifact bytes from runtime and verify the complete output pair | Invalid companion identity, unstable same-tool direct output or changed behavior | With one identical pre-split ELF, both primary and companion differ between GNU and LLVM. Within each tool the direct pairs match byte for byte. All independent CRC, exact filename and runtime checks pass. | Evaluate whether other tools, executable profiles and dependency closures reproduce the discriminator. |

## Results and evidence classification

Each seed executed five ordinary builds and four direct packaging
comparisons, with five observed ordinary rustc calls and ten ordinary
objcopy invocations. Equality below means exact bytes except in the
runtime column, which compares the captured process result.

| Pair within each seed | Pre-split ELF | Primary ELF | Debug sidecar | Code section | Runtime |
| --- | --- | --- | --- | --- | --- |
| Ordinary GNU initial and same-catalog repeat | Different | Different | Different | Equal | Equal |
| Ordinary GNU initial and clean GNU | Different | Different | Different | Equal | Equal |
| Ordinary LLVM retained catalog and clean LLVM | Different | Different | Different | Equal | Equal |
| Ordinary GNU initial and LLVM retained catalog | Different | Different | Different | Equal | Equal |
| Direct GNU repeats on one exact input | Equal | Equal | Equal | Equal | Equal |
| Direct LLVM repeats on one exact input | Equal | Equal | Equal | Equal | Equal |
| Direct GNU and LLVM on one exact input | Equal | Different | Different | Equal | Equal |

The direct GNU delivery reproduces the exact ordinary GNU delivery that
supplied its unstripped input. The ordinary Rust source and normalized
arguments agree across the five requests even though the ordinary
pre-split ELFs vary. Ordinarily generated scratch paths remain in the
measured environment. The ordinary comparison alone cannot attribute
the output differences between GNU and LLVM to the selected packager.

Adding the exact tool digest splits one tool-omitting encoding into
two encodings for the four direct packaging runs. The two full
deliveries match those two tool-scoped equivalence classes. Both tool
families produce compatible GNU debuglinks for their own companions.
Every primary has the expected stripped sections. Every companion
contains the expected debug information and symbol table. All nine
pairs per seed satisfy the separate filename, SHA-256, embedded CRC
and runtime checks. These are bounded executable observations, with no
timing claim.

### Negative result for tool-omitting identity

The normalized packaging sequence and unstripped ELF alone give the
same action encoding to both tools, while their exact deliverables
differ. This is an input-projection control. No mismatched pair was
submitted for authorization or tested against a production store.

## Limitations and decision boundary

The normal `build_package` schema and implementation expose the snapshot,
target, build profile and delivery, with no native action-result store
selection or approval step. This study observes five actual compilations
per seed. The isolated packaging experiment does not exercise shared
result lookups, policy approval, authorization changes or drift in
tool-provider identities. It pins the chosen executable bytes and
reports versions. Full dynamic loader and tool-library closure, other
binutils versions, optimization levels and targets remain unmeasured.

The bounded result establishes a real input discriminator for exact
packaging deliveries, including the debug companion. Equality of
machine-code sections and process results cannot bind the full delivered
artifact pair. The next production test needs a supported result-store
integration with explicit action authority and a clean comparison after
changing the effective toolchain while retaining independently verified
output correspondence.

## Draft impact and traceability

The result supplements the [Stage 3 study](../../research-management/registry/stage-3.json)
and [PLAN §3.3](../../../PLAN.md#33-semantic-build-and-cache-graph).
It adds empirical scope to the tool/dependency input discovery question
and leaves the ordinary address and cache semantics unchanged.

## Reproduction and quality-gate review

**Fixture:** The [protocol](SPLIT-DEBUG-ACTION-IDENTITY-01/protocol.json) and
versioned packages above. Each raw receipt identifies its complete
checked-in SPG inputs and pinned helper files.
**Tool versions:** Linux x86-64, CPython 3.12.14, Rust 1.85.1, GNU Binutils
objcopy 2.44 and Debian LLVM objcopy 19.1.7. The receipts identify both
binary images and their reported versions.
**Expected output:** The [runner](SPLIT-DEBUG-ACTION-IDENTITY-01/check.py)
checks every ordinary and controlled input and output. The
[independent recomputation](SPLIT-DEBUG-ACTION-IDENTITY-01/compare.py)
reads both raw receipts and compares the paired outcomes across seeds.

```sh
study=research/toolchain-and-collaboration/RT-11/SPLIT-DEBUG-ACTION-IDENTITY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    --server "$LLMLANG_SERVER" --rustc "$RUSTC" --gnu "$GNU_OBJCOPY" --llvm "$LLVM_OBJCOPY" \
    > "$out/replay-$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/replay-37.json" "$out/replay-91.json" > "$out/summary.json"
cmp "$study/summary.json" "$out/summary.json"
```

The numeric counts and pairwise comparisons are reproduced from raw
rows. The raw input and delivery digests can change in later Toolchain
builds. The per-seed direct equality comparisons use the exact input
captured in that seed. Q1–Q5 review covered protocol scope, input
traceability, separately decoded debuglinks, direct comparison against
ordinary delivery and the limits of the action-encoding comparison.
Hosted Mermaid rendering and external review were not performed.
