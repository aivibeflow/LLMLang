# Discovering bootstrap source profiles over MCP

**Proposal for owner review only.** No endpoint, schema, profile or admission
is established here. At `23b3dc4f` the [library inspection](../../draft/src/library/source_profile.rs)
validates supplied declarations and returns `Unsupported` for compilation.
The server has no configured source member pair to advertise.

## Owner decision

Choose the query surface and designate who publishes the versioned member
declarations and project allowlist. I recommend a dedicated read-only query
over an owner-controlled configuration, scoped to a visible unified publication.
Decide separately whether to expose candidate filtering once both transitive
analyses exist. Neither operation would authorize a build or change a workspace.

| Option | Compatibility and cost |
| --- | --- |
| Add an opt-in source member or composite selector to [`inspect_spg`](../../draft/src/server/main.rs#L929-L1027) | Reuses publication lookup and live dependency checks. Requires a new mutually exclusive selection mode, incompatible with table, key and graph options. Preserve all existing responses when omitted. Never encode a profile as an SPG table or modify the manifest. |
| Advertise a separate profile metadata query | Keeps inspection, paging and historical clients unchanged. Requires explicit schema discovery, authorization and stale-selection handling. Reuse the same publication visibility and live-input checks. |

Under [ADR 031](../../draft/adr/031-llmlang-server-mcp-package-authoring.md),
advertise the approved input and output in `tools/list` before use. Older
servers lacking the advertised operation or selector cannot answer. Preserve
[ADR 054 parameter search](../../draft/adr/054-structure-operations-and-object-behavior.md#mcp-find-functions-by-parameter-types)
and its existing [native target and runtime rules](../../draft/src/server/parameter_discovery.rs#L198-L246).
An agent must never send `bootstrap` as a native target or infer a profile
from the enumeration of registered feature names.

## Proposed read path

1. Resolve the package name against an expected publication version and
   imports. Require read access only. Resolve the requested source member
   or named composite using the configuration pinned for that publication.
   Return the scope, configuration revision and normalized declaration
   digest. Reject stale pins and caller attempts to override availability.
2. Identify each configured member by its exact profile digest, empty
   `arch`, `c-lang` or `rust-lang` OS, LLMLang edition, language component
   registry digest, feature registry digest and canonical declared feature
   list. Member references must bind their own toolchain, runtime and
   eventual ABI context. Keep provider grants separate.
3. For `bootstrap`, inspect both members in C-then-Rust order. Report
   their declared intersection and the distinct project allowlist B.
   [ADR 076](../../draft/adr/076-target-profile-capability-bitset.md#shared-crust-bootstrap-profile)
   requires both `lang.type.i64` and `lang.type.u64` in B and B within
   the intersection. Mark absent or incompatible configurations incomplete,
   identify the missing prerequisite and withhold the composite filter.
   Never substitute the minimum list for actual member declarations.
4. Report compilation as **`Unsupported`** even for valid declarations.
   Qualification would independently require both member results for the
   same selected source and complete applicable evidence.

## How an agent could filter candidates

Use B as a planning constraint, intersecting it with any stricter applicable
caller allowlist. For each candidate, require complete, current transitive
requirements for both exact selections, including imports, indirect targets,
generated helpers and runtime dependencies. Compare each set separately
with the constraint. Return a feature match only when both fit. Bind the
result to both analysis contexts, closure digests and configuration identity.
A missing, stale or incomplete summary yields unknown with a reason and no
positive match. An empty completed set is distinct from unknown.
Direct `function_features` rows alone cannot answer this question. A match
still leaves ABI, provider, contract and compilation checks open.

## Acceptance before exposure

- On File and SQLite, use the same [maintained compiler](../../draft/packages/bootstrap_rust_compiller/README.md)
  publication and its real dependency pins. Today require a missing-pair
  diagnostic. Once real C11 and Rust member declarations are configured,
  independently recompute the two digests, intersection and B checks.
  Require identical results after reopen and member reordering.
- Reject a nonempty source architecture, duplicate member, unknown or
  unsorted flags, missing integer width, stale edition or registry, and
  a one-sided feature in B. Change one member pin and invalidate old results.
- Follow `main` through `project_call` to `call_operands` on each route.
  Missing route evidence must withhold a match. When both closures are
  complete, check a fitting constraint and one excluding a required flag.
  Neither case may change compilation status.
- Verify denial outside the permitted publication, unchanged legacy
  responses, and no authoring, verification, publication or build side effects.
