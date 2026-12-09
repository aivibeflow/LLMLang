# Public premises for portable integer calls

A portable qualified call may use the public contract when every applicable
binding establishes it. For example, Linux can return 37 and Darwin can return
81 under the same public guarantee that the result is nonnegative. A portable
caller can establish nonnegativity and cannot establish the Linux literal
from that contract. [ADR-027](../adr/027-scalar-spg-relational-projection.md)
already separates caller checks from provider conformance.

## Where the current encoding reaches its limit

The [scalar backend](../src/server/scalar_backend.rs) allocates one alias for
each pair of implementation and required contract. The
[scalar frontend](../src/server/scalar_frontend.rs) requires a real function
and a complete body for every alias. The
[Boogie emitter](../src/server/boogie_lower.rs) already calls a bodyless
procedure that carries the required contract. It also emits a body check and a
refinement check for every real alias. A synthetic function with a placeholder
body would therefore create an implementation proof with a false subject.
The backend needs an explicit declaration-only case in its internal request.

The emitter can now represent the declaration and record it in the caller's
solver inputs without creating provider checks. Its production entry still
supplies an empty declaration set. A checked MCP publication of Linux and
Darwin providers writes verified body and refinement rows for both. Fresh
import still reports unchecked, and the caller's current proof closure walks
the stored authoring edges rather than validating every alternate selection.
Enabling declarations requires that independent admission gate, including
when the caller's solver query is served from cache.

A test-only provider check now enumerates every registered target for one
exact snapshot and interface pin. It reruns the existing scoped verifier
with all selected implementations as roots, checking each exact body and
public refinement in the provider's package. The check admits only common
scalar signatures with leaf bodies and no platform premises. The backend
accepts roots without an arbitrary target argument. General providers with
calls or platform facts still require evidence applicable to each selected
binding. Caller publication must invoke this independent check before it
can accept a conditional solver result. Successful leaf admission now
returns a transient, versioned digest over the exact provider snapshot and
interface pin, the admitted scalar signature, and the complete registered
target-to-binding selection, including each selected implementation and its
provided contract. The digest is available only after body and refinement
checks succeed for the selected roots. It supplies the provider material
for a future verification context and stays outside the caller solver key.

The ignored Rust test
`provider_admission::portable_caller_admission_rechecks_changed_provider_on_caller_cache_hit`
authors a qualified caller through the normal SPG change-set dispatch.
It validates that revision, then resolves its single call through the
ordinary native binding catalog and exact call resolver. The test projects
the resolved interface into a bodyless Boogie declaration and composes
the caller query with the scoped provider check. It accepts nonnegativity,
refuses the private literal, and requires a cache hit on byte-identical
solver inputs after the exact Darwin implementation changes. Repeated
admission of the same snapshot produces the same context digest, and a
different conforming Darwin body produces a different digest while reusing
the caller query. A broken body rejects admission and yields no digest even
when the caller query verifies from cache.

Both public dispatches use the same first verification boundary:
verify_workspace and commit_workspace reach verify_revision, which
validates the exact revision and calls the production verification
backend. The test asserts both dispatches refuse the target-varying call
under the current guard. The conditional route remains test-only. Wiring
it into that shared backend requires admitting the provider proof set
before recording a caller result or permitting publication.

The fixture now also submits the closed attempt to the history recorder.
The recorder checks the caller revision and the two solver checks before
writing body conformance and public refinement. The context hash uses
the portable caller proof input and the separate provider admission digest.
With the same caller query, a changed conforming provider gives new
obligation IDs. A failed admission returns before history is modified,
including on a caller solver hit. The legacy history projection still
handles ordinary partial successes.

The bounded fixture uses the existing obligation and run row formats.
Its distinct input hash domain prevents portable findings from matching
the existing target-specific lookup. Existing histories keep their
identities and need no migration. The fixture does not certify existing
authoring call rows that name a concrete implementation, or use a package
run or certificate to skip current provider admission. Production dispatch
still needs to recognize eligible portable calls and deliver a closed
attempt to recording and publication rather than using the legacy
projection for them.

## Proposed internal request

- The [server planner](../src/server/lib.rs) should use the caller's pinned
  interface catalog and existing binding selector over every applicable
  registered target. Start with identical scalar callable signatures,
  including parameter names used by contract rules. Refuse missing,
  ambiguous, signature-incompatible, or unchecked selections. Check each real
  provider's body and refinement to the exact public contract in its own
  context. Admission requires those checks for every selection. Import
  validates package structure and reports verification as unchecked.
- Send a transient declaration map beside the function table. Give each
  declaration a domain-separated key over the edition and registry, interface
  hash, required contract hash, and canonical scalar signature. Project the
  caller's qualified call to that key. The frontend resolves it for argument
  and result typing. The emitter generates only the required procedure,
  including its argument bounds, precondition, and result guarantee. Keep
  explicit implementation-and-contract pins on their existing route.
- Keep a separate admission context with the exact selected version, provider
  snapshots, applicable target-to-implementation selections, and applicable
  conformance and refinement evidence. The target set describes the
  providers. It does not select a target for the portable caller. Leave
  native lowering and persisted SPG call rows unchanged. Record the complete
  resolution in the admission context. The synthetic key belongs only to the
  solver input and must never appear as an implementation identity in
  package receipts.

## Caching and publication

The scalar projection key must cover the new declaration input. The Boogie
generator and query keys can reuse the caller's derivation when its public
declaration is unchanged. That result is conditional on the required
procedure. A changed provider needs conformance and refinement checked again
even if the resulting caller query is byte-identical.

The existing verification context hash can carry the real admission premises
under a versioned context for this route without adding fields to the
published tables. Do not reuse the current context recipe as-is. It includes
a Linux target literal and call rows from the authoring resolution rather than
the complete applicable binding set. The publication code must distinguish a
successful caller query from a closed result. In particular,
[verification run recording](../src/server/verification_runs.rs) currently
records successful checks within reports that also contain failures. Mark
this caller's recorded result verified only after every provider obligation
is discharged. A provider failure or unavailable premise blocks publication.

Keep proof-route classification explicit. An unsupported pure integer body
or an unresolved integer interface must fail closed. It can still fall out
of the bounded scalar projection today and reach concrete expansion.
[ADR-044](../adr/044-floating-point-contract-verification.md) continues to
govern genuinely floating-point proofs, including integer-valued functions
that use floating-point operations. A failed scalar projection does not by
itself establish that floating-point proof semantics are applicable.

For MCP acceptance, verify both providers independently, publish their
common binding package, and import it into a fresh catalog. Verify and publish the nonnegative
caller, refuse the literal claim, and repeat with a changed provider under
the same interface. A successful replay of the caller query must not admit a
stale, missing, or failing provider check. Confirm the authored caller and
provider identities remain stable across verification, and keep an existing
floating-point caller control.

## Standalone proof regression

Run the following with Boogie and Z3 on the path or selected by the
server's environment variables.

    python -B draft/build/server/tests/portable_integer_public_premise_probe.py

The fixture checks both real provider bodies and both refinements, proves
the public caller, and rejects the private-literal caller. It also tests a
broken Darwin body and a broken Darwin public refinement independently.
The caller theorem still exists in the last two controls. The server must
withhold admission in both cases. This fixture exercises solver semantics.
It does not exercise MCP publication, cache invalidation, or receipt replay.
