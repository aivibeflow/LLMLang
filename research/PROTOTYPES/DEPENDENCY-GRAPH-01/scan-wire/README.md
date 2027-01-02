# Ordinary byte traversal transport

[conditions.rs](conditions.rs) takes the validated SPG library
`terms::Obligation` directly. It emits the declarations in order, the
single domain premise and the positive violation assertion. No source
text, rule name, case identity or solver output selects a formula.
The closed traversal symbol vocabulary prevents binder capture. Unsupported
operators, declarations and premise counts fail before a job can be
returned. Formatting preserves the legacy path and postcondition layout
because the existing certificate key includes the exact wire.

This is a proposed adapter for the [ordinary sequence planner](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/src/server/sequence_proof.rs#L2828-L2849)
at `4a8412d75a43851af5bbcf26f53114dfe1159cf2`. It depends on
[common terms and projection](https://github.com/aivibeflow/LLMLang/commit/fc153051ddde120a4fb9dcdacc465fcae9909e77)
and targets the [workspace inspection boundary](https://github.com/aivibeflow/LLMLang/commit/918e0e4eef4f76c3c2a86eeb7b3eb2b83627445a).
Neither dependency is integrated here.

```mermaid
flowchart LR
    A[Validated named source and stored AST] --> B[Checked typed operations]
    B --> N[Native checked loop]
    B --> P[SPG scan projection]
    P --> I[Inspection metadata]
    P --> W[conditions.rs]
    W --> J[Existing sequence job per role]
    I --> R[Inspection response]
    J --> R
```

Only the wire adapter is supplied here. The planner must derive the
projection during ordinary planning even with inspection disabled.
Passing the same projection to the observer prevents divergence between
the typed subject and the job. The backend and the projection must agree
on the resolved source operations.

## Required owner changes, in dependency order

1. In `changes::put_unified_function` (changes.rs:2328–2346), keep the
   documented signature, rule, intrinsic, provider and target gates.
   Replace the fixed `Form::Search` template and reconstruction through
   `NamedFunctionText::{from_source_tokens,project,check_signature}` with
   structural named parsing, canonical rendering and replay using the
   same typed operations as `callable_source::project_named_byte_body`.
   Resolve parameter and local bindings by identity. Keep source and SPG
   round trips mandatory. Require the unchanged zero initializer unless
   a separate decision changes the existing skip-first refusal.
2. **Stride two has an additional blocker.** Although `scan::lower`
   takes a stride, [scan::project](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/src/library/canonical_ast/verification_ir/terms/scan.rs#L97-L111)
   requires `IncrementToBound`. The AST rederives this measure with a
   unit increment. A stride above one requires a distinct positive-stride
   measure. Its [current source route](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/src/server/callable_source.rs#L370-L378)
   is historical and excludes unified packages. Authorize and implement
   a structural positive-stride rule for this profile before supporting
   it in both normalization and projection. Preserve measure rederivation,
   unique counter update, fixed bound, no skipped increment, arithmetic
   bounds and progress. Never label a nonunit increment as unit.
3. Factor checked operations out of `scan::project` after AST validation.
   Retain the immutable slice, length, cursor test and indexed read,
   equality polarity, checked optional return offset, checked update and
   exhaustion. Use these operations in `byte_search::{check,check_row}`
   instead of whole-body equality. Preserve the exact contract and all
   existing checks on reload and dependency effects. In
   `native::lower_body_inner` (native.rs:4308–4309) pass the operations
   to `byte_search::lower`. Its current signature-only `.position()`
   emission loses every changed operation. Emit the checked loop with
   the actual comparison, return and increment, including bounds and
   overflow behavior. Keep unsupported sources closed.
4. In `sequence_proof::job`, replace the literal traversal and
   `first_observation_conditions` call in the unified scan arm with
   `conditions(&projection.obligation).map_err(|_| unsupported())?`.
   Preserve all current rule and intrinsic checks, resolve the selected
   target and pass the wire to `sequence_job(check, implementation, rule,
   wire)`. Pass the same projection to `scan_inspection::observe` instead
   of reprojecting inside the capture. Leave metadata outside the job.
   Keep the grammar, implementation, provider, role, language registry,
   projection, phases, exact bytes and assumptions bound to replay.
   Refuse unresolved evidence and keep all mandatory legacy gates.

## Development check and integration boundary

Run `./check.sh` with the pinned Git object and its locked Cargo
dependencies cached. It builds the unmodified library in a temporary
directory. [test.rs](test.rs) uses actual validated ASTs, the public
projector and [retained ordinary assertions](../../../formal-verification/RT-33/SMT-FIRST-BYTE-COMBINATION-01/ordinary.json).
It checks exact wire equality for the reference, reversed comparison
and shifted return, distinct identities, the reference v3 digest and
certificate key, and source, measure and transport refusals. Typed edits
do not establish that the ordinary source gate accepts those edits.

For future integration use the existing `create_package` and
`apply_change_set` recipe and `Server::inspect_workspace_scan` method
in [the server test](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/src/server/sequence_proof/scan_inspection/tests.rs).
The latter is an in-process method. Do not assume a public MCP command
of that name. Require unchanged plans before and after inspection,
distinct jobs across all four accepted inputs, both roles per input,
and refusal of the unsupported needle expression. This check does not
run that workflow. No new observations, solver runs, correspondence
proof, admission or criterion closure follow. The
[acquisition gate](../../../formal-verification/RT-33/SMT-FIRST-BYTE-COMBINATION-01/LIVE-MODEL-PREREQUISITE.md)
remains in force.
