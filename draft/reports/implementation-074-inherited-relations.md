# U147 inherited record relations across parameters

Base `58419c374f0d7fbf200c609bb255d0ac8ef3999b`. The
[ADR-054 mapping](../adr/054-structure-operations-and-object-behavior.md)
used in the [MCP test](../build/server/tests/unified_inherited_relations.py)
is the sole ensures predicate

```
record_result(left.x = origin.left.x + 1, right.x = peer.right.x)
```

Each source Start has two physical Cell parents with an I32 field x.
Start requires left.x < 0 and right.x >= 0. Finish has separate logical
and layout identities and requires left.x <= right.x. The selected
preconditions justify the increment and the final comparison. The
preservation equation names the other argument explicitly.

## Implementation

* Preserve ordered source slots and qualified paths in the canonical
  initializer. Reconstruct from named text and bind the logical signature
  separately from the selected Linux x86-64 SysV type and layout.
* Check the physical tree of each source. Qualify entry predicates by
  both argument name and component path. Bind the ordered source list
  and premises in the construction digest. The four leaves remain
  independent even when parameter types and both parent revisions match.
* Check component write invariants and the root operation-exit invariant
  independently of body conformance and public refinement. The forwarding
  function declares peer first and passes slots 1, 0. Its proof substitutes
  the selected required mapping. The selected provider must independently
  pass body and call refinement checks. The client retains the result
  declaration and layout closure even when no parameter has that type.
* This route constructs a fresh copyable result from copyable values or
  immutable shared inputs. It excludes mixed passing modes, exclusive
  borrows, noCopy transfers, implicit ancestor extraction, new conditional
  forms and teardown. No managed runtime or cleanup ordering rule changes.

For the later extensions see [mixed modes](implementation-074-mixed-relations.md)
and [local single-release transfer](implementation-074-transfer-release.md).
The following measurements cover the homogeneous cases only.

## Evidence

Build the locked unified-conformance server and run
`python3 -B tests/unified_inherited_relations.py target/debug/llmlang-server`
from `draft/build/server`. Each store creates isolated packages, commits,
imports clean Git checkouts, checks named replay and hash projections,
and checks graph edges and selected call proof contexts. Linux O0/O3
executions are unchecked observations of three independent input pairs
per entry including signed boundaries.

| Package | VersionHash | Constructor ImplHash |
| --- | --- | --- |
| values | `d23cf8179cbae6c7ba9bda5b08b7a126d79dc01953062c26ae026b67a1f6ec7b` | `234f821eee1ceffd3cc2867244f994d3fd62518a55672c50675f7609d94d825e` |
| loans | `c3500d1ec4bc17d28eb0af8840af9cafff6dfba4c3c6e5777784800937333bf5` | `4f946635e9f9524090e8cff60ab69d7bdf942f14f7c3d0b408746fed4cc1071b` |

The wrong-source provider failed with origin.right.x = 0 and
peer.right.x = 1. Its state checks still passed. Checked subtraction
followed by addition failed at origin.left.x = -2147483648 even though
the mathematical result equalled the promise. Weakening each source's
invariant to left.x < right.x admitted origin (0, 1) and peer (-1, 0).
The equations then imply (1, 0), which fails the separate Finish check.

## Compatible provider replacement

Both stores rejected the stale import at build and the direct replacement
with a still-pinned caller at apply. Reordering the two addends in the
replacement changes its implementation. Repinning the imported requirement
preserves client version
`be988c95610b8cbfa91960e5207fc8b8c6b966e8abecdb274a9f3c7a08d25078`
and wrapper
`4cb4dec4a4cf6dd77adcb0d4d3d9c50c8e6b56d14c59991c0f78999b5d881847`.
The import selection changes independently.

| Evidence | Original | Replacement |
| --- | --- | --- |
| Provider ImplHash | `234f821eee1ceffd3cc2867244f994d3fd62518a55672c50675f7609d94d825e` | `3c67cdc98b62bb1a6d6783edd3f124d0acb65de8bbf17fb21c246b9e264fb88d` |
| Call obligation | `e1419654c3795d41ad1fc3a5a3f8b4d3abe57322d0f6ec7f79ee7ae639fdc9ea` | `8e79d2f3bcb5f992e0d6bb5bed37b30bf586f76e308c239cd2581ba9887fbd15` |
| Wrapper proof context | `269fab5399c8f099290f5c8ab72691a48b6232ba0763382edf51c8460d838a0c` | `0ae689889e81a9d62996db8437315a311ed46985374b2c73ce7e44d03f674122` |

Per store, 22 change sets were refused, five failed proofs prevented
commit and one stale build was blocked. These checks include mismatched
argument modes, duplicate slots, incomplete promises, a changed
preservation claim, invalid field/layout paths, a forbidden-copy input
and two same-type caller permutations.

Focused checks passed 27 library and 10 server tests. MCP coverage
included the new inherited relations script and regressions for
`unified_typed_paths`, `unified_record_multiplicity` and
`unified_owner_guard`. The managed protocol tests remained green.
