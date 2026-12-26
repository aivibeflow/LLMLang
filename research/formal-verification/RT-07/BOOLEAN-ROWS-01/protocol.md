# BOOLEAN-ROWS-01 — Prospective verification protocol

Await coordinator authorization and remote verification of this separate
protocol commit. No observations are registered here. The proof and fixtures
were developed together. This is a reproducibility and discrimination check,
with no held-out claim. See the [mechanism and proof boundary](README.md).

## Inputs and decision

For `certificate-source-correspondence/c4`, can a clean build of the actual
Boolean history checker enforce complete refutation, conditional on the
specified evaluator, and can an independent reviewer detect a skipped row?
Only consider adding this proof to a future checker gate if every check below
passes. A skipped valuation can leave a model even though the payload length
is correct. Prior finite replay cannot establish universal coverage.

Use implementation `f30bdcbf9ecdb8674b33b1e34d985e1b58b7bad6`,
tree `4ffa30e6dfa5f8b1ab37bbc7334272b19bbfabc6`, on
`b307498fc398b81221df6a74e252b648e6c8c312`. Its base and integrated main
`a059d732f4d629e09a2e4cf010a732895e943311` both have tree
`0200659cf91461857f56fea887d37d481648044a`.
Freeze the entire implementation tree, including the production module,
test in boolean_certificates.rs, proof harness, sequence_proof.rs consumer
and draft/build/server/Cargo.lock. No moving branch references.

Use Linux x86_64, rustc 1.100.1, Python 3.12 and
[Verus 0.2026.12.20.7c69201](https://github.com/verus-lang/verus/releases/download/release/0.2026.12.20.7c69201/verus-0.2026.12.20.7c69201-x86-linux.zip)
(archive SHA-256 `eadaef1792343e7bb8c220d63411d228d898085f5a66bca79e15754cf443b365`,
bundled Z3 4.16.0). Prestage locked dependencies. One local clean checkout,
two Cargo jobs, no network during checks, 15 minutes overall, one attempt per
command, no paid CI. Stop for missing prerequisites, timeout, or disagreement.

## Ordered independent checks

1. Record the protocol and implementation commit/tree pairs, tool versions,
   archive digest, clean status, actual commands, elapsed time, exit status,
   stdout and stderr per command under a fresh evidence directory outside the
   checkout. Preserve failures. An independent reviewer must compare the
   annotated source with the production file, confirm executable statement
   identity and trace the callback from sequence_proof::solve through replay,
   Query::parse and Query::check. Reject any unreviewed assumption.
2. Run the two README commands in order with CARGO_NET_OFFLINE=true,
   CARGO_BUILD_JOBS=2 and CARGO_PROFILE_TEST_DEBUG=0. Require zero exits,
   four Verus checks with zero errors, both named Rust tests in
   boolean_certificates::tests passing and no failed tests. Independently
   derive the false indices from a, b in low-bit-first order. Check annotation
   only on success, refusal of missing, extra, out-of-range, true-selection,
   stale-key and wrong-arity inputs, and no report changes on refusal.
3. In a fresh disposable copy of that tree replace exactly one occurrence
   of `let mut row = 0;` with `let mut row = 1;` in
   draft/src/server/boolean_rows.rs. Keep the harness and contract unchanged.
   Save the one-line diff. Repeat only the proof command. Require a nonzero
   exit and a verification failure of a row invariant or postcondition.
   A build error, changed anchor or resource failure is inconclusive.
   Independently exhibit the counterexample with one valuation and one
   true assertion, a matching 64-byte key and one zero witness byte.
   Reject the proposed gate if the mutant verifies.

A pass permits only the scoped gate recommendation. Document independent
review, raw logs and unresolved assumptions before reporting results. No
Logos axiom, proof CI receipt, package replay or study closure follows.

## Prospective amendment for main ancestry

For the single pending independent repeat, use the implementation and
protocol replay below. This amendment changes only commit ancestry. The
original pins remain the provenance for each byte-identical tree.

| Input | Original commit | Replay commit | Shared Git tree |
| --- | --- | --- | --- |
| Base | `b307498fc398b81221df6a74e252b648e6c8c312` | `a059d732f4d629e09a2e4cf010a732895e943311` | `0200659cf91461857f56fea887d37d481648044a` |
| Implementation | `f30bdcbf9ecdb8674b33b1e34d985e1b58b7bad6` | `4d8302107437bccc5ac7bcf1727a8c108d624d73` | `4ffa30e6dfa5f8b1ab37bbc7334272b19bbfabc6` |
| Protocol | `ca9b53f7eb9d52bcfedf540ab5ce652ee0f80ebc` | `6e2cd825bbfc7885f7723a0de37ca5024ff6b1ee` | `9fb30dc9e1d76f4ed4bc8fd45cb58b4f07ecdf04` |

Record the remotely verified amendment commit and tree alongside the
protocol and implementation pairs. Use the replay implementation checkout
for both the clean check and the disposable mutation copy. Keep the proof,
consumer, fixtures, tools, order, budget, mutation and decision rule above
unchanged. Exclude changes from other research branches. Coordinator
authorization remains pending. This amendment records no measurement.
