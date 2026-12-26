# Owned first events on an exclusive iterator input

[ADR-045](../adr/045-generic-builtin-interfaces.md) gives a single event
on a mutable iterator its post-event state on either normal return.
[ADR-046](../adr/046-generic-user-functions.md) requires explicit
specialization and parametric ownership checking. The
[ordinary MCP test](../../tools/bootstrap/check_owned_events.py)
publishes two Linux callers with the signature
`(cursor: MutIterator<ByteVec>) -> Option<ByteVec>`. The first directly
returns a single call. The second has this shape, with pin pairs
abbreviated here.

```text
{
    let left = call::<ByteVec>("next", "event", cursor);
    let right = call::<ByteVec>("next", "event", cursor);
    call::<ByteVec>("selector", "empty", left, right)
}
```

## Source and proof boundary

The input is an exclusive receiver. The caller does not construct or
own the iterator. Each pull reborrows the same receiver, releases that
reborrow before the next operation and transfers its owned Option
into a distinct slot. The second input state is the first post-state
even when the first result was absent. State numbers identify program
points, with no assumption that internal iterator state must change.
The exact body projection excludes other reads, aliases, assignments,
early exits, captures, explicit reference arguments or retained borrows.
A single pull returns the moved slot without observing any later event.

The first-event provider is the existing portable stdlib.next.
Verification requires its exact typed source, rule, body conformance
and caller refinement. The consumer is independently checked under
`<T>(first: Option<T>, second: Option<T>) -> Option<T>`.
Its empty function contract supplies no payload or selection theorem.
The checker reprojects the two admitted match bodies and compares the
canonical body against the exact pinned provider. A third provider with
the same signature and contract that always returns None is refused
for this proof. The selected branch moves one payload out and ordinary
scope cleanup drops the unselected option. No payload operation,
copyability, comparison, or byte layout is assumed about T.

The SMT check uses independent yield tags. Each yielded ownership
identity must occur exactly once across the result and cleanup, each
absent slot zero times. A discarded owner exists exactly when both
events yield. Selection respects the preferred slot when present.
The single-event query has no variable for a later event. Receiver
identity and release follow from the source shape and provider contract.
The proof is conditional on normally returning, ownership-conforming
iterator events. It gives no fusion, eventual return, arbitrary
iterator construction, general borrow return or allocator theorem.

## Exact selection and replay

| Direct provider | ImplHash |
| --- | --- |
| First event | 1eda5da52fce5accec677611290fdbdfe6ddb45040b5ed2d3ba64d56065949ac |
| Prefer first | db2b39136f80efa83b433e18c264ccb1eba6e291ba1c32b08de4e484f3284cd2 |
| Prefer second | f21d6ae1ae83a9d5018d2c13ab5fed53be9c39d3eedce48c89e337f797a00107 |

[ADR-029](../adr/029-caller-scoped-verification-obligations.md)
groups repeated direct applications of the same specialization and
requirement in one caller. There are three compatibility rows and
four ordered invocation records across these two callers. Each
invocation digest binds caller ImplHash, ordinal, obligation hash and
the exact receiver-state transition or ordered consumer transfer.
The two pulls share the same provider obligation but have distinct
digests. These records accompany the caller proof. They introduce no
new persistent call-site table. After a repin the workspace also rechecks
the previous immutable pair caller. The test checks that identity separately
from the two active callers.

File O0 and SQLite O3 both rederive BodyHash, verification context,
obligation and invocation identities through authoring, verification,
commit, clean Git recovery, restart and re-verification. Repinning the
selector changes all three pair-site digests and preserves the single
caller. Each store rejects a mutated next body, 25 invalid caller or
provider selections, stale build inputs and transplanted obligation
and verification-run tables.

| Temporary selection | VersionHash |
| --- | --- |
| Prefer first | 1f8bd51c8046618ff5ff8ea9b056485c8c507102d4c2cfd190e035b0bb6f2472 |
| Prefer second | eb868252d0062f355d9b39126b3b035746d3d54a4f0e3e58c1e577fb63a85270 |

Both stores reproduce ledger
`70a3382a02e0fc6a4bf0011a5f89177adde09c59898d6dbd3ca7f7a9f2dd5f97`.
The unchecked native witness uses equal contents in distinct live
allocations. It checks all four pairs of event tags, calls again on
the same receiver, observes absence followed by a yield and counts
deallocations before and after dropping the returned owner. This
extends the [shared-chain evidence](implementation-046-iterator-chain.md)
through the existing parameter convention only. The general local
iterator annotation and construction gates remain unchanged.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::owned_event named_function_text::iterator_chain named_function_text::sum_call named_function_text::parametric_sum
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- iterator_chain:: owned_event::
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -B tools/bootstrap/check_owned_events.py draft/build/server/target/debug/llmlang-server
```
