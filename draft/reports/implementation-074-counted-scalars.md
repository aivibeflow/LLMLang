# U147 synchronous scalar control flow

Base `d51c089701f2ad9e0d5b9ebfbfe02a93bdfc1273`. This uses edition
2.5.8.1.1 through the existing unpublished unified-conformance server.
The ordinary route previously projected scalar bindings, writes, checked
arithmetic, branches, returns, exact direct calls and retained scalar
package calls. The AST also had a measured while, with separate async
computation, guarded byte and specialized renderer paths. The synchronous
scalar reader, named replay and shared lowering now support a finite
subset without changing the encoding, selection or edition gate.

## Why the expansion is complete

The canonical validator independently re-derives IncrementToBound.
The loop must immediately follow initialization of its counter with
a literal. Its only test is that counter strictly below a literal end.
The single top-level increment by one is the only counter write.
Both literals have the checked counter type. The last increment is at
most the representable end. Every fallthrough reaches the increment.
A guarded continue can skip a suffix only after that increment.
A guarded break disables all later copies of this loop and skips the
rest of the current one. Returns and checked failures keep their normal
exit order. Nested initializations execute in the containing iteration.

Consequently end minus start is an upper bound for every input. The
final failed comparison has no side effects. The proof and native paths
use the same guarded copies, including the call arguments and writes
in program order. The stored named text and semantic identity retain
the original loop, measure, identifiers and call site. Expansion is
limited to 1–64 possible iterations per loop, 256 visited statements
across expansion and twelve successive exit guards per iteration.
These are local implementation limits. Zero-trip loops remain refused
to avoid losing syntactic dependencies by erasing the body.

## Focused evidence

Run from draft/build/server with the usual Boogie and Z3 environment.

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --features unified-conformance --bin llmlang-server
python3 -B tests/unified_counted_scalars_e2e.py target/debug/llmlang-server
python3 -B tests/unified_mutable_scalars_e2e.py target/debug/llmlang-server
```

Both File and SQLite published
`3c897bdafb28023de62da4e92415ee03984f5e142ac6afde7fbf7c76c4bcfb60`
in disposable workspaces. Five loop bodies and one helper passed
verification. Each store reauthored the printed loops, checked semantic
body and implementation hashes, inspected the exact callee and required
contract edges and checked the stored call run. Both restored the other
store's clean Git checkout as unchecked and verified again. The five
exports produced 5,120 unchecked Linux x86-64 observations across both
stores, O0/O3 and all byte inputs. The mutable scalar regression also
passed both stores and optimization levels.

Each store refused nine edits without advancing the workspace revision.
Changing a bound, overflowing on a late iteration and violating the
pinned helper precondition on iteration three produced three confirmed
source counterexamples and refused commits per store.

## Remaining limits

General dynamic and non-unit bounds, additional guard shapes, arbitrary
break or continue placement, general iterator and unconditional loops,
discard, closures, borrowed or observed checked calls, and suspension
do not gain general scalar admission here. The retained package call
walker keeps iteration locals scoped. The positive call witness here
is a direct pin. No inference about all imported providers follows.
There is no new invariant attachment, assumption about termination,
native proof, historical rewrite or full-edition coverage claim.
