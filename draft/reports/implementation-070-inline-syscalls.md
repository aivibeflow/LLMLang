# Inline OS wait and yield evidence

On wave13 `543f9efcd2936a128b0bb0ad66b1ef838151e816`, a current
`safe () -> I64` helper with body
`{ unsafe { syscalls::pause() as I64 } }` passed ordinary MCP apply and
verification through both an async and a suspending caller. The source
projection recognized kernel entry and left thread blocking unresolved.
The selected Linux x86-64 operation waits for a signal. The test never
executes it.

## Checked boundary

The existing V15 source resolver now rejects possible inline Linux x86-64
pause (34) in the same traversal that rejects a hosted OS join. Rejection
does not depend on successfully obtaining an assumption. It follows the
selected wrapper operation even through a user-named adapter. A synchronous
OS thread can still call it. Separate submission and cold construction
retain their own execution intervals.

For the two fixed no-argument operations, the existing syscall and
primitive receipt checks run at source projection time. They check the
actual wrapper, signature, public and required contracts, raw provider,
target and ABI. The projection includes the consumed syscall contract hash
by implementation in the scheduling context. Positive source observations
only apply at the exact checked boundary.

| Linux x86-64 call | Known possible mask | Unresolved mask |
| --- | ---: | ---: |
| pause | 17 | 14 |
| sched_yield (24) | 9 | 22 |
| gettid control | 1 | 30 |

The masks use ADR-070 bit positions. Kernel entry and voluntary OS yield
do not imply coroutine suspension. No negative fact comes from a v3
syscall entry. An async caller of the yield helper still has unresolved
compatibility. Native status remains UNCHECKED. The implementation neither
reads descriptive effects as permission nor modifies the catalog, package
format, provider trust, public contract or scheduler.

## Focused replay

Run from `draft/build/server` on Linux with the normal toolchain.

```sh
cargo build --locked --features unified-conformance --bin llmlang-server
export PYTHONPATH=tests:.
python3 -B tests/scheduling_syscall_target.py target/debug/llmlang-server
python3 -B tests/affine_submission_e2e.py target/debug/llmlang-server
cargo test --locked --features unified-conformance --lib -- native::scheduling:: unresolved_invocations_keep_unknown_thread_block_evidence syscall_contracts::tests:: direct_calls_reject_syscall_wrapper_callees source_calls_treat_wrapper_bodies
(cd ../library && cargo test --locked --lib scheduling)
```

The fixture imports builtin 0.4.32 and syscalls 39, then authors public
helpers and a branching async consumer. File and SQLite agree on all 14
semantic dumps and nine ASSUMED obligation/status/toolchain tuples.
Each store recovers its own snapshot on fresh import. Independent commits
record fresh checkedAt and runId fields. The common VersionHash is
`7feb156377d36e35ad342eabb42d6864b886739ea9a2305bfcfc9b9eb518ad5a`.
Named and exact direct stackless and suspending calls reject the wait.
Movable fibers already reject the incompatible nonmovable provider before
the blocking check. AArch64 Linux lacks the selected implementation.
Rebinding to pause fails without editing the revision. Rebinding to gettid
changes the selected pins, scheduling context and transitive masks.

The fresh consumer also verifies and commits an imported yield path and
rejects an imported pause through a local relay. Nine negative changes per
store were refused. The focused Rust runs passed 9 server and 18 library
tests including stale scheduling context, catalog mutation, cycles, cold
activation, and current-edition rule rejection.

The existing affine submission replay covers cooperative wait, callback
and worker separation, reselection, imported providers and wrong target.
Both stores ran unoptimized and optimized Linux artifacts successfully
with unchecked native status. The focused hosted join and explicit offload
control also ran successfully. No scheduler scenarios were changed.

## Remaining boundaries

ADR-070 public scheduling rules remain gated out of V15–V17. Checked
public subset and arbitrary foreign scheduling annotations, v4 selector
bounds (including dynamic futex commands), and a general proof of absence
of thread blocking are outside this result. Unclassified legacy calls
remain subject to existing hosted gates. The existing projection runs for
coroutine or hosted-thread roots on Linux x86-64. This change adds no
new projection route for synchronous-only programs. ADR-053 ownership and
callback lifetime restrictions still apply. ADR-071 clock, permit, affinity,
policy and heavy helper admission require separate evidence. No new heavy
execution mode, quantum or scheduling authority was selected.
