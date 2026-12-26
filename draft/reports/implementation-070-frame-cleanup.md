# Cancellation at a local stackless frame boundary

This change applies to the reviewed Linux x86-64 local cancellable pair.
The driver owns each cold computation and transfers it once. A worker
can borrow one cancellation control and hold completion views over a
suspension. The existing ownership checker counts the live views at each
exit and orders cancellation of a live wait and its timer before those
views. The runner drops the frame before clearing locals and publishing
the result. These guarantees depend on **ASSUMED** hosted primitives.

## What changed

* A request on the current slot still permits a synchronous return in
  that poll. Yield parks on the first poll. Both timed wait forms check
  the waiter's cancellation even at a zero deadline. No normal result
  from beyond such a checkpoint is attributed to the requested slot.
  A request on a peer leaves the caller's own continuation available.
  The peer-before-terminal calculation remains separate for this reason.
* For a worker borrowing a detached control, replay its result domain
  with that control restricted to stay fresh. If the matched normal
  result is impossible under this restriction, the control must have
  been requested by the end of this pair. Carry the fact only through a
  successful non-tail match. A later admission using that control owns
  the cold token but drops it unpolled. Its receipt records the earlier
  pair site and an empty normal result domain. Admission failure and
  mismatch remain possible. No progress or dispatch order is presumed.
* The proof job still reconstructs selected worker bodies, signatures,
  contracts, operation edges and reviewed protocol assumptions. No
  runtime source, primitive authority or package format changed.

## Exact boundary

ADR-053 specifies by-value transfer in general. The current hosted AST
in `canonical_ast/hosted.rs` accepts only zero arguments or one
`TaskCancelRef` on these workers. The matching driver can construct a
cold token only with that borrow or no arguments. The scalar computation
route also requires scalar signatures. Neither route carries an owned
record alongside an exact release binding into an admitted frame.
Supporting one requires a typed move at cold construction, frame liveness
through suspension, and replay of the selected release and required
public mask at non-admission, cold cancellation, parked cancellation,
error and ordinary exit. It also needs matching lowering and a nonblocking
helper closure. Synchronous static release proofs alone cannot supply this.
T07b stays partial. The explicit hosted diagnostic is tested with a real
owner and selected synchronous releases under both zero and all effects.

## Focused reproduction

Run in `draft/build/server` with the repository toolchain.

```sh
cargo build --offline --locked --features unified-conformance --bin llmlang-server
cargo test --offline --locked --features unified-conformance --lib -- completion:: completion_protocol::
python3 -B tests/unified_frame_cleanup_e2e.py target/debug/llmlang-server
python3 -B tests/unified_completion_capture_e2e.py target/debug/llmlang-server
python3 -B tests/unified_cleanup_effects_e2e.py target/debug/llmlang-server
for level in 0 3; do
    rustc --edition 2021 -Copt-level=$level --test ../../src/server/native_local_tasks.rs -o /tmp/frame_tests$level
    /tmp/frame_tests$level --test-threads=1 pre_cancelled_frame parked_frame_settles request_during_cleanup completed_frame_is_dropped
done
```

Both stores produced 14 identical checks after Git import for
`63c05a8597affe49a5257accecc071e39317bc6b08aa3967bf7b4bcb5cc27b51`.
The driver excludes exit 9. Rebinding the request worker to yield and
return 5 under the same result contract makes 9 possible again and
blocks commit. Rewriting the cancellation site key and recomputing
receipt integrity forces exactly one reconstruction. The fixture also
rejects reuse of a spent cold token and leakage of an unsubmitted one.
O0 and O3 execution and the four direct runtime checks at each level
are **UNCHECKED** observations.
