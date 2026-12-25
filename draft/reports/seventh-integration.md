# Seventh draft integration

The [focused ledger](seventh-integration.json) separates the server at
`b1ae6e0da9fb60232784f3186c928afa7e6b3ee3` from the final server at
`b0460a2c59e08e9b4f7a21240609ffc1a0571980`. Both use unified conformance.
The optimized development server used CARGO_PROFILE_DEV_OPT_LEVEL=1
and CARGO_PROFILE_DEV_DEBUG=0. Linux x86-64 package observations below
use O0. Native artifacts remain unchecked.

## Static revisions and mixed targets

The [static reproduction](implementation-073-075-static-content.md)
passed the independent vectors and 122 library, graph and loader tests.
On the final server 30 focused tests passed, including static, cleanup,
callback, dependency, feature, SIMD and instruction refusal checks.
File and SQLite both refused stale edits. Replacing the selected literal
changed the declaration ContentHash and VersionHash, preserved the function
table, produced one warm verdict hit with zero misses and generated or
replayed no certificate. Cold startup observed the selected values 0 and 1.
O-6 is approved. Initializer-dependent reads and invariant-only reads
remain outside the admitted grammar. Their proof reuse is untested.

The first executable probes rejected an x86-64 entry on Linux AArch64.
Portable exports had extended the entry to all publication targets.
Publication now includes the entry only in its declared scope. Every
matching binding still contributes its closure. Explicit wrong-target
executable requests remain errors. The focused regression exercises
every registered build target, a missing entry and an independent
portable export.

## U149 observations

The [branch report](implementation-080-active-catalog.md) retains its
272 compatible and 276 across-profile counts at its original scope.
The [updated baseline](implementation-080-size-roster-b1ae6e0d.json)
replayed all 78 implementations across nine packages from both stores
into both cold stores. The first debug compiler request timed out.
The optimized run passed under the same limits. All four provider and
compiler archive pins were refreshed, including the derived feature
index. Exact versions and imports matched. Ten Darwin declarations
passed without a Darwin build.

The v2 runner in [expand_size_catalog.py](../../tools/bootstrap/expand_size_catalog.py)
uses that baseline with the reproduction commands in the branch report.
For this focused run the additional profiles went from File to cold
SQLite. The generic profile also ran in reverse. The compatible graph
has 144 implementations across eleven packages. Its four-function
builtin provider cannot be replaced by the separate 131-function
numerical builtin publication while retaining those imports. The union
has 290 distinct package and implementation pairs, including alternative
stdlib profiles. Neither count establishes historical correspondence.

* Twelve original generic rows published together. The old blanket
  refusal for iter_mut failed. Original and_then lacks the exact
  postcondition, position_iter needs Option<USize> and join needs ByteVec.
  The qualified raw write loop now has a conditional exact provider
  proof. Unqualified and mutated variants still fail.
* Arithmetic replay selected 27 stdlib, four calculator and three of
  four balance bindings. The 53-helper framing library checked 111
  call obligations and 83 vector dependencies. Separately, the final
  55-row executable replay checked 147 call obligations, 86 vector
  dependencies and 41 stage0 cases. It remains partially verified.
* The final server restored the exact helper archive and its three
  providers, re-authored main and checked the linked frame, helper and
  launcher receipts against the cold build. All 35 bindings were selected.
  Native launcher, renderer and cleanup checks passed.
* Initial numerical runs exhausted verification deadlines, including
  a commit after successful preview. Reverification and publication
  of the retained revision passed with the same limits. The
  [lane packet](implementation-073-075-libm-lane-b1ae6e0d.json)
  matched all 131 implementation pins. Cold SQLite selected 122,
  checked 365 floating and 26 lane obligations and ran native probes.
  Two U128 helpers and their dependent historical square root remain
  outside this selection. The [final routing run](implementation-073-075-libm-builtin-routing-b0460a2c.json)
  repeated 21 SIMD exports and 65,536 EXTRQ pairs. Only local linked
  sample hashes changed from the [first run](implementation-073-075-libm-builtin-routing-b1ae6e0d.json).
  The 16 runtime inputs, 13 provider proposals and 21 boundary hashes
  were rechecked. Hardware assumptions remain pending, with no selected
  outcome or linked approval.

U147, independent review, the full cold matrix and native Darwin
verification remain open.
