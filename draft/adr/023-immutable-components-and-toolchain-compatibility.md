# ADR-023 — Immutable components and single-version Toolchain compatibility

- **Status** — Accepted
- **Accepted** — 2026-11-20
- **Date** — 2026-11-20
- **Decision owners** — LLMLang project
- **Related research** — [RT-20 contract identity and compatibility](../../research/toolchain-and-collaboration/RT-20/RT-20-CONTRACT-IDENTITY-AND-COMPATIBILITY.md), [Scenarios 109–111](../../research/README.md#core-semantic-and-type-research), [Scenario 134](../../research/packages-and-ecosystem/RT-18/RESEARCH-SCENARIO-134-WIRE-SCHEMA-EVOLUTION-INTEROPERABILITY.md)
- **Scope** — Component immutability and toolchain compatibility across component versions.

## Context

A build needs a stable set of published components and a defined point at which to check whether a caller can invoke a callee. LLMLang currently scopes that guarantee to a build using one coherent Toolchain version. Interoperability between independently built components would introduce additional ABI and data compatibility requirements.

## Decision

1. Published LLMLang components are immutable/read-only. A component version is not edited in place; a change produces a distinct component version.
2. Compatibility is required within a build performed by one coherent version of the LLMLang toolchain. This decision does not require arbitrary components built by different toolchain versions to interoperate.
3. The toolchain checks each caller-to-callee binding during that build. The caller's call arguments and the callee's declared callable prototype must satisfy the language's static typing and call-compatibility rules, as in a statically typed language.
4. A mismatch in callable shape or types is a build-time error; it is not deferred to runtime wire-schema negotiation or migration.
5. The current architecture makes no promise of cross-version wire compatibility, automatic schema evolution, persisted-message migration, schema-registry negotiation, or unknown-field forwarding between independently versioned components.

## Reconsideration trigger

Reopen this decision only if LLMLang adopts independently built component exchange, cross-toolchain-version linking, dynamic component loading, external RPC, persisted serialized messages that outlive a build, or a separately versioned binary/plugin ABI.

## Related research (not an amendment to the decision)

The [public interfaces proposal](../../research/semantic-representation/RT-05/PUBLIC-INTERFACES-AND-CONTRACT-REFINEMENT.md) investigates stable names resolving to immutable operation revisions and separate verified provider bindings. It is consistent with immutable published components and does not adopt cross-toolchain ABI/wire compatibility or runtime negotiation. Behavioral refinement remains a separate open question; the accepted decision above is unchanged.
