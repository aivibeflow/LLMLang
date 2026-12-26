# Hosted completion after a settled pair

This isolated follow-up starts at wave 8
`80a6bf66001c2387ad58c5562862cedde4cbe7cf`. It covers the selected
Linux x86-64 hosted AST and leaves the five scalar
[completion_work implementations](implementation-073-075-integration-wave5.md#ordinary-authoring-and-replay)
and their contracts unchanged. Those functions process decisions and
cold child polls. They do not own the pair runner or its completion views.

## Result that changed

In the [MCP test](../build/server/tests/unified_retained_completion_e2e.py),
the first pair can continue only after matching a cancelled waiter
and a worker returning 31. A second pair uses fresh admission controls.
Its reader borrows the first waiter's retained control. The second
pattern asks for successful results 0 and 19 and returns status 9 on
a match. The wave 8 verifier included 9 and marked both driver checks
unsupported. With the same source the driver domain is now 0, 1, 2, 4.
The result follows from a local path condition and the existing
assumed completion protocol.

```text
first pair not admitted or mismatched  -> return 2 or 1
first pair matches (None, Some(31))    -> both controls terminal
    fresh admission, old capture      -> reader normal result 7
    match (Some(0), Some(19))          -> impossible
    other settled outcomes            -> return 0
    second pair not admitted          -> return 4
```

The [result checker](../src/server/completion.rs) records the two
control identities only on a continuing match. It derives a separate
normal-return set for each selected one-parameter worker starting with
a terminal peer. It uses that set only when the captured binding is
one of the retained identities. The current slots are absent from that
map during their own execution. A new capture still has the ordinary
domain of −1, 0, 7. Cancellation of the reader itself produces no
normal value. Settlement says nothing about the other task's result.
An earlier cancelled outcome remains cancelled. Readiness never turns
it into a successful value and no observation retakes the old result.

## Source and cleanup obligations

The [ownership pass](../src/server/completion/ownership.rs) runs during
selected hosted call validation, including bodies without result rules.
For result contracts it also supplies `llmlang.hosted-local-ownership/v1`
evidence to the existing completion job and its exact cache key.

* Every cold expression has its own origin. Moves remove its previous
  binding. Only the submitted slots receive the two tokens. No local
  cold work can remain on mismatch, non-admission or an early exit.
  The structural check visits even a suffix that a currently selected
  worker makes unreachable. Every captured control must already exist.
* Outcomes are conditional on runner behavior. Non-admission owes
  disposal of both unpolled arguments. Admission requires both frames
  settled before a single pair take. A previously used control cannot
  admit another pair. Its view remains readable.
* Worker exits are indexed by statement, independently of result
  deduplication. Parameter zero is borrowed. The task grammar binds
  only consecutive completion views after it, so a count n denotes the
  release stack n through 1. An unavailable view returns before its
  binding exists. This distinguishes two exits returning −1 which
  release zero and one views respectively. A suspended wait records
  its actual borrowed view and live stack. If the inner wait is still
  live on cancellation, the registration and optional deadline must
  be disposed before the views. During a later forced yield the inner
  wait has already detached.
* The [source gate](../src/server/completion_protocol.rs) checks that
  the selected removal methods actually implement Drop. A method body
  alone does not identify the trait. It checks removal by the retained
  registration and timer keys, and the clone from the existing control
  target. Settlement or expiration may already have removed the entry.
  The obligation is a keyed cleanup attempt, with no claim about the
  number of successful map removals.

The existing 33-function source projection and nine registered
`ASSUMED` boundaries stay in force. These checks do not prove executor
dispatch, Rust destruction, wake delivery, progress or general task
scheduling. They give no new blocking, mutable borrow or foreign
permission. Native builds remain unchecked.

## Focused verification

All 10 focused Rust tests passed, including the five selected cleanup
mutations in the Drop and key validation test. All eight unchecked Linux
builds executed successfully.

| Temporary package | Version |
| --- | --- |
| Two-pair exclusion | `fa43d87cf65ed9552ac7014db887bc89db49f4da8b9e4628924ba5d17126f4d3` |
| Four-pair execution | `86f0daed4759d874a2212cb14617256cb166fc67e5d2b211313972a96aefc4d1` |

File and SQLite independently author the two drivers. The exclusion
case checks 14 conditional obligations, preserving the overall
`PARTIALLY_VERIFIED` status. It exports to clean Git storage, reimports
and reopens. Replacing a timer destructor name with a same-length
string in one isolated receipt and recomputing its integrity digest
leaves 13 checks reusable. Replay reconstructs and repairs the damaged
receipt. All 14 are reusable on the next reopen.

Four rejected edits per store exercise a spent binding, a leftover
future, an extra token across the first early exit and taking one token
twice. Rebinding the reader to a worker that returns 0 on a retained
peer keeps the public worker contract but brings status 9 back. Changing
the capture to the new second control also brings it back. Both driver
proofs become unsupported in each case and commit fails.

The second executable insists on an early return from a self-view,
cancellation of a waiter, successful completion of all three waits
on two retained views, and non-admission of a resubmitted control.
Only that sequence yields exit status zero. The negative theorem and
this executable each run at O0 and O3 on both stores. No current
catalog was changed and no full matrix was run.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- \
  completion:: completion_protocol:: concurrency_checks::tests::completion --include-ignored
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -B draft/build/server/tests/unified_retained_completion_e2e.py draft/build/server/target/debug/llmlang-server
```
