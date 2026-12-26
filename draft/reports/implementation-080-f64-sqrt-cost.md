# Exact F64 square root scheduling diagnostic

Starting point `e9cea6f1bb05018db605e3da5b9b2ec6c99b16e6`.
**Keep the existing production schedule.** This checkpoint adds a
reproducible inventory, false-result controls and timing evidence.
The experiment did not establish a safe complete-proof improvement.
The production verifier is byte-for-byte unchanged.

## What is being proved

The actual provider is
`f90f7f390fcb960b10ace69420f8a072a933a1a6d34b8dd7af6264b966e02a20`.
Its successful summary path needs the four exact provided contracts
of the two normalized roots, the subnormal helper and the final
reconstruction helper. The forwarding caller
`50ad1952bb775db2ec88bea71dcf5b992e9c9da8d2f884e8ac459d8598bf76a8`
requests the same strong guarantee
`bb0af53b5351270ec65d0c4da05547ae02d64e492693d02476471920db9802f4`.
The selected interface exposes only
`2dd95ba8e0fe04433a58c2826d3116fd6b4ad1134eff542dbb9714de89b4daaa`.
When eligible, the caller consumes that exact bound triple. If the
provider is unresolved the caller can expand through lower summaries.
Timing that path does not measure a successful public-bound proof.
The driver checks the actual direct and bound evidence on complete runs.

The provider contract has 88 guarantees. Four handle signed zero,
positive infinity, negative nonzero non-NaNs and NaNs. Another requires
coverage of all positive finite encodings. The remaining 83 guards
partition the positive finite domain into 52 subnormal and 31 normal
cases. The driver reads the masks from the maintained plan. For each
mask m with value v, v lies inside m, the minimum is positive and the
maximum v OR complement(m) is below positive infinity. Each pair
disagrees on a shared fixed bit. Their cardinalities sum to
`0x7fefffffffffffff`, exactly the number of positive finite encodings.
The coverage disjunction contains these same masks. The diagnostic
does not rely on this inventory to elide any part of a proof.

## Candidate and smallest observed blocker

The verifier normally decomposes a guarded conjunction into sequential
implications, retaining each established implication in the next
antecedent. For each normalized rule it checks the fraction, exponent,
canonical reconstruction, finiteness and exact result. The experimental
path sent the original guarded conjunction once with the original
domain, every body constraint and every observation. This avoids
rebuilding two square-root cones across the five queries. It preserves
the obligation because the negation asks for a counterexample to at
least one conjunct under the guard. Any such model also fails the
first false conjunct in the sequential proof. Conversely any sequential
counterexample falsifies the conjunction. There are no new free symbols,
no changed exceptional-value semantics and no inter-job memo.
The 16 s dense query cap and 240 s family cap were unchanged.

On File the candidate pilot timed out on the guard
`(bits(value) & 0x83f0000000000000) == 0x01f0000000000000`.
This leaves five exponent bits and all 52 fraction bits free. The
contract requires the result fraction from the normalized root with
exponent 1023, the exponent calculated from the biased input exponent,
bit-exact reconstruction of the canonical square root and a finite
exact result. Both provider and expanded caller summary attempts
reported this guard. Both matched candidate providers instead stopped at
`(bits(value) & 0x81f0000000000000) == 0x0100000000000000`,
with six free exponent bits. The expanded File caller also failed there.
The expanded SQLite caller failed at the five-free-bit guard.
These failures concern individual
normalized implications before completing the provider. A provider
timeout cannot authorize its public summary.

A local Z3 4.13.3 probe used captured current File declarations and body
premises for the five-free-exponent-bit case. Fixing bit 62 to zero or
one covers the two disjoint halves. A model restricts by reading that
bit and the remaining four exponent bits. Reconstruct the input by
concatenating the zero sign, selected bit, four free bits, low six
exponent bits 011111 and 52 free fraction bits. Other symbols are
unchanged. Both halves returned UNSAT in 0.414 and 0.933 s. The same
whole unsplit replay returned UNSAT in 1.104 s. This single diagnostic
does not establish an end-to-end improvement. No extra split ships.

In another offline probe the final equality under the guard with
mask `0x8030000000000000` and value `0x0010000000000000` took
13.732 s alone versus 1.535 s for the entire guarded conjunction.
A fixed exponent 0x600 reconstruction leaf took 0.644 s versus
0.816 s for the conjunction. These were stand-alone checks of
captured formulas. Timing varies with solver state and host load.

## File and SQLite results

Each row is a fresh, isolated five-provider plus one-wrapper closure via
ordinary MCP. The two matched baseline providers verified with identical
complete provider rows including all four direct summaries. Both match
the successful provider rows of the earlier File base1 and base2 mixed
runs exactly. Both baseline callers consumed the correct public bound
triple. Both were still pending at the family deadline. The matched
candidate lost the verified provider on both stores. A larger number of finished
cheap checks after an early timeout cannot compensate for that loss.

[Measurements](implementation-080-f64-sqrt-cost.json) include the ordered
identity digest, verified-row digest, root evidence and diagnostics,
per-guard candidate wall times, server CPU excluding Z3 and solver time
in seconds. Distinct incomplete verified subsets have different evidence
digests. Partial runs omit direct solver starts. All jobs had zero prior
verdict and history hits. Provider and caller columns give elapsed solver
time including any fallback in that job. None of these incomplete
workspaces establishes a solver saving.

| Run | Verified / 16 | Wall s | Provider s | Caller s | Caller attempt |
| --- | --- | --- | --- | --- | --- |
| matchfinal-file | 7/16 | 241.257 | 167.467 | 61.654 | public bound |
| matchroot-file | 14/16 | 110.768 | 47.019 | 48.757 | expanded |
| matchfinal-sqlite | 7/16 | 240.984 | 167.893 | 62.250 | public bound |
| matchroot-sqlite | 14/16 | 146.695 | 56.005 | 74.062 | expanded |
| trace-file | 14/16 | 196.553 | 96.697 | 70.925 | expanded |
| candidate-file | 6/16 | 241.978 | 67.864 | 156.709 | expanded |

Here matchfinal is the unchanged baseline, matchroot is the experimental
whole rule, trace is the instrumented baseline and candidate is the
experimental pilot. The File baseline caller timed out with mask
`0x9ff0000000000000` and value `0x1000000000000000`. The SQLite baseline
caller timed out at the fixed exponent 0x2ff. Those are the last cases
reached under a shared deadline. They need not be intrinsically hard.
The experiment does not negate the [earlier separately staged success](implementation-080-portable-float-calls.md).
These current cold runs stop short of complete verification.

## Controls and reproduction

The new sqrtmodels arm exercises dense contracts on a deliberately
incorrect square-root replacement calling the exact maintained
truncation helper. Each function has 63 genuine guarded identities on
integral inputs and one test implication. Its canonical root conjunct
uses hand-encoded bits. The finite exact-result conjunct must still
be checked. Both binaries on both stores verified ±0 and +1, rejected
seven false claims with identical exact input and result bits, and
refused commit. Counterexample values are the actual truncation result.
The least positive subnormal has true root 2⁻⁵³⁷. An exact same-format
result requires finite operands, so returning infinity or a preserved
NaN cannot satisfy that predicate.

| Input bits | Result bits |
| --- | --- |
| `4010000000000000` | `4010000000000000` |
| `0000000000000001` | `0000000000000000` |
| `bff0000000000000` | `bff0000000000000` |
| `7ff0000000000000` | `7ff0000000000000` |
| `fff0000000000000` | `fff0000000000000` |
| `7ff800000000002a` | `7ff800000000002a` |
| `7ff0000000000001` | `7ff0000000000001` |

Use the [prior build and environment](implementation-080-f64-proof-scaling.md#reproduction-and-controls).
The baseline is the unchanged release image from the rounding checkpoint.
For diagnostic reproduction only, apply the zero-context diff below on
a disposable checkout of the starting revision with
`git apply --unidiff-zero` and build a separate executable. Run both
using the current tools and distinct roots. The matched pair used
File on CPU 2, candidate first, and SQLite on CPU 3, baseline first.
The two stores ran concurrently. CPU affinity did not isolate load.
The exploratory trace used local solver write observation on CPU 0
and overlapped compilation. The pilot also used CPU 0. These two
are excluded from the matched comparison.

```sh
taskset -c "$core" python -Bu tools/bootstrap/profile_portable_f64.py \
  "$binary" "$root/$label-$store-sqrt64" "$store" sqrt64
taskset -c 4 python -Bu tools/bootstrap/profile_portable_f64.py \
  "$binary" "$root/models-$label-$store" "$store" sqrtmodels
python -B tools/bootstrap/summarize_portable_f64.py "$root" results.json
```

UNKNOWN saves the run before failing the assertion. The inventory and
controls do not issue evidence. Unified coverage passed (694 rows).
There was no historical replay, mixed rounding run, timeout increase,
new trust or hardware change.

### Experimental diff excluded from production

```diff
diff --git a/draft/src/server/floating_native.rs b/draft/src/server/floating_native.rs
index dbe70f148..bea6244af 100644
--- a/draft/src/server/floating_native.rs
+++ b/draft/src/server/floating_native.rs
@@ -590,0 +591,17 @@ impl<'a, 'b> Prover<'a, 'b> {
+        // A guarded F64 square-root rule couples the normalized fraction,
+        // exponent, reconstruction and exact result. Keep the entire original
+        // implication in one query so the solver can share the two roots.
+        // This only schedules the proof. It neither assumes earlier conjuncts
+        // nor changes any guard, summary, observation or assertion.
+        if self.dense_cases && !self.body.summarized_bodies.is_empty()
+            && self.body.primitive_assumptions.is_empty()
+            && values.get("result").is_some_and(|t| t.kind == Kind("F64"))
+            && self.formula.has_fixed_case(guarantee)
+            && rule["predicate"].as_str().is_some_and(|text| {
+                text.contains("canonical_bits(sqrt(") && text.contains("exact(result, sqrt(value))")
+            })
+        {
+            return run_timing::measure("backend-detail", "whole guarded F64 sqrt", || {
+                self.prove(domain, guarantee, "body-postcondition", values, Some(rule), None)
+            });
+        }
```
