# Contributing

## Multi-agent development

All agent contributions MUST follow the [multi-agent development protocol](MULTI-AGENT-DEVELOPMENT.md): claim a complete non-overlapping task scope via GitHub Issues and the project journal, integrate reviewed task PRs into `dev`, and run full required checks on the exact candidate before a promotion to `main`. Do not bypass the coordinator, branch protections, or evidence requirements. The activation and migration conditions in that protocol are mandatory.

## Project language

Write project files in English, including documentation, plans, ADRs, RFCs, code comments, and user-facing strings.

## Universal toolchain mechanisms

Follow the [repository-wide universal-mechanism rule](AGENTS.md#universal-mechanisms-not-case-specific-implementations). Contributions must implement reusable semantic rules, not special-case compilation or verification for individual functions, packages, or fixtures. Keep concrete examples and expected outputs in tests; require the general mechanism to handle unseen valid inputs and reject invalid ones under the same rules. Do not weaken or remove a correctness gate while migrating an existing special-case path.

## Test scope and formal verification

Follow the [proof-first test rule](AGENTS.md#do-not-duplicate-formal-proofs-with-tests). Do not duplicate an applicable proof with tests of the same property and scope. Test uncovered behavior, compiler/verifier correspondence, external integration and other unproved boundaries; keep required gates until equivalent or stronger evidence is established.

## Package source storage

Store package function bodies in SPG records. Do not generate or commit
standalone `.llmlang` files. For a readable view, inspect `canonicalBody`
in the `functions` table with `inspect_spg` or in an optional `functions.json`
debug export. Unified publications contain only binary package data by default.

## Keep the RFC in sync with ADRs

When adding or changing an architecture decision record under `draft/adr/`, update the [LLMLang architecture RFC](draft/RFC.md) in the same change. Synthesize the current accepted decisions by topic into self-contained architecture text. Merge overlapping decisions into one description of the resulting design and resolve amendments and supersessions before writing. Keep proposed decisions out of the accepted architecture. Where relevant, describe unresolved questions under open work. Keep ADR links exclusively in the RFC's Sources section. Read each affected section as a whole and check that its text, diagrams, and source list agree.

Every ADR and the RFC must be self-contained within its stated scope. Include the full decision, applicable data definitions, constraints, and behavior directly in the document. When a decision defines a schema, include its complete affected schema with columns, logical or physical types as applicable, required and optional fields, keys, and relationships. Include diagrams and examples where they are needed to interpret the design. External references may support provenance or provide additional evidence. A reader must be able to understand and apply the decision from the document itself. Keep shared schema definitions and diagrams synchronized whenever the design changes.

Run `python3 tools/check_architecture.py --write` after changing an ADR
title, status or path. It updates the marked lists in the decision register
and RFC Sources. Update the actual RFC design text separately. Run
`python3 tools/check_architecture.py` to check the lists, the physical
profile matrix and the native primitive digest input sequence and field order.
With `--base <full-PR-base-SHA>` the checker also requires a change to the
RFC for any change to an ADR in the checked-out merge result. These checks
detect structural drift. Review the semantics of each amendment separately.

## Install repository Git hooks

Run this once in your checkout to enable the repository's local hooks:

```sh
git config core.hooksPath .githooks
```

The pre-commit hook checks the staged contents of every Markdown file for valid UTF-8 and disallowed control characters. It reports failures and blocks the commit; it does not modify files. CI runs the same checker as a required merge gate.

## Required CI for documentation changes

The required `ci-required` check always reports a result. A pull request
uses the documentation fast path when its checked-out merge candidate
only adds or edits regular, non-executable files matching `*.md` in any
directory. The suffix is case-sensitive. The fast path checks all tracked
Markdown for valid UTF-8 text. Both modes also run the architecture checker. Other changes, including non-Markdown
changes, removals, renames, file mode changes, and uncertain
classifications, use the full suites. Pushes to `main` and manual runs
also use the full suites. The classifier is taken from the base branch,
so a pull request that changes CI rules still runs full CI.

Both modes verify the [research registry](research/research-management/registry/README.md),
its plan checkboxes and its generated report index. On pull requests the check
also compares study and criterion IDs with the base commit and checks that
new research reports belong to a study. Run
`python3 -B tools/check_research_registry.py --write-index` after editing study
records or report titles. Review the resulting links and stage new files before
checking against the base. The
[verdict instructions](research/research-management/registry/README.md#closing-a-criterion)
describe evidence for a newly met criterion. Run
`python3 -B tools/check_research_transitions.py --base "$BASE_SHA"` with
full history, where BASE_SHA is the exact actual PR target base (dev for
an agent task, main for promotion or an authorized legacy direct PR).
Pass `--previous <full previous PR head SHA>` on synchronization where
previous-head retention is required; do not substitute origin/main for dev. Required CI also checks for dropped obligations on a
shared PR and exercises offline negative controls in both modes.

For promotions from dev, the documentation fast path alone is not sufficient:
follow the [full mandatory pre-merge promotion gate](MULTI-AGENT-DEVELOPMENT.md#4-promote-complete-batches-to-main)
even for documentation-only batches.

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
