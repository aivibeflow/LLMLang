# Grant consumption and deferred completion

This extends the [local handoff checks](implementation-074-permit-handoff.md)
from `d3ca8cdfd25b496e5d518a32125f6def49e52e31`. The two transitions
belong to **different** paths. A heavy dispatch can own a policy grant.
An ordinary running task can register a blocking call. The source
rejects starting a blocking call on a heavy slot.

## Source correspondence

The [checker](../src/server/completion_protocol/deferred.rs) uses
the actual [embedded task source](../src/server/native_local_tasks.rs)
and [policy source](../src/server/heavy_policy.rs). It projects the
selected inherent methods via syn. It matches the guards and ordered
effects for the transitions below. It separately pins the full method
syntax including signatures and the surrounding statements. Both checks
must succeed. The added ten methods cover slot identity, wake,
finish_pending, four blocking operations, policy quantum, settlement
and discard. The previous 33 methods and three supporting methods
retain their own pins. The ordinary completion protocol includes this
additional evidence even if a particular caller never requests a grant.

| Evidence | Digest |
| --- | --- |
| Additional method map | `4fa381c6517c343bfbc508ea02b2567cfeaaccb169dedd6fdfd84379b074f9c2` |
| Previous model without this addition | `372ddb0c6ab08ff2a85af09ad68783c70040fda7a8dc872569f84702598e1723` |
| Extended model | `896836d46af18d66a7fc80325f2278cf803a74b4e49f375c6230e90d806d4100` |

### Policy-grant settlement

Assume exclusive state access, a current cleaning interval and the
[prior arithmetic premises](implementation-074-permit-handoff.md#arithmetic-conditions-on-the-successful-path).
For the policy arm, the configured lane must own the supplied live
grant ID for this dispatch. Its fair group must exist when applicable.
The holder supplies those facts. A numeric ID alone does not establish
ownership. The dispatcher unconditionally takes the permit and releases
one live lane position on this successful terminal commit. Only then
does it enter the optional policy arm, before lane CPU accounting and
the outstanding decrement.

| Policy | Measurement | Policy effect | Lane charge | Sets clock_failed |
| --- | --- | --- | --- | --- |
| FIFO or uniform | Missing or regressed | Skip settlement and discard ID | None | Yes |
| FIFO or uniform | Valid | Settle ID | Measured delta | No |
| Fair share | Missing or regressed | Skip settlement and discard ID | None | Yes |
| Fair share | Valid, service fits u64 | Add service and settle ID | Measured delta | No |
| Fair share | Valid, service overflows | Fail addition and discard ID | Measured delta | Yes |

Existing clock failure stays set. On overflow, checked addition returns
before assignment or removal. Thus the caller still owns the live
ID for discard. Failure to charge the fair group does not suppress
the separate u128 lane charge. Success reports the measured delta
and, for a quantum, the excess above it clamped at zero. The table
checks exactly one grant removal on every row. Missing IDs are rejected
by the policy API. The outer discard uses `expect` and cannot accept
an unknown ID as a valid handoff.

### Blocking receipts and deferred cleanup

On a valid non-heavy running slot with no cancellation or existing
call, the checked counter increment reserves a new invocation. At
u64::MAX the function returns None before writing. Freshness assumes
the same non-resetting counter and state owner. Receipt lookup requires
the current task and invocation. The polling API uses `expect`, so a
stale poll is outside its domain.

The 28 rows cover five slot states (free, pending, abandoned, delivered
empty and delivered value), six events and the two excluded free-slot
polls. The events are a mismatched completion, either matching completion,
abandonment and polling with or without cancellation.

* Abandoning an unresolved call suppresses delivery but retains the
  reservation. Only its matching completion clears that reservation.
  Abandonment after delivery releases the stored receipt.
* Stale and duplicate completions cannot rewrite a stored result.
  An accepted completion attempts a wake. A waiting slot becomes
  runnable once. A running slot records a pending wake. The Boolean
  reports the enqueue, so false alone cannot indicate rejection.
* A matching poll without a receipt stays pending. Delivery consumes
  the receipt and frees the slot. Cancellation suppresses the payload.
  A delivered empty result is distinct from a pending call.
* With a current running slot and pending call, cleanup dispatches
  DeferredExit. The ordinary slot has no permit. It enters Waiting,
  retaining its completion waiters and outstanding count. The driver
  stores Some(value) for the task and continues before frame cleanup.
  A later dispatch takes that saved outcome before considering
  cancellation or a fresh poll. This also preserves Some(None).
  If completion has arrived, cleanup can enter Cleaning. Terminal
  settlement still requires the prior cleanup and commit premises.

No progress assertion connects these isolated calls. In particular
the proof does not provide a native worker, a correct external result,
a delivered wake or a subsequent dispatch.

## Verification

All 13 focused Rust tests passed. Seven source mutations changed
the derived relation and six more failed extraction. All 33 direct
probe cases passed at each optimization level, including retention
and final transfer of the original waker. Both stores passed replay
and all eight hosted builds executed successfully.

The [independent checker](../build/server/tests/deferred_checks.py)
uses Z3 integer and array constraints for the five policy paths, u64
bit vectors for invocation exhaustion and finite checks on all receipt
rows. It checks the measured arithmetic, unchanged service on overflow,
single removal, optional overrun and receipt consumption. Five altered
policy tables and five receipt mutations fail these checks. Removing
the counter exhaustion guard allows wrap to an earlier counter value.

The [direct probe](../build/server/tests/fixtures/deferred_grant.rs)
compiles the selected modules with `llmlang_pinned_heavy_policy`.
At O0 and O3 it exercises 15 policy/sample combinations, one additional
u64 service overflow sequence, 16 blocking combinations and invocation
exhaustion. Samples and completions are supplied locally. These are
observations of compiled methods without actual external I/O.

The [MCP test](../build/server/tests/unified_retained_completion_e2e.py)
authors both hosted programs on File and SQLite. It imports a clean
export, substitutes the previous model hash in one private receipt and
damages timer cleanup in another, recomputing both envelope digests.
Reopening reuses 12 checks and repairs both, then reuses all 14. The
two hosted executables exercise ordinary pair behavior. The synthetic
probe separately exercises the policy configuration. Native output is
unchecked. All nine primitives remain **ASSUMED** and the package is
PARTIALLY_VERIFIED. This does not establish mutex, allocator, external
worker, scheduler, destructor, clock or liveness correctness.

Run from the repository root.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- \
  completion:: completion_protocol:: concurrency_checks::tests::completion --include-ignored
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -B draft/build/server/tests/deferred_checks.py
python3 -B draft/build/server/tests/unified_retained_completion_e2e.py draft/build/server/target/debug/llmlang-server
```
