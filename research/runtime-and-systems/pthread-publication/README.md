# Candidate thread publication and join protocol

This bounded model checks the ownership protocol that the libc package will
need when it takes responsibility for thread creation and join. The target
boundary starts the worker with native stack and TLS and reports success or
failure. The package owns the unpublished handle until the start succeeds,
then makes it available for a single join claimant. The worker's returned
value becomes available to that claimant after native exit, including cleanup.
These responsibilities follow [ADR 053](../../../draft/adr/053-threads-coroutines-and-local-storage.md).

```mermaid
stateDiagram-v2
    [*] --> Prepared: reserve handle
    Prepared --> Failed: native start fails and release
    Prepared --> Available: native start succeeds and publish
    Available --> Claimed: one caller takes handle
    Claimed --> Returned: observe exit and return result
```

The diagram shows the caller-facing ownership path. The model splits start from
publication and schedules worker return and cleanup independently. It therefore
includes a worker exiting before publication and a caller claiming the handle
before worker exit. A reservation is an abstract ownership token. A claim
moves ownership from the shared registry to the winner. The model does not
encode a stack address or an actual operating system handle.

## Scope and alternatives

The model explores one creation attempt and two competing join callers.
A failed start must leave the token unpublished and release the reservation.
The shared registry must allow at most one claim. A successful join must
observe a worker exit after the worker wrote its result. A caller that cannot
claim contributes no successful join transition. The existing native C
fixture exercises public error codes, self-join, and fault injection for the
hosted adapter. [Hosted adapter fixture](../../../draft/build/server/tests/pthread_target.py)

A mutex-protected registry can implement the atomic claim step directly. A
package implementation using a compare-and-exchange needs the same exclusive
claim property and a release/acquire publication protocol. The model abstracts
the atomic claim and the completion observation. It does not derive either
property from actual atomic access order, validate FLS or TLS pointer
lifetimes, or cover cancellation, handle reuse, and scheduler progress.
An implementation proof must establish that an acquire observes the relevant
release before exposing the result, as discussed in the
[release sequence study](../../language-design/RT-04/RESEARCH-SCENARIO-114-RELEASE-SEQUENCES-AND-ACQUIRE-RELAY.md).

## Reproduce

Run from this directory with Java 17 or newer and the TLC jar.

```sh
python3 check.py /path/to/tla2tools.jar
```

The runner uses one TLC worker and prints the revision, elapsed wall time in
seconds, distinct states found, and any violated invariant. The
[recorded run](results.json) found 17 reachable states for the candidate and
detected all four injected faults. The state counts for broken protocols are
counts up to the first counterexample. These results establish the stated
safety invariants for the bounded abstract protocol. Runtime correspondence and
the LLMLang package migration remain open.
