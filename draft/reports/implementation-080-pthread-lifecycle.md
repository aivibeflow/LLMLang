# Hosted pthread adapter checks

Base `8f73ee4834e8572f1913691030be0b4a2920fa37`. The ordinary MCP
authoring attempts for the archived pthread_create and pthread_join bodies
stop at the unified profile's CMutPtr<U64> and CMutPtr<CMutPtr<Void>>
signature gates respectively. Both C exports remain comparison-only.
The five raw Linux scalar approvals supply no pthread authority.

## What is checked

The [MCP replay](../../tools/bootstrap/check_pthread_lifecycle.py) publishes
an isolated libc **test package** with no imports. Its versions and bindings
do not replace any shipped package. It reconstructs the three archived
scalar decisions for input status, claim denial and optional output, and
authors seven ordinary functions with exact Boolean postconditions. The
[receipt](implementation-080-pthread-lifecycle.json) pins the version,
implementation and contract pairs, function, binding and obligation tables,
Linux target and generated Boogie source. Cold Git imports into File and
SQLite each verify ten bodies and refinements, then reuse ten verdicts.
A changed target, binding or generated source digest fails build replay.
Each removed condition must produce a confirmed source counterexample
for that particular implementation.

| Local phase | Verified decisions under supplied inputs |
| --- | --- |
| 0, preparing | Match entry and context before starting. Register only a started, unregistered worker. Discard only before start with no registration. |
| 1, registered | Expose a newer ID in this serial harness. Require a registered, matching generation and exclude self-join before claiming. |
| 2, claimed | Require matching generation and observed exit and cleanup. Neither a timeout nor cancellation is completion evidence. |
| 3, settled | Write only for a successful wait with matching generation and present output. |

The verifier proves these decisions for their scalar inputs. Registry
atomicity, actual phase changes, pointer validity and worker execution
are outside that proof. The [native witness](../../tools/bootstrap/pthread_lifecycle_witness.rs)
links the emitted functions with the exact hosted runtime sources pinned
by the [archive comparison](../src/server/libc_pthread_archive_comparison.rs).
It uses one known callback and a boxed context retained through wait.
The provider reserves a nonwrapping ID before spawn, registers the moved
worker under a mutex and removes it on claim. Sequentially created IDs
increase in the witness. No ordering between concurrent publications is
assumed. A second claim fails while the winner still holds the claim.
Separate compiler probes reject repeated registration, repeated wait and
sending the claim to another thread.

Each store exercises O0 and O3 with output present and absent and injected
spawn failure. The failure run observes EAGAIN, no callback and unchanged
handle and context. The witness checks timeout and cancellation as rejected
decision inputs only. It never interrupts a live wait. The C test separately
executes the archived generated veneers at both levels, including host and
LLMLang errno preservation, null result, self-join without consumption,
stale generation and a pthread key destructor visible after join. Source
and direct requirement mutations exercise the archive comparison.

## Still required for a foreign adapter

Under [ADR-053](../adr/053-threads-coroutines-and-local-storage.md), a
known provider must bind the exact target, entry ABI, callback behavior
and context lifetime across transfer. A caller must supply writable,
nonconflicting output when used and keep any returned pointer valid for
its receiver. Failed start must leave no running worker or published ID
and settle input ownership once. Successful start needs unique registration
even if the worker exits early. Claim needs exclusive join authority for
the current generation and atomic classification and removal. Wait must
consume the claim once and acquire terminal cleanup before result access.
A failed or interrupted wait needs an explicit disposition for the claim,
worker and context. No timeout, cancellation, unwind, general foreign
ownership or progress policy is inferred here.

## Focused reproduction

Use Linux x86-64 with the conformance toolchain, Git, cc, timeout and
strace injection.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -Bu tools/bootstrap/check_pthread_lifecycle.py \
  draft/build/server/target/debug/llmlang-server "$(mktemp -d)/replay"
cargo test --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --lib -- libc_pthread_archive_comparison::
```
