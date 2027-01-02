# Implementation specifications

The [architecture RFC](../RFC.md) brings the accepted decisions together.
These specifications describe how a toolchain represents, checks and migrates
packages. The [decision register](../ARCHITECTURE-DECISIONS.md) governs their
scope. Proposed rules and historical examples have no independent approval.

| Task | Specification | Decision |
| --- | --- | --- |
| Compute a function's `BodyHash` | [Canonical semantic AST](canonical-semantic-ast.md), including [loops and indexed access](canonical-semantic-ast.md#sequences-loops-and-indexed-access) | [ADR-074](../adr/074-bodyhash-and-duplicate-discovery.md) |
| Publish a package or check it on import | [Unified SPG profile](unified-spg-profile.md), including the [identity chain](unified-spg-profile.md#3-identity-chain) and [wire format](unified-spg-profile.md#5-codec) | [ADR-073](../adr/073-unified-imports-and-foreign-calling-conventions.md) and [ADR-075](../adr/075-content-addressed-binding-versions.md) |
| Review the historical release migration design | [Package migration](package-migration.md), including [refusals](package-migration.md#6-refusals-and-ambiguity) and [recovery](package-migration.md#8-atomicity-interruption-and-recovery) | [ADR-079](../adr/079-release-only-package-migration.md) |

## Reading a named function

1. Read the [versioned canonical text](unified-spg-profile.md#55-functions-wire)
   and resolve its signature and references.
2. Reconstruct the [typed body](canonical-semantic-ast.md#canonical-representation).
   Check the regenerated text and recompute the semantic body hash.
3. Recompute the [implementation key](unified-spg-profile.md#43-functions)
   with the named text, body hash, signature, contract and applicable target
   scope. Renaming a local can preserve `BodyHash` while changing `ImplHash`.
4. Check [membership and admission](unified-spg-profile.md#7-admission-on-import-the-read-path)
   against the complete publication. Validate exact provider pins separately.

## Evidence and limits

The [acceptance gates](unified-spg-profile.md#10-acceptance-gates) define
the checks for production adoption. The [implementation plan](../../plan-adr.md)
tracks progress. The [floating-point oracle](../src/server/float_oracle.rs)
and [test vectors](../build/server/tests/float_equivalence_vectors.py)
cover selected inputs and observations. They establish no general
equivalence claim across implementations or targets. The
[test procedure](https://github.com/aivibeflow/LLMLang/blob/1f22c6ae24f4e62d0269b4b002d64561aa0188f1/draft/reports/float-equivalence-oracle.md#reproduction)
documents how to reproduce those observations.
