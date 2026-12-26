# ADR-069 — Store verification run history in package tables

- **Status** — Accepted
- **Date** — 2026-12-07
- **Scope** — Package persistence, verification run identity, target scope, and proof cache admission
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
uses them. A function-body obligation can use a platform fact only when
the function's declared scope guarantees it on every permitted target.
A historical target, binding version, build target, or binding selection
cannot supply a missing scope guarantee. Binding compatibility and
provider checks can still use the actual target of the binding.
A run recorded for an exact target is not, by itself, evidence
of a portable proof.

Store run history as an ordinary package table. All fields are required
unless marked optional.

| Column | Type | Constraint |
| --- | --- | --- |
| `run_id` | SHA-256 digest | Primary key identifying the recorded attempt |
| `obligation_hash` | SHA-256 digest | References `verification_obligations.obligation_hash` |
| `status` | Text | Outcome reported for the obligation |
| `toolchain_digest` | SHA-256 digest | Identifies the toolchain used for the attempt |
| `checked_at` | Decimal string | Nanoseconds since the Unix epoch |
| `certificate` | Optional object | A complete proof certificate with required fields `format` and `payload`, subject to the writer policy below. |

New run identifiers hash the ordered tuple of the run schema domain
`llmlang-verification-run/v2`, obligation hash, status, toolchain digest,
and check time. Existing records can retain their run identifiers when
migrated. The obligation's context identifies the inputs of the check.
The certificate is not part of the run identifier; when present it is
part of the run row's content hash. Historical profiles retain their
original package identity rules. Verification history stays outside
the unified VersionHash and does not select a publication.

### Optional inline certificate

By default, the local writer includes each run's certificate if the
verification route produced and checked a complete certificate and its original
payload contains 1–9,999 bytes. The initial cutoff is strictly less than
10,000 bytes (decimal 10 kB), measured on the entire certificate before
binary framing or Base64 encoding. Do not truncate, split, or
storage-compress the payload to meet the limit. For newly recorded runs, omit the field by default for a verdict-only
run or a certificate at or above the cutoff. Absence of the
field is valid and does not change the run's status.

The object contains exactly two required fields:

| Field | Type | Constraint |
| --- | --- | --- |
| `format` | ASCII string | Nonempty, versioned proof-format identifier defined by the verifier route. |
| `payload` | Bytes | Complete format-specific certificate for this run's obligation; Base64 in ProtoJSON. |

In an adopting repository profile, add the optional message
`VerificationRunRecord.certificate = 8`, with `string format = 1` and
`bytes payload = 2` inside the certificate message. Field 6 remains
reserved. Existing runs without a certificate need no backfill. Import
checks the field's shape without requiring a proof checker for that
format. The cutoff is a local writer default, not an import constraint
or a schema maximum. Accept and preserve a well-formed certificate that
is at or above the cutoff on import and re-export; do not strip it or
reject the package on that basis. Ordinary package limits still apply.
An unsupported format is not reusable. Before reuse, obtain the current
exact query under the generation rules below, validate the applicable
premises, and check the attached certificate with the current admitted
checker. Neither
an imported status nor an unchecked certificate can discharge an
obligation.

Publish and import run rows through the ordinary package tables. Keep
detailed diagnostics in verifier responses and workspace reports. The
server may reuse an applicable run under the admission rules below.
Proof and provider conformance depend on the applicable evidence policy.

### Proof cache admission

Obtain the current applicable obligations for the exact candidate before
looking up proof results. Keep the generation identity separate from the
proof identity.

1. **Generation inputs.** Use a versioned digest of all inputs to the
   generator. Include canonical code and contracts, the types, semantics
   and arithmetic modes they use, and the resolved dependencies that
   affect generation, including applicable invariants and provenance.
   Preserve exact direct-call pins. For a portable caller at a binding,
   use the resolved callable signature and public contract. Check the
   selected provider's compatibility and refinement separately. Compare
   current inputs and resolution against the same candidate and dependencies
   used for publication. A match allows reusing locally generated obligations.
   A miss requires generation. Use a complete fingerprint of the relevant
   resolved environment or miss when a route cannot enumerate its inputs.
   An imported obligation table cannot seed the local generation cache.
2. **Proof input.** Use a versioned digest of the canonical proof query as a
   cache key. The input includes the goal, the assumptions supplied to the
   query, concrete types and arithmetic modes, and the semantics needed to
   interpret them. Initially require exact canonical equality, not inferred
   equivalence. Git revisions, entire package or SPG snapshots, unrelated
   dependencies, and targets are not blanket key inputs. Include a target
   property when the proof uses it. The package's `obligation_hash` remains
   the history reference; it is not the proof cache key.
3. **Premise evidence.** Before reuse, validate that evidence for the
   consumed premises applies to the current obligation. Keep premise
   evidence separate from the query digest. Check the declared scope
   against each consumed platform fact at reuse as well as on a miss. If the proof route cannot
   reliably enumerate the premises it consumes, require evidence for all
   premises supplied. Preserve the distinction between an interface
   caller's proof and the selected provider's compatibility and refinement.
   A provider substitution requires applicable provider evidence, but not
   a new caller proof when its public contract and other premises match.
4. **Toolchain compatibility.** Compare the proof result with the current
   canonical query even when generation misses. A change confined to the
   solver or checker can leave the generation entry applicable. For a
   proof certificate, check it with the current admitted checker against
   that current query. The solver that produced the certificate need not
   have the same version.
   For a successful solver verdict without a checkable certificate, match
   the fingerprints of the proof-producing and trusted checking path,
   including the applicable translator, adapter, solver, and relevant
   settings. Where these components cannot be isolated reliably, use the
   broader verifier fingerprint. A cache miss or inapplicable result
   requires checking the obligation through the usual proof route.

Both workspace tools can look up `verification_runs` in the current
candidate after validating it and deriving the applicable obligations.
Reconstruct the prospective history context as a conservative candidate
filter. The sequence body route rechecks the Boolean certificate's query
digest and every valuation against the current wire. The typed QF_LIA
construction route checks Alethe against its complete current SMT-LIB
input using the configured Carcara checker. Earlier Alethe rows can
supply candidates through their scoped state context. A legacy context
identifies a candidate, and Carcara still checks that proof against the
current full query. The configured producer is only needed to issue a
new Alethe certificate. The compiler continues to establish the premises
needed by each route, and provider obligations with dependencies that
are discharged later remain on their existing proof path.

For verdict-only sequence runs, record an owner-private marker when the
local solver proves the exact query. The marker associates a digest of
the entire run row with the exact local proof key, which covers the
query, route inputs and current toolchain fingerprint. The stored status
comes from the run row. Package import preserves history and certificates
and cannot create a marker. An altered row, absent or inapplicable marker,
or unusable certificate leaves the obligation on its ordinary proof
route. Reuse of a recorded row can reference its original run ID. Current
binding validation, premise validation, process-case policy and
publication checks still apply.

Only `verification_runs` is published as verification outcome history.
The optional inline certificate is the sole proof-artifact exception.
Keep standalone proof files, generation entries, verdict provenance,
other solver evidence, and detailed reports outside the package. Imported
obligations cannot seed the local generation cache. This decision adds no
CI receipt distribution, signing, or provenance policy.

Count generation and proof search through the workspace tools. Verify
that unchanged obligations can skip both, solver changes invalidate
applicable verdicts independently, and edits to one function can leave
other generated obligations applicable. Validate reuse with an unchanged
caller query and a replacement provider
that has separate admissible evidence. Reject reuse when a used premise
changes or when a verdict-only entry comes from a different proof path.
Check a certificate generated by a different solver against the current
query, and reject it against a different query. Reimport a package with
successful run rows but no checked certificate or other eligible evidence
and confirm those rows do not satisfy proof obligations. Test local
inclusion at 9,999 bytes and default omission at 10,000 and 10,001 bytes.
Import and re-export well-formed certificates of 10,000 and 10,001 bytes
unchanged. Also test round-trip without a certificate and refusal to
reuse a malformed or mismatched certificate.

## Consequences

Packages carry enough information to inspect recorded outcomes and to
derive checks again. Access to detailed diagnostics for an earlier
attempt depends on retaining its report outside the package. Embedding
those reports as required payload would preserve more historical detail
at the cost of making import depend on diagnostic retention.

The binary field number previously used for the report locator is
reserved. Packages written with the previous run record must be
migrated or republished, with updated run table indexes and, in historical profiles,
updated snapshot identifiers. For existing server state, use `--migrate-v11-copy` on an
offline copy. The migration verifies old snapshot identities, normalizes
the run rows, and regenerates package tables and snapshot metadata. The
repository packages retain their run identifiers and exact dependency
versions.

## Static initialization under ADR-062

Persist checked construction evidence through the ordinary initializer function obligation and verification_runs. Keep the declaration and the run separate. A static revision cannot own a proof.
