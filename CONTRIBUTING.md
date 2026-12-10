# Contributing

## Project language

Write project files in English, including documentation, plans, ADRs, RFCs, code comments, and user-facing strings.

## Package source storage

Store package function bodies in SPG records. Do not generate or commit
standalone `.llmlang` files. For a readable view, inspect `canonicalBody`
in the package's `functions.json` debug dump.

## Keep the RFC in sync with ADRs

When adding or changing an architecture decision record under `draft/adr/`, update the [LLMLang architecture RFC](draft/RFC.md) in the same change. Synthesize the current accepted decisions by topic into self-contained architecture text. Merge overlapping decisions into one description of the resulting design and resolve amendments and supersessions before writing. Keep proposed decisions out of the accepted architecture. Where relevant, describe unresolved questions under open work. Keep ADR links exclusively in the RFC's Sources section. Read each affected section as a whole and check that its text, diagrams, and source list agree.

Every ADR and the RFC must be self-contained within its stated scope. Include the full decision, applicable data definitions, constraints, and behavior directly in the document. When a decision defines a schema, include its complete affected schema with columns, logical or physical types as applicable, required and optional fields, keys, and relationships. Include diagrams and examples where they are needed to interpret the design. External references may support provenance or provide additional evidence. A reader must be able to understand and apply the decision from the document itself. Keep shared schema definitions and diagrams synchronized whenever the design changes.

## Install repository Git hooks

Run this once in your checkout to enable the repository's local hooks:

```sh
git config core.hooksPath .githooks
```

The pre-commit hook checks the staged contents of every Markdown file for valid UTF-8 and disallowed control characters. It reports failures and blocks the commit; it does not modify files. CI runs the same checker as a required merge gate.

## Required CI for documentation changes

The required `ci-required` check always reports a result. A pull request
uses the documentation fast path when its checked-out merge candidate
only edits existing regular files in the architecture RFC and decision
index, the allowlisted root implementation plans, `AGENTS.md`,
`CONTRIBUTING.md`, `draft/docs/bootstrap.md`, `draft/docs/server.md`,
numbered ADRs in `draft/adr/`, or Markdown under `draft/research/`. It also permits
adding regular, non-executable files matching the numbered ADR naming
rule or the research Markdown rule. The fast path checks all tracked
Markdown for valid UTF-8 text. Other additions, removals, renames, mode
changes, edits outside the allowlist, uncertain classification, pushes
to `main`, and manual runs run the full suites. In particular, package,
toolchain, workflow, and test fixture edits do not skip regressions.

## Optional process-case CI

The independent **LLMLang process cases (optional)** workflow runs
end-to-end `process_case` checks on relevant pull requests and can also
be dispatched manually. Its result remains visible but does not gate
merging. Formal contract checks and the native runtime tests remain in
required CI. This does not change `verify_workspace` or
`commit_workspace` behavior when process cases are declared.

## Optional SIMD CI

The independent **LLMLang SIMD (optional)** workflow tests the SIMD
runtime, native package dispatch on emulated CPU models, and the libm
F16C dispatch path. It runs on relevant pull requests and can be
dispatched manually. Its result does not gate merging. The required
native package suites still check the other platform contracts and the
host libm path without needing QEMU.
