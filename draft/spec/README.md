# Implementation specifications

These specifications describe how a toolchain represents, checks and migrates packages. The [VeriLang decision register](../adr/README.md) governs adoption of the formats and policies described here.

| Task | Specification | Decision |
| --- | --- | --- |
| Compute a function's `BodyHash` | [Canonical semantic AST](canonical-semantic-ast.md), including [loops and indexed access](canonical-semantic-ast.md#sequences-loops-and-indexed-access) | [ADR-020](../adr/020-immutable-objects-and-implhash-calls.md#canonical-bodies-and-duplicate-discovery) |
| Publish a package or check it on import | [Unified SPG profile](unified-spg-profile.md), including the [identity chain](unified-spg-profile.md#3-identity-chain) and [wire format](unified-spg-profile.md#5-codec) | [Storage format](../adr/024-package-directory-and-protobuf-dumps.md) and [package publication](../adr/061-exact-package-dependency-versions.md) |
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
