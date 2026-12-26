# Strict PC99 C-chain continuation 01

This new attempt starts from the verified local prefix of the seL4
17.0.0 PC99 replay. The [original six-hour attempt](../REPORT.md)
remains a separate observation with no CKernel verdict. The criterion
`x64-m0-upstream-refinement/c3` stays open pending review of any new
evidence.

## Frozen inputs and custody

The [launch pins](launch-pins.json) specify l4v, seL4 and Isabelle
revisions, raw and normalized C and UMM hashes, strict preferences and
settings hashes, system and local heap hashes, local session database
and log hashes, workbench/tool hashes and OCI digests. The complete
local inventory covers 40,719 entries and is sealed by SHA-256
`530c8d18d2424913497c80167718688b8c262fc35dad2313ac9f082bee1e166e`.
It includes exact generated design, C parser, C/bitfield and related
inputs and the task-local toolchain. The existing restore check copied
3,464,991,134 bytes and passed the ten session database integrity
checks. `UmmTypes` was built inside the original successful native
C generation step. Its saved heap and metadata are among the pins.

The private original absolute workspace root is represented publicly
as `$RUN_ROOT`. The byte strings of that path and each critical
absolute path are bound in the launch pins. The original paths are
`$RUN_ROOT/l4v`, `$RUN_ROOT/seL4`, `$RUN_ROOT/Isabelle`,
`$RUN_ROOT/replay-home` and
`$RUN_ROOT/l4v/spec/cspec/c/build/X64`. The fresh output and user home
are `$RUN_ROOT/continuation-01-local` and its `user-home` child.
The driver verifies the entire original inventory, the host tools,
source commits/trees and exact input checksums at launch. It copies
and rehashes only the pinned user settings, heaps, logs and databases
into the separate home. An incomplete CKernel database from the
original run is outside the selected prefix.

## Execution and expected controls

`run.py` is the preregistered launcher. Use a single local worker and
one Isabelle job with one proof thread and zero parallel proofs.
Both `skip_proofs` and `quick_and_dirty` must remain false. The
listed vendor conditional shortcuts and profile overrides must be
absent. Preserve elided document variants, the 2 GiB JVM heap, the
Poly/ML limit `--minheap 500 --maxheap 12200` and the worker's 16 GiB
memory/four-CPU quota. The only settings file delta is this path
alias, independently verified before this protocol using the
unchanged generated C input. Preserve `L4V_ARCH=X64`.

```sh
export RT38_C_INPUT_DIR="$RUN_ROOT/l4v/spec/cspec/c/build/X64"
isabelle_directory '$RT38_C_INPUT_DIR'
```

This notation describes the exact expanded absolute path in the
isolated settings. The alias control compared Isabelle symbolic
source keys and the bytes resolved through both the literal variable
path and expanded X64 path. Both keys and bytes were equal with the
registration.

The direct Isabelle command mirrors upstream's heap-building CKernel
target after its already finished native and design prerequisites.
It omits the generator wrapper because its pinned products have
already been generated and verified.

```sh
cd "$RUN_ROOT/l4v"
"$RUN_ROOT/Isabelle/bin/isabelle" build -b -v -j 1 -d "$RUN_ROOT/l4v" CKernel
```

First use that exact command with added `-n`. The expected control
is exit 1 with only the selected target skipped and unfinished.
Any other prerequisite requiring a build stops the attempt. Only a
real CKernel exit zero, its explicit finish marker and its successful
local session database with a heap permit the next stage. Repeat
the same preflight and gate for CSpec, CBaseRefine and CRefine
separately and in that order. Actual build logs must show only the
selected stage building. A recurrence of the missing C-source
diagnostic disqualifies the stage. Prefix regeneration, fresh build
flags, upstream source edits and new CI are outside this attempt.

All verification and execution phases share one monotonic six-hour
ceiling from driver launch. The driver reserves five seconds for
termination and records a new resource limit, failure or unexpected
prerequisite at the first affected stage. It preserves the original
six-hour record and all prior OOM results. Live raw logs and bytes
stay in the private workspace. Public receipts use path substitutions
and retain exit codes, markers, digests, phase dispositions and the
new memory counters.

## Theorems and disposition

After successful CRefine, run the preregistered readback witness with
the same gates and remaining budget. Export all four qualified
objects and inspect propositions, immediate dependencies, all retained
oracle names, the special skip oracle predicate and named upstream
initialization axioms separately. An earlier readback of
`Refine.refinement` reported the code-evaluation oracle. The witness
collects its observed oracle rather than assuming zero or suppressing
it. Treat proof detail level zero, declared axioms and any unresolved
admitted/skip status explicitly when assessing coverage. Reconcile
the selected upstream architecture/profile and its scope rather than
extending the result to broader kernel, fast path, boot, assembly or
binary claims. This experiment supplies evidence for independent
review and records the first result that prevents a closure claim.
