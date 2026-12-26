# Static declaration revisions in unified conformance

The [ADR-062 decision](../adr/062-package-private-static-variables.md) was
recorded at `5d60f14e46d871cfee3fe829dbb7fc3350f88795` on the isolated
branch from `2f6aa0c97f36efff3e8e1656bdc52d0e5d24e2c3`. The implementation
at `793d51a964c2eb03a1fad2131784b30357137953` keeps the ordinary graph
and SPG package boundary. The only current version selects all its
declarations. Separate snapshots retain distinct revisions of one local
name. A second version row in a live package remains ambiguous.

## Reproduction

Run the following from the repository root with the normal Linux toolchain.

```sh
python3 -B tools/check_unified_vectors.py
(cd draft/build/library && cargo test --locked --lib --test graph --test unified_profile -- static unified_ membership cache_hit_path)
(cd draft/build/library && cargo test --locked --test unified_profile -- rebuild_index historical_)
(cd draft/build/server && cargo test --locked --features unified-conformance --lib -- static_variable static_mcp native_static static_binding static_initializer --nocapture)
```

The Python oracle and Rust comparison agree on the selected version,
binding, structure binding and export frames. The focused Rust selection
passed 65 library, 23 graph and 31 profile tests. Index reconstruction,
shipped manifest reading and byte-identical historical resave passed
separately. The [fixed vectors](../build/library/tests/unified_profile.rs)
include a scalar field change from 0 to 7 with VersionHash changing from
`0172ebc53aae460969d79813ff63454b7e6248b098d977c454c75865bed264a8` to
`ca34ac6ba2d3b12bbeac85cc06303c5734626604c149981ae05e06c47a1e63de`.
The old experimental static field and manifest list tags are reserved.
Historical codecs remain unchanged. No migration of experimental static
bytes is implied.

## Server and startup observations

All ten selected server tests passed. The [ordinary MCP test](../src/server/changes.rs)
authored nested records and a function with the postcondition
`result == 9`, verified and committed the package, and imported its
first version into an independent store. A stale edit was rejected.
Replacing the initializer field 0 with 1 changed the physical revision
and VersionHash while the whole function table stayed equal. Both
catalogs reopened cold. Optimized Rust probes using the native startup
plan observed 0 and 1 respectively. The separate diamond test checked
that each reached package initializes once.

| Store | First verify generation hits/misses | Second verify generation hits/misses | First verdict hits/misses | Second verdict hits/misses |
| --- | --- | --- | --- | --- |
| File | 4/2 | 5/1 | 0/1 | 1/0 |
| SQLite | 4/2 | 5/1 | 0/1 | 1/0 |

This demonstrates a warm verdict hit for the unchanged function.
Neither run generated or replayed a certificate. The store reopen
checks concern selection and persistence, without claiming cold proof reuse.

## Applicability boundary

Admission checks the exact static key and literal again on every graph
reconstruction. The target closure carries the physical key including
ContentHash and the native startup plan uses the selected digest. Changing
a literal invalidates its old declaration and image inputs. Generation
can still miss on a publication change. Verdict reuse requires the
ordinary exact proof inputs.

The admitted grammar has no static read expression. The closed literal
reader refuses structures requiring attached contracts or cleanup.
Consequently the ordinary verifier has no proof of a function consuming
the initial value or a static invariant to replay here. The owner policy
requires that future initial-value proofs consume the exact revision
and that type or invariant proofs track only applicable premises.
No synthetic solver result, new trust path or blanket VersionHash
invalidation was added. Native probes observe startup state only.
These focused results confer no production adoption or release approval.
