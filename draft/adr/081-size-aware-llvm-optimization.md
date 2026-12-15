# ADR-081 — Size-aware optimization policy for the LLMLang LLVM backend

- **Status** — Accepted
- **Accepted** — 2026-12-15
- **Date** — 2026-12-15
- **Decision owners** — LLMLang project
- **Scope** — Future LLVM backend. This ADR neither changes the current Rust bootstrap nor enables LLVM work in #1069.

## Context

LLMLang should benefit from native optimization without routinely increasing machine-code size. LLVM optimization levels are useful baselines, but they do not express LLMLang’s policies for code growth, inlining, vectorization, or proof-backed assumptions.

## Decision

Classify individual transformations rather than entire LLVM passes. A pass can perform transformations in more than one group. An unclassified transformation is not enabled by default.

1. **Enabled by default.** Constant folding under LLMLang’s numeric rules, removal of unreachable branches and dead computations, elimination of provably redundant loads and stores, and promotion of eligible local stack slots to SSA values. These transformations must preserve observable behavior and must not deliberately replicate code to trade size for speed.
2. **Disabled by default.** Transformations that relax numerical semantics, such as floating-point reassociation, are disabled unless an individual function explicitly opts in. A flag cannot supply an unproven assumption about overflow, aliasing, alignment or floating-point values, remove a required check without proof, or authorize an effect reorder that the language forbids. The function contract must cover any permitted semantic relaxation.
3. **Heuristic.** Inlining, automatic vectorization, loop unrolling or cloning, and specialization may trade size for speed. Apply a target-specific cost model and code-size budget. When the evidence does not justify the tradeoff, retain the original form.

### Default profile and function-level flags

The default profile prioritizes small machine code and targets an `-Oz`-like size objective, measured against a pinned LLVM `-Oz` build. It still applies this ADR’s policy. Allow an explicit, named optimization flag on an individual function to opt into or out of a specific transformation: for example, floating-point reassociation, no inlining, or no auto-vectorization. Requests that change only optimization preferences remain subject to legality and any mandatory budget; requests that relax semantics require a matching function contract. Flag syntax and the registry are implementation work.

### Inlining

Count static call sites reachable in the compilation scope, not the number of distinct callers. Use `call_sites < N` as a candidate filter; the proposed starting point is `N = 2`. Unknown indirect uses do not count as zero. Charge all expanded sites and credit removal of the original body only when the compiler can prove it is no longer needed. Devirtualization and inlining are separate decisions.

### Vectorization

Auto-vectorize only when a known lower bound on iterations or representative runtime profiles show enough work. Count the vector loop, scalar remainder, runtime guards and any fallback in the size estimate. If the trip count is unknown and no profile is available, retain the scalar loop by default. Explicit SIMD is a source-level choice, separate from auto-vectorization, and must respect target capabilities and language semantics.

## Acceptance

- Record the LLVM version, target, policy version and thresholds. Report why code-growing candidates were accepted or rejected.
- Compare linked `.text` and runtime on the same target and workload against a pinned LLVM `-Oz` build. Set numerical budgets from measurements before enabling a release profile.
- Test the call-site threshold, an escaping or exported callee, short and long loops, vector tails and overlapping buffers. Compare observable behavior with an unoptimized baseline, including floating-point edge cases and required checks.
- Review new or changed LLVM transformations before enabling them after a toolchain upgrade.
