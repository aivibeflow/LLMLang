# U150 wave 7 named catalog reconciliation

The [per-selection ledger](implementation-074-named-catalog.json) covers
[wave 7](implementation-073-075-integration-wave7.md) at
`8c6308eaa9851a40cb1585e4009c3d8e47af155a` and the named replay at
`89e67d396afecfa86b64d7048d2a54537bade920`. Its SHA-256 is
`291ce0a26fea183358f64a2eeb5dcc44ff553fb9cefc2d9b952bb1ae13a8a77f`.

## Product accounting

| Stored representation | Selections | Executable occurrences | Foreign declarations | Distinct ImplHashes |
| --- | ---: | ---: | ---: | ---: |
| Historical v15 source with live labels | 16 | 592 | 0 | 592 |
| Historical v17 structured foreign bodies with live labels | 1 | 0 | 10 | 10 |
| Unified canonical text v1 | 25 | 407 | 10 | 328 |
| Product total | 42 | 999 | 20 | 930 |

There are **1,019 occurrences**. Each selection stores its own rows.
Within a selection each ImplHash occurs once. The ledger records VersionHash,
dependencies or exact imports, FUNCTIONS dump SHA-256, counts and shared
identities. `bound` counts distinct implementations with selected bindings
before target precedence. Unbound rows stay in the denominator. For the
labels the [existing closure check](../../tools/check_unified_coverage.py)
finds 580 bound and 19 further reachable rows. The three remaining syscall
rows have [continuation roles](../packages/README.md).

Of 328 unified product ImplHashes, 284 occur once, two twice, 39 three
times and three four times. All 44 repeated IDs have identical decompressed
Protobuf records including spelling and metadata. This accounts for 89
additional occurrences. No labeled ImplHash recurs in another selection.
The 328 implementations use 324 BodyHashes. Three pairs have the same
signature and contract but different portable and Linux scopes. The two
Darwin fcntl declarations have different signatures and contracts. The
ledger records all four pairs.

For the 17 labeled selections the historical [comparison snapshot](../build/server/tests/fixtures/package_equivalence_snapshot.json)
reports 592 EQUIVALENT rows and ten DECLARATION rows. Only 93 of those
historical candidate BodyHashes occur anywhere in the named product
catalog. This intersection is a comparison of digest values only. It
establishes neither provider substitution nor frontend admission. The
92 retired bootstrap inputs in the comparison snapshot stay outside
the product count. The ten active labeled declarations retain their v17
import identities independently of the ten unified declarations.

The source-role counts use the [Linux core receipt](../build/server/tests/fixtures/core_publication.json)
for 4 builtin, 9 syscall, 9 libc and 41 stdlib labeled roles. The
[numerical receipt](implementation-080-composed.json) maps 121 libm roles
and excludes 13 conditional hardware rows. The [Darwin receipt](../build/server/tests/fixtures/darwin_publication.json)
maps ten declaration roles with NO_OBLIGATIONS and keeps 11 macOS File
proposals at REQUIRES_PROOF. The five separately published application
entries and the two address helpers do not imply full program replacement.
These mappings answer a different question from the 93 digest matches.

## Evidence and limits

The [audit](../build/server/tests/named_catalog_inventory.py) reads the
actual LZ4 records, checks the historical source and declaration bytes
against the labeled tables, requires the named Protobuf arm in all current
unified records and checks signature and implementation hashes. It ties
every unified path to the exact earlier replay selections and verifies
dependency revisions. The [first](../build/server/tests/unified_active_named_e2e.py)
and [companion](../build/server/tests/unified_profile_named_e2e.py) MCP
tests and the [fresh staging tests](../src/server/changes.rs) provide
the AST reconstruction and BodyHash checks. The audit alone cannot prove
source semantics.

Four additional maintained test selections contain 23 named functions.
These include the previous 18 hosted rows and the five newly accounted
[completion_work](../build/server/tests/fixtures/completion_work) rows.
The total replay scope is **440 named occurrences** with **351 distinct
ImplHashes**. All 29 unified directories are accounted for. The 13 other
non-product server and bootstrap tool directories use older fixtures.
There is no remaining untested unified product family in this inventory.

For completion_work the File and SQLite clean Git replays both returned
VersionHash `b6dc3f5a547145c20d260246c09a3dfe641d4551a5d9a1c098a4228a06e4878f`
and group digest `3941d8a67ba4a01de53d4909742cbe7a7bf2d82b36619ea2e3afb8b22233b341`.
The [direct test](../build/server/tests/unified_completion_work_e2e.py)
authored, verified, committed, imported and reopened the five functions.
It verified ten obligations and reused all ten after restart on each
store. It checked the moved and direct await paths and rejected spent
and lost work, illegal blocking, stale pins and a damaged archive.
The flipped guard produced a postcondition counterexample. Linux O0
and O3 on each store remain unchecked native observations. This scalar
and affine evidence does not discharge the hosted primitive assumptions.

The companion fresh-row and mutation tests now cover 308 occurrences
alongside the earlier 132. The wire test rejected 790 mutations across
these 308, including one more missing direct reference. No fresh solver
campaign was run for libm. Existing proof limits remain as recorded in
the [profile evidence](../../plan-adr.md#u150-companion-selections-from-wave-7).

The [syscall refusal driver](../../tools/bootstrap/check_syscall_examples.py)
restored the exact available providers independently on both stores.
Application 0005 failed the ordered LaunchArgs dispatch check and 0006
failed the repeated scalar literal check. Applications 0004, 0007 and
0008 failed scalar signature admission. These are current unified proposal
failures. They do not invalidate the labeled applications. The [remaining
provider and lifetime requirements](../packages/profiles/linux-syscall-examples/README.md#why-the-five-program-packages-remain-labeled)
are separate from the first diagnostic. No admission outcome is inferred
for the other labeled sources.

## Plan assessment

Keep each item partial at language scope. The following observations
apply to the checked corpus.

| Item | Evidence and remaining limit |
| --- | --- |
| U005 | The [semantic AST design](../adr/implementation-073-075-ast.md) specifies covered shapes. The 0004–0008 examples still need typed I/O, control and lifetime coverage. |
| U008 | Strict typed reconstruction and negative mutations cover the active wire records. They do not supply typed nodes for every frontend shape. |
| U009 | Exact source reauthoring works for the named corpus. The five failed proposals give concrete frontend limits even with current providers restored. |
| U011 | Extra comments and whitespace preserve the full staged rows. This does not cover all alternate source syntaxes. |
| U012 | Fresh staging retains ordered ASTs and completion_work checks explicit ownership paths. Foreign buffer effects, continuation and descriptor cleanup remain separate obligations. |
| U014 | The replay checked versioned encoding, deterministic bytes and hashes on Linux. Cross-environment parity for every supported environment is unverified. |
| U026 | All 417 product and 23 fixture records use the named arm. Existing AST-only compatibility paths and forms outside these selections are not covered by this finding. |
| U150 | All selected named records reconstruct. There is no demonstrated missing codec in this set. Independent same-identity presentation remains undecided. No broader syntax closure follows. |

## Focused reproduction

From the repository root with the locked unified-conformance binary built,
use a fresh work directory. The last command restores providers and tests
ordinary refusals without publishing or building them.

```sh
server=draft/build/server/target/debug/llmlang-server
tests=draft/build/server/tests
work=$(mktemp -d)
python3 -B "$tests/named_catalog_inventory.py"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib profile_named_reauthor -- --ignored
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib profile_named_wire -- --ignored
python3 -B "$tests/unified_profile_named_e2e.py" "$server" completion_work
python3 -B "$tests/unified_completion_work_e2e.py" "$server" --evidence "$work/completion.json"
python3 -B tools/bootstrap/check_syscall_examples.py "$server" "$work/refusals" --refusals-only
```
