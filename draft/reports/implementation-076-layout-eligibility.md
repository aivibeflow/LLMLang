# Checked layout and ownership in MCP applicability

This continues [concrete eligibility](implementation-076-concrete-eligibility.md)
from `f91d9e1b41226a74971a642388b3f5906962f8f8`. The tool remains
`find_functions_by_parameter_types`. On Linux x86-64, requesting
`runtime_profile: "auto"` checks the selected public implementation.
The optional `only_features` filter applies to the selected closure.

## Admission boundaries

* **Construction.** An ordinary invariant constructor must replay its
  canonical body and discharge the state jobs for its exact structure
  type and layout. Public and provided contracts must agree. An attached
  `record_result` claim also requires successful functional result jobs.
  The projection accepts the scalar parameter, local and literal
  initializers modeled by the ordinary invariant checker.
* **Forwarding.** The admitted single tail call replays the existing
  loan, argument, ownership and layout model. Its empty contract must
  agree with the selected mutation provider. Discovery checks both the
  provider's own state and its writes in the caller's places. Imported
  bindings must reproduce the stored compatibility obligation including
  the provider input digest. The emitted call must match the exact
  selected binding. The fixture's public `points.replace` takes source
  then destination. The consumer's own `copyfrom` takes destination
  then source.
* **Words.** The checked scalar path derives word receipts from the
  target ABI and ordered conversions. Each required instance must verify.
  The emitted Linux x86-64 receipt must equal the selected proof input.
  A portable function whose required feature set varies between i686
  and x86-64 remains outside this single direct index. The record path
  resolves word fields under the existing Linux x86-64 layout rule and
  checks emitted layout pins and word receipts. Nonhost queries provide
  metadata only.
* **Owned exits.** The admitted local record operations destroy the
  owner on every exit, or destroy it on an early error and transfer it
  on success. The selected lifecycle graph must contain the same
  implementations as the typed walk. Discovery requests state proofs
  for the root and every release. Each exit must carry its checked
  sequence or transfer. The actual map used to emit Drop must match the
  proven providers. The graph digest, solver request and emitted source
  bind the result to this selection. The profile can supply
  `lang.cleanup` only on this checked route. No static initialization,
  imported destruction, resource handle or ByteVec disposal is covered.

## Refusals

Ordinary authoring of a standalone match on either a unit enum or a
copyable scalar-payload enum with a constant-hash parameter and Boolean
result returns `InvalidArguments` with `unified parameters must be scalar
types`. Nominal lookup and checked enum fields remain available. A
general standalone parameter projection would need an admitted typed
body, verifier and emitter. Conditional file operations, foreign
providers, opaque callbacks, and unverified layouts remain outside the
profile. These changes add no methods, inferred type arguments, partial
moves or presentation rules.

## Focused checks

Use the locked `llmlang-server` binary built with `unified-conformance`
as the argument to the following Python scripts in `draft/build/server/tests`.

| Script | Evidence |
| --- | --- |
| unified_layout_eligibility.py | Constructor and local forwarding, signed and unsigned conversions, checked narrowing, altered word receipt, enum and ABI refusals, File and SQLite reimport, Linux O0/O3 |
| unified_invariant_constructor.py | Independent state and result counterexamples |
| unified_record_package.py | Ordered call, wrong loan, stale provider, repin and stale cursor, both stores and O0/O3 |
| unified_pod_paths.py | Mixed widths, layout and cleanup changes, missing feature filters, invalid release, original artifacts and separately instrumented cleanup replay |
| unified_parameter_discovery.py, unified_concrete_eligibility.py, capability_eligibility.py | Prior type, scalar, sum, provider and feature-index controls |
