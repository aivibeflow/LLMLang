# Public premises for portable integer calls

A portable qualified call may use the public contract when every applicable
binding establishes it. Linux can return 37 and Darwin can return 81 under
the same guarantee that the result is nonnegative. A portable caller can
prove nonnegativity from that contract. Proving the Linux literal requires
a stronger public guarantee. [ADR-027](../adr/027-scalar-spg-relational-projection.md)
separates caller checks from provider conformance.

## Bounded server route

The shared revision verifier recognizes one unscoped, bound, synchronous
`() -> I32` function whose body is a bare parameterless call to a qualified
interface in one pinned dependency. The caller publishes the same single
result guarantee it provides. The route covers target-varying selections
with scalar callees. Entry points, additional functions or interfaces,
constants, structures, explicit implementation pins, and other caller
expressions use the ordinary planner. The genuine floating-point route
continues to follow [ADR-044](../adr/044-floating-point-contract-verification.md).

The [Boogie emitter](../src/server/boogie_lower.rs) represents the required
public guarantee as a bodyless procedure. Its identity covers the edition,
registry, interface, required contract, and scalar signature. It emits
caller body conformance and public refinement checks and never assigns a
synthetic body to the provider. The caller solver key is independent of the
provider selection, so an unchanged public premise can reuse that query.

[Provider admission](../src/server/provider_admission.rs) verifies the exact
registered dependency snapshot and enumerates all registered targets through
the ordinary selector. Every applicable implementation must have the
matching scalar signature and a leaf body without platform premises. The
existing scoped backend checks conformance to each selected implementation's
provided contract and refinement to the selected public contract. Import
status supplies no proof. The admission digest covers the exact snapshot and
interface pin, the signature, and each target, selected binding scope,
implementation, and provided contract.

Both `verify_workspace` and `commit_workspace` reach the same
[pre-record boundary](../src/server/lib.rs). It requires the exact caller
revision, both caller checks, and successful provider admission before
writing a verification row. A changed conforming provider can reuse the
caller query and gets a new obligation identity. A failed or unavailable
provider check blocks recording and publication even when the caller query
verifies from cache.

The [recorder](../src/server/verification_runs.rs) uses the existing
obligation and run row formats. Its distinct portable hash domain combines
the caller proof input with the provider admission digest and contains no
caller target. Existing histories keep their identities without migration.
Concrete authoring call rows remain available for native resolution and
are outside this proof. Ordinary verification retains its partial-success
recording behavior.

## Verification

With Boogie and Z3 selected in the environment, run the MCP dispatch
regression for the bounded route.

    cargo test --manifest-path draft/build/server/Cargo.toml --lib provider_admission::portable_caller_admission_rechecks_changed_provider_on_caller_cache_hit -- --ignored --exact

The test authors, verifies, publishes, and imports actual SPG packages. It
checks both dispatches with conforming and changed conforming providers,
refuses a literal-only claim, and interrupts both dispatches with a broken
provider after a caller solver cache hit. Refused attempts leave history
unchanged and create no package directory. The existing MCP suite also
checks the bare, conditional, and floating-point caller cases.

Run the standalone Boogie control for public and private caller claims,
provider bodies, and public refinement.

    python -B draft/build/server/tests/portable_integer_public_premise_probe.py
