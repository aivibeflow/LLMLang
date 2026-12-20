# Proof Obligation Benchmark — exact remaining ordinary route blockers

- **Study:** `contract-corpus-routing/c3`; leave open.
- **Experiment:** `C3-ROUTE-BLOCKERS-01`.
- **Current source baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9`.
- **Status:** Measured independent archive comparison and static route comparison. No current ordinary execution.

## Scope and method

The [cumulative residual review](C3-RESIDUAL-REVIEW.md) kept 38 exact and 15 conditional comparisons from the 56 original obligations. This study targets only the remaining three: [POB-006 O1](cases/POB-006.json) and [POB-025 O1/O2](cases/POB-025.json). The [protocol](C3-ROUTE-BLOCKERS-01/protocol.json) was published first, at `877b948964d887e88e5711c3e55f5ab11ffa87d3`. It independently specified the outcomes for the original finite cases, what actual generated predicate each must exercise, and an explicit fallback to auditing existing observations if the registered artifacts were unavailable.

The [reviewer](C3-ROUTE-BLOCKERS-01/audit.py) checks the original roster on one archived seed per fixture, reconstructing ownership accounting from observed process event bytes and original array outcomes from the fixed length and index domain. It reads the ordinary verifier's archived roles separately from the native caller observations. The [input ledger](C3-ROUTE-BLOCKERS-01/inputs.json) records exact consumed blob identities, historical and current source scope, and which artifacts were unavailable. [Output](C3-ROUTE-BLOCKERS-01/audit.json) was reproduced using CPython 3.12.16; no ordinary server, solver or native fixture was invoked for this review.

```mermaid
flowchart LR
  A["Original benchmark definitions"] --> B["Independent finite expectations"]
  C["Pinned ordinary and native archives"] --> D["Archive comparison"]
  B --> D
  D --> E["Behavior and refusal observations"]
  F["Current source comparison"] --> G["Static dispatch scope"]
  E --> H["Retain three open generated obligations"]
  G --> H
```

An archive observation is not a fresh execution of the maintained route. The merged report's note that historical #1090 objects may require a separate fetch applies to reproducing the earlier authoring runs; this comparison uses their published, byte-pinned data.

## Exact observations and remaining route

| Obligation | Actual archived outcome compared with the independent oracle | What the current route must add or demonstrate |
| --- | --- | --- |
| POB-006 O1: exactly one release after each acquisition at the selected boundary | Reference met the original multiset-and-precedence predicate on all 8 inputs. The deferred control failed at the inner marker on precisely the 3 nonempty failures; both subjects met it at the outer marker on all 8. The reference and deferred samples are each attached to their own published process rules. Their formal status remains `ASSUMPTIONS_RECORDED` with an assumed C observer. Reordering otherwise valid releases is not independently an O1 failure. | Emit a source-derived cleanup obligation for the same multi-owner bodies at the specified scope. Preserve acquisition before release, exact identity and multiplicity, and moving an owner across the boundary. Obtain independent candidate and control comparisons, without counting the required native process-case result as the generated predicate. |
| POB-025 O1: generated index in bounds | Per O0/O3, the shifted body hits the second guard at three last-position requests within the original admitted domain. The guard prevents an out-of-bounds physical read; it does not prove the selected index stayed within bounds. Baseline and equivalent reference return the expected results on all 6 admitted requests. The remaining 14 original requests are outside state assumptions. | Emit an ordinary bounds obligation for the computed index under the admitted `ByteSlice` and I64 request, separately from control-flow guarding of the physical load. Bind the route to the exact stored body, input preconditions and required contract. |
| POB-025 O2: exact requested element, dependent on O1 | Per mode, the shifted body reads the wrong byte on 3 interior requests and returns the guard result at 3 final positions. For each of the three exact strong typed subjects, archived body conformance and public refinement are `UNSUPPORTED` with matching contract and implementation hashes. All 3 commits refused and zero assertions were emitted for those roles. | Emit the exact selected-slot and result relation for the same typed source, with the O1 premise explicit. The existing `first_byte` scan and separate empty-contract native artifact are not the requested route. |

## Current dispatch and execution availability

All seven sampled source/build-harness/lock blobs in the [ledger](C3-ROUTE-BLOCKERS-01/inputs.json) match the pinned historical server source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. This is equality of named files, not a transitive build equivalence claim. In the current source:

- The [native cleanup provider](../../../draft/src/server/native/provider_cleanup.rs) has a `stdlib`-only library gate, exactly one unsupported cleanup subject, the synchronous no-argument I32 subject and a directly bound terminal acquisition. It is not a multi-owner lexical cleanup result for the executable fixture.
- The [typed sequence dispatch](../../../draft/src/server/sequence_proof.rs) accepts a neighboring `first_byte` profile only for the named single `ensures` rule, a U8 needle and an `Option<Usize>` result. The exact direct input uses an I64 index, returns an I64 encoding and has two prerequisites plus the postcondition. This matcher does not supply either requested formal role.

The registered historical server SHA-256 is `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. Neither of two located server artifacts in the attached execution workspace matched it, and neither had evidence binding it to the current baseline. Rust and Cargo were absent from the execution PATH and at the tested standard user toolchain locations. The current fresh run was therefore blocked by an unavailable exact executable or reproducible current toolchain build. No mismatch was bypassed and no substitute environment result is counted. A future exact run must pin the maintained build's complete source and actual tools, exercise the already registered bodies and collect the generated obligations, route and publication decisions together. The archive result cannot close c3. No production policy, compiler or solver was changed.

## Reproduction

From a checkout containing the published files, independently recompute the archived observations:

```sh
d=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/C3-ROUTE-BLOCKERS-01
python3 -B "$d/audit.py" | diff -u "$d/audit.json" -
```

The audit functions were run using the exact committed script and source bytes passed from GitHub into Python memory. The checkout-mode command was not separately run because the exact checkout was not present. There is no new proof verdict block: intermediate archival evidence does not make the missing ordinary formal roles met.
