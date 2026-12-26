# Local permit accounting and cancellation at terminal dispatch

This extends the [terminal dispatch check](implementation-074-terminal-dispatch.md)
from `6676f4dc4908983d9a8ffdbc41aa9c201732c3aa`. The selected
[Linux runtime](../src/server/native_local_tasks.rs) and its nine
primitive contracts are unchanged. All nine remain **ASSUMED**.
The new result concerns individual method calls on isolated mutable
state. A caller still has to establish their entry conditions.

## Where the checker reads the code

The [extractor](../src/server/completion_protocol.rs) selects inherent
methods in the embedded production module. The original 33-function
digest remains fixed. Three supporting method hashes form a separate
pin covering the signature, attributes and implementation of
`Slot.blocking_pending`, `State.running_dispatch` and
`State.running_slot`. A test-only replacement of the first method
preserves the old 33-function digest but fails this additional check.

[The handoff checker](../src/server/completion_protocol/handoff.rs)
matches the selected Rust blocks, including branch conditions,
statement order and the destinations of writes. It specializes
`request_cancel` outside test transfer and specializes the permit
branch to **no policy grant**. This also works when the policy field
exists and holds None. No call to policy settlement or discard is
covered. Unsupported syntax in an executed branch fails extraction.
The derived guards, effects, cancellation rows and helper hashes enter
the model as `llmlang.local-handoff/v1`.

## Local implications

1. [Request](../src/server/native_local_tasks.rs#L332) requires a valid
   slot and ordinary queue operations. The 24 cases combine six
   execution states, the previous request bit and the pending bit.
   A prior request or terminal execution returns None without writes.
   Otherwise the request bit becomes true. Only a waiting slot with
   no pending blocking call becomes runnable, appends its task index
   and returns Some(true). All other accepted requests return
   Some(false), including a first request during cleaning. The next
   request cannot enqueue it again. This says nothing about whether
   the computation observes the request.
2. [Cleanup entry](../src/server/native_local_tasks.rs#L546) requires
   the current running slot, matching worker and generation. A blocking
   call with no receipt reaches the call to `finish_pending` with
   DeferredExit, no move and no CPU sample. The branch returns false
   if that call returns. The proof stops at the call. With no blocking
   call or any delivered receipt, including an inner None, the slot
   clears blocking state, enters Cleaning and returns true. This is
   before the driver's frame and local cleanup. It does not certify
   that any destructor runs.
3. [Terminal commit](../src/server/native_local_tasks.rs#L456) still
   requires the current Cleaning slot to succeed. Rejection precedes
   all writes. Success transfers the entire waiter map, sets Terminal,
   takes the optional permit, accounts for it, decrements outstanding
   once and returns the transferred map. An unchanged second attempt
   fails before another take. This is a local write order under
   exclusive access. Other threads' visibility is outside the result.
   The caller using `expect` requires a successful commit.

### Arithmetic conditions on the successful path

Assume a positive outstanding count. A present permit requires an
existing heavy lane and positive live count. Each held permit reduces
live by one, even if sampling fails. The caller supplies samples.
When a start exists assume start ≤ last_cpu. The filter accepts
exactly two present samples with finish ≥ last_cpu. The measured
path records finish for the dispatch worker alone and adds
`u128::from(finish - start)` to charged CPU time. This requires
the sum to fit u128. The missing or regressed path preserves both
history and charge and sets clock_failed. A previous failure remains
set on both paths. The no-permit path leaves lane accounting alone.

The selected arithmetic has no recovery branch for count underflow,
an inconsistent start or accumulator overflow. These bounds are local
premises. They are not inferred from successful executions. For
example, start 2, last_cpu 0 and finish 1 pass the runtime filter but
cannot give an unsigned duration. A previous charge of u128::MAX
cannot accept another nanosecond. Nothing here asserts reachability
of these malformed states.

## Evidence and limits

All 12 focused Rust tests passed. The new test rejects nine changed
transition projections, five unsupported source mutations and one
test-only helper replacement. All 624 synthetic cases passed at each
of O0 and O3. Both stores passed receipt regeneration and all eight
unchecked hosted Linux builds ran successfully.

* [Independent Z3 checks](../build/server/tests/settlement_checks.py)
  use integers with target width constraints and a symbolic array
  for every worker's finish history. No counterexample exists to
  the measured, failed and release postconditions under the premises.
  Six altered accounting rules and two changed cancellation rows
  admit counterexamples. Two additional satisfiable queries witness
  missing subtraction and accumulation premises. The cancellation
  and cleanup conditions are checked by finite enumeration and
  structural comparison.
* [The native probe](../build/server/tests/fixtures/terminal_dispatch.rs)
  runs 576 synthetic dispatch cases per optimization level. Each of
  the previous 96 cases now runs without a permit and with five
  sample combinations covering missing start, missing finish,
  regression, equality and the largest u64 delta reaching u128::MAX.
  It retries each commit and compares waker identity and accounting.
  Another 48 cases per level exercise repeated cancellation, including
  16 running cases that also call cleanup. Observing a deferred exit
  in this probe does not prove its implementation.
* File and SQLite use the [ordinary MCP test](../build/server/tests/unified_retained_completion_e2e.py)
  with the same package versions as before. The old model hash
  `8cd870384f7c1cb423600e628b98213f51bbb09f1abbb1fe234f0e66ef91f808`
  omits the handoff. The new hash is
  `372ddb0c6ab08ff2a85af09ad68783c70040fda7a8dc872569f84702598e1723`.
  The test substitutes the old model hash in one private receipt and
  damages timer cleanup in another, recomputing both envelope digests.
  Replay after clean import must reuse 12 checks, repair both and
  reuse all 14 on reopen. The two hosted programs exercise the normal
  pair path. The separate probe supplies synthetic held permits.

Actual mutex exclusion, scheduling and progress, clock readings,
waker delivery, destructor execution, external I/O and policy-grant
effects remain assumptions or outside scope. No primitive was
promoted and no public interface or package row changed.

Reproduce with the [focused commands](implementation-074-terminal-dispatch.md#focused-evidence)
from the preceding checkpoint, using the current sources.
