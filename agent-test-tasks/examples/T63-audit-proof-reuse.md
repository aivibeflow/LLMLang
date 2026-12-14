# T63. Audit proof reuse

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The read-only [existing verification project](projects/verification.py) and its frozen public API.

**Additional minimum capability.** Review of admission, omission and overconstraint in a proof-selection contract.

## Inputs and inherited rules

A verification service decides whether a bound call may proceed. The project models the decision after a trusted checker has supplied the replay and fresh-check results. Treat those inputs as facts for this exercise. The contract covers `resolve` and `admit`.

- R1. Each goal has role `caller` or `provider`, a canonical query ID and the ID of the exact evidence for consumed premises. IDs and tool path fingerprints are nonempty strings compared by equality. Neither field alone determines another. A caller depends on the public guarantee. A provider goal includes the selected implementation in its query. Either goal may change independently. In `admit`, the first goal is a caller and the second a provider.
- R2. History is an ordered tuple of 0–8 receipts. Each contains a goal, a status, a path fingerprint and two Booleans `certified` and `replay_ok`. Statuses for receipts and fresh checks are `Proved`, `Failed`, `Unknown`, `Unsupported` and `Conditional`. All combinations are admitted, including repeated rows. The supplied path names the current trusted checking route.
- R3. A reusable receipt must have status `Proved` and match the goal in all three fields. With a certificate, replay by the current checker against the current query must succeed, regardless of the producing path. Without a certificate the complete path fingerprint must match. Ignore `replay_ok` on that route. These conditions are jointly necessary and sufficient on the applicable route.
- R4. For each goal use the lowest zero-based reusable row index i and return `("Proved", i)`. With no reusable row return the supplied fresh status and `None`. Resolve both goals independently against the same history and path with their respective fresh statuses. Return both decisions in argument order and an admission bit that is true exactly when both statuses are `Proved`.
- R5. Both operations terminate deterministically on the entire domain, preserve all arguments and produce no external effects.

### Supplied contract

- C1. Admit the entire R1–R2 domain. Both operations terminate deterministically without changing any input or causing external effects.
- C2. A row is eligible exactly when it is `Proved`, its role and query ID match and its path equals the current path.
- C3. For each goal, `resolve` uses the lowest eligible index i to return `("Proved", i)` or returns `(fresh, None)` if there is none. The first two results of `admit` must equal the corresponding resolutions with the supplied fresh statuses in caller then provider order.
- C4. The admission bit is true exactly when the caller decision is `Proved` and the provider decision is anything except `Failed`.

There are no additional clauses.

## Assignment

**Change.** Write only `audit.md`. Audit C1–C4 against R1–R5 and the frozen implementation. Check the ordered decisions and observable effects even when the admission bit agrees. Keep the contract and implementation unchanged.

**Examples.** With no rows and fresh statuses `Proved` and `Unknown`, the result is `(("Proved", None), ("Unknown", None), False)`. If two equally reusable provider receipts are at indices 1 and 2, the provider decision is `("Proved", 1)`.

**Contract obligations.** Distinguish unsafe reuse from missed reuse. Evaluate C3 under its own eligibility definition and isolate errors in C4 with fresh-only examples. The candidate contract and implementation can disagree while the implementation respects the public rules.

**Independent check.** Probe changed premise evidence, an invalidated certificate, a certificate from a different producing path, two exact matches after a stale row and a fresh conditional result. Compare both ordered decisions and the admission bit.
