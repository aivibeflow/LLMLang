# ADR-069 — Store verification run history in package tables

- **Status** — Accepted
- **Date** — 2026-12-07
- **Scope** — Package persistence, verification run identity, and target scope
- **Related decisions** — [Formal verification backends](018-formal-verification-backends.md) · [Caller-scoped obligations](029-caller-scoped-verification-obligations.md) · [Package dumps](030-per-table-package-dumps.md) · [Unified compilation and contract verification](039-unified-compilation-and-contract-verification.md) · [Function target scopes](050-function-target-scopes.md)
- **Design sources** — [Unified semantics and formal verification](../../research/formal-verification/RT-07/LLMLang-FORMAL-VERIFICATION.md) · [Verification assumptions and trust boundaries](../../research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md)

## Context

The semantic program graph (SPG) identifies the implementation, its
contract, and the dependencies used to derive a verification obligation.
A detailed report describes a particular attempt to check those inputs.
Requiring a separate report to load the graph couples package availability
to the retention of past diagnostics. A server can derive obligations
from the imported graph and run the applicable checks again.

## Decision

Express caller requirements in contracts. For example, an interface that
accepts a foreign callback must require that the callback is valid for
the declared signature and calling convention. Check portable bodies
against LLMLang semantics. Correct compilation under the declared
semantics and ABI belongs to the toolchain trust boundary. For a
platform-specific implementation, use the architecture and, where
applicable, OS and ABI of the selected binding in the verification
context. A check of provider conformance applies to that exact provider
and context. For a bound interface call, the caller-body obligation uses
the public contract; the provider's conformance and refinement are separate
obligations. Do not infer platform dependence from `arch` or `os` alone:
include platform facts in proof identity when the particular obligation
uses them. A run recorded for an exact target is not, by itself, evidence
of a portable proof.

Store run history as an ordinary package table with these required
fields.

| Column | Type | Constraint |
| --- | --- | --- |
| `run_id` | SHA-256 digest | Primary key identifying the recorded attempt |
| `obligation_hash` | SHA-256 digest | References `verification_obligations.obligation_hash` |
| `status` | Text | Outcome reported for the obligation |
| `toolchain_digest` | SHA-256 digest | Identifies the toolchain used for the attempt |
| `checked_at` | Decimal string | Nanoseconds since the Unix epoch |

New run identifiers hash the ordered tuple of the run schema domain
`llmlang-verification-run/v2`, obligation hash, status, toolchain digest,
and check time. Existing records can retain their run identifiers when
migrated. The obligation's context identifies the inputs of the check.

Publish and import run rows through the ordinary package tables. Keep
detailed diagnostics in verifier responses and workspace reports. The
server's proof reuse continues to use its separately validated receipts.
A run row records an outcome. Proof and provider conformance depend on
the applicable evidence policy.

## Consequences

Packages carry enough information to inspect recorded outcomes and to
derive checks again. Access to detailed diagnostics for an earlier
attempt depends on retaining its report outside the package. Embedding
those reports as required payload would preserve more historical detail
at the cost of making import depend on diagnostic retention.

The binary field number previously used for the report locator is
reserved. Packages written with the previous run record must be
migrated or republished, with updated run table indexes and snapshot
identifiers. For existing server state, use `--migrate-v11-copy` on an
offline copy. The migration verifies old snapshot identities, normalizes
the run rows, and regenerates package tables and snapshot metadata. The
repository packages retain their run identifiers and exact dependency
versions.
