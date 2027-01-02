# RT-32 exact caller and signed premise replay

**spg-lean-translation/c3 remains open.** EXACT-CALL-REFERENCE-01 is an
isolated reference experiment for [stage 2](../../../research-management/registry/stage-2.json).
No product decision or authorization follows. Starting at
`7f6d0362835251c33394d31409536511716800a8`, we published the [protocol](protocol.md)
on work-1098-spg-lean-dec25 and checked the remote ref at
`b3ec5975627cbd2c263e6382365aabd2bbf66d6e` before observation. The first
remote read returned HTTP 503 and the retry confirmed the SHA.

## What the same caller actually consumed

Could a cached successful call and an unchanged solver input suffice to
reuse evidence under changed bindings or issuer state? [trace.py](trace.py)
reconstructs a counterexample for an explicit reference rule requiring
exact versioned bindings. It reads the [pinned archives](inputs.sha256)
from the [stored caller](../RT-32-STORED-CALLEE-ISSUER-BOUNDARY.md) and
[checker replay](../RT-32-STORED-CALLEE-CHECKER-REPLAY.md), without using
their verdict code. The historical SPG has one zero-argument I64 call
and no package dependencies. The exact edge, signatures, provided and
required contracts, rule and literal agree. The context and obligation
hashes recompute from canonical domain-tagged records. The two archived
binding captures agree, including the change from version hash
`d7b3a9ac…` to `8ec56a98…` while the implementation, interface and
platform fields stay fixed.

Following the [scalar alias construction](../../../../draft/src/server/scalar_backend.rs#L355-L360),
hashing each implementation, colon and required contract gives caller
`function_54450794…` and provider `function_1e6f572a…`. In the archived
Boogie bytes the provider assigns error zero and value 42. The caller
invokes the matching required procedure, propagates a nonzero error and
otherwise returns the value. Both body guarantees and the required
guarantee contain the same conjunction. All six query-bearing phase rows,
including the version edit, agree with the independently hashed bytes.
The restored commit summary has no query field. The exact keys are

| Object | SHA-256 |
| --- | --- |
| Call compatibility | `d788bb5d7c6c63ffd447b582a0b2dfcdd82e75d0327c96679cc11d97487a12dd` |
| Boogie source | `06e78abc57598a4f115a195cbe8bb2f819844bdcbfd089f997ea04c1a7349a6c` |

The [raw transcript](attempts.json) includes generated Lean and full IDs.
The Lean projection uses integer pairs. On this literal there is no
overflow. It proves each conjunct and composes them through a modular
theorem. All four declarations report empty axiom lists. Changing 42 to
43 fails. With only zero error the pair (43,0) defeats the guarantee.
With only value 42 the pair (42,1) defeats it. Lean rejects both proposed
equalities by reflexivity. These are two premises of one projection,
not two native obligation rows. The kernel checks the mathematics before
the separate applicability test. Its proof stays true after retirement.

~~~mermaid
flowchart TD
  A[Stored call and exact contract] --> B[Call obligation and Boogie aliases]
  B --> C[Value 42 and error zero]
  C --> D[Lean modular proof and composition]
  D --> E[Exact signed scope and two role receipts]
  F[Target binding and test trust snapshot] --> G{Both receipts match and remain current?}
  E --> G
  G -->|Yes| H[Reference match only]
  G -->|No| I[Withhold reference closure]
~~~

## Distinguishing results

[fixtures.py](fixtures.py) created two disposable Ed25519 test chains
and detached signatures in memory. Only [public material](public.json)
was retained. A statement fixes the binding and role plus a digest of
the whole scope including query, edge, obligation, consumed roster,
Lean binary, source and diagnostics. The last choice is deliberately
strict and can reject equivalent runs whose diagnostics differ.
[replay.py](replay.py) compares signatures and certificate paths using
Python cryptography and the OpenSSL CLI. They share cryptographic
primitives and are not independent implementations of all mathematics.
Each test explicitly selects a root and signed revocation list (CRL).
The clock is January 1 UTC in the stated year. Rotation replaces the
trust root without overlap. These are alternative test snapshots.
Neither trusted time nor latest-list distribution is inferred.

| Evidence offered for original binding | Complete / cases across both targets and six rosters | OpenSSL path result |
| --- | ---: | --- |
| A in 2030 | 1 / 12 | Valid |
| Same A in 2031 | 0 / 12 | Expired, error 10 |
| Same A under B | 0 / 12 | Unknown issuer, error 20 |
| Same A with signed retirement | 0 / 12 | Revoked, error 23 |
| Fresh B in 2030 | 1 / 12 | Valid |

Only the original target with exactly value and error matched in the
two positive rows. Either omission, duplicate value, an extra role or
empty input withheld closure. Of eight additional cases only a complete
B reissue for the new binding matched. A partial reissue, mixed retired
and current signers, corrupted signature, missing CRL, and validly signed
wrong query, obligation or consumed set all failed. In total 3 of 68
matched and 65 withheld. These are exhaustive counts for this matrix,
not independent samples. Path and signature observations are shared
across repeated inputs. [audit.py](audit.py) reconstructs the expected
roster, per-role matches and decisions separately and rejects omission,
duplication, signer substitution and a flipped verdict.

## What remains unavailable

The baseline draft tree `42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea`
matches [MAINTAINED-ISSUER-SURFACE-01](../MAINTAINED-ISSUER-SURFACE-01/REPORT.md).
The [call history projection](../../../../draft/src/server/verification_runs.rs#L512-L561)
combines precondition and refinement statuses and sets certificate and
local proof key to None. The new distinguishing pair has identical native
obligation and query yet opposite reference outcomes after changing only
the target version. Even holding that target fixed, the same signed
bytes change applicability with the CRL. A run lookup on those native
identities cannot make both distinctions.

The missing maintained operation must resolve the caller's current
binding and actual consumed obligations, check each exact proof against
authenticated current issuer state, and withhold closure on incomplete
or retired evidence at use. To test it, obtain a genuine admitted
positive for this caller, replay identical evidence through expiry,
rotation and revocation, then replace one and finally all required
receipts under both bindings. Observe the maintained decision and exact
consumption trace each time. Zero maintained admissions or transitions
were exercised here. There is no claim about live retirement, rollback
resistance, general translation soundness or a product version policy.
This study neither sends test evidence to a service nor changes any
authority rule. c1 and c2 retain their existing scope.

## Reproduction

Use Linux x86-64, Python 3.13.5 with cryptography 43.0.0, OpenSSL 3.5.7
and Lean 4.36.0 at commit 611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9.
Set LEAN to the absolute executable path. Run from this directory.
Use the pinned public bytes. Regenerating random keys creates a different
experiment. Each Lean or OpenSSL call has a 30 second timeout.

~~~sh
set -eu
out=$(mktemp)
python3 -B replay.py > "$out"
python3 -B audit.py "$out"
cmp attempts.json "$out"
~~~

During development the first trace assumed every phase had a query.
The corrected check explicitly accounts for the summary. Preliminary
Lean formulations introduced standard axioms, had an unavailable helper
or hit unsupported recursor code generation. A transient edit also
failed Python parsing. Explicit equality composition and a noncomputable
kernel definition removed those dependencies. The full trace passed
before fixture generation. No trial or decision rule was dropped.

The first clean replay differed only in the OpenSSL error stack thread
ID on the corrupted signature. The runner replaces that 16-hex-digit
prefix with `<thread>` and retains the exit status and diagnostic.
All cases were rerun with the same public inputs. This serialization
fix changes no trial condition or decision.
