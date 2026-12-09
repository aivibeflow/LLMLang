# Atomic publication

Candidate solution for [task 0011](../../../../../../examples/0011-atomic-publication.md).
The package exports `0011-atomic-publication.probe`, a library function returning
an `I64`. Its [SPG function](functions.json) loads the flag with Acquire and
the payload with Relaxed. The writer stores the payload with Relaxed and sets
the flag with Release. The [ensures rule](contract_rules.json) prohibits the
ready-with-stale-payload result for this bounded probe.

| Requirement | Implementation and evidence |
| --- | --- |
| R-0011-01 | The selected probe's [verification obligations](verification_obligations.json) and [recorded evidence](verification_runs.json) cover body conformance and public refinement under the bounded ADR-052 model. The fresh-import test checks the exact possible results `[-1, 0, 1, 3]`. |
| R-0011-02 | The probe returns `-1` when scoped thread startup fails. The native driver injects the failure and checks the result. |

The [required native concurrency runner](../../host_threads_target.py)
publishes the pinned `builtin` binding `1.2` using the existing hosted-thread
fixture. This publication lives in the native suite because the current
example catalog selects `builtin` `0.4.32`, which does not export the atomic
and scoped-thread providers used here. It re-authors and verifies the example, compares the authored tables
and structural call obligations to the checked-in publication, imports the
exact publication into a fresh catalog, re-verifies, and calls the native
probe at O0 and O3. Verification run records carry the check time and
toolchain identity, so an independent publication can have a different
snapshot ID. Import must preserve the checked-in snapshot and bytes.

The runner also verifies that the same probe with both flag accesses relaxed
fails its contract with the stale result `2`. That variant is a negative
verification case and has no published snapshot.
