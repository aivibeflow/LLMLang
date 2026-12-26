# U035 and U009 dependency evidence for wave 9

The [machine ledger](implementation-074-wave9-dependencies.json) records
37 clean Git selections per store. File and SQLite independently returned
the same canonical ledger digest
`cf74ce052302a4026a7f02261f7b1c244ef39212b26e4a6bd6f6c71fded88bcf`.
It pins each owner path, version, imports, function dump, selected manifest,
ordered reference sites, graph, stored obligations and current receipt
aggregate. Equal version hashes can select different provider inputs.
Resolve them inside each owner's closure, including transitive imports.

## Population

The [earlier 440](implementation-074-named-dependencies.md) included
23 fixture implementations absent here. All 25 retained product selections
(417 rows) matched the earlier versions, imports and function dump bytes.
The 12 additional selections are descriptor syscalls and libc (14 each),
two stdlibs (25 and 43), four scalar stdio wrappers, five single-entry
applications, child_frame (5) and stream_frame (7). Their 117 rows contain
92 distinct ImplHashes, sharing 70 with the retained 328. The union has
350 distinct ImplHashes. No labeled legacy products entered this audit.

| Measure per store | Added selections | All selections |
|---|---:|---:|
| Stored implementations | 117 | 534 |
| Manifest selected | 114 | 528 |
| Foreign declarations | 0 | 10 |
| Direct caller, callee, required contract triples | 22 | 362 |
| Imported triples | 121 | 380 |
| Imported triples with stored call obligations | 109 | 227 |
| Imported triples checked separately | 12 | 153 |
| Target and site checks including cleanup | 127 | 732 |

The six unselected libc rows have no call references. All 524 executable
rows and ten declarations were inspected. The typed traversal matched the
ordinary record graph and selected manifest with the earlier graph fix.
Function references include 97 constant, 75 structure and 17 structure
type edges. The 18 sequence callback annotations match their signatures
and pinned semantics. They specify parameters, with no fixed callback
implementation. No static declarations, cold workers or opaque indirect
call sites occur here. The earlier hosted fixtures remain separate.
Inspection's transitive call view follows stored obligation edges.

## Eligibility and limits

All 362 direct triples have stored obligations. This is structural evidence
only. Of 227 imported triples with obligations, 41 have VERIFIED history,
eight have PROVED_UNDER_ASSUMPTION and 178 have no stored call run.
All 380 imported triples matched fresh dependency checks or explicit
release receipts, including the 178 without runs. This establishes no
independent implementation theorem for those 178. The checker compares
selected signatures and bindings, required rules, provided hashes, target
scope and recomputed v3 dependency contexts. It cross-checks the syscall
transfer correspondence and read/write loan direction, errno adapter
providers and selector, numeric I/O and five consumed-before-callback
release receipts. The recorded conditional rules and primitive assumptions
remain necessary.

The 153 separately checked triples comprise 69 sequence checks, 47
sequence checks with abort, 26 assumed traps and 11 scalar helpers with
typed source effect exclusions. Caller evidence comprises 107 sequence
pairs, 35 empty caller contracts and 11 scalar checks. The added twelve
are ten traps and two scalar helpers. No missing reference or unexplained
imported triple was found within these checks.

Of 34 ordinary workspace verifications per store, nine returned VERIFIED,
nine PARTIALLY_VERIFIED, seven ASSUMPTIONS_RECORDED and nine
PROCESS_CASES_PENDING. Darwin's two selections and Linux libm were restored
and inspected only. No historical UNKNOWN replay, native execution,
process completion, foreign authority or general effect proof is claimed.

Per store, the independent checker rejected five altered context premises
(version, required contract, callable boundary, caller and target), a
missing entry loan, a same-version stdlib receipt from different imports
and lost cleanup consumption. Ordinary MCP separately refused two absent
provider edits. Changing the child wait word to zero or stream advance
count to one preserved dependency compatibility but yielded UNKNOWN
and refused commit for each. Neither result is a proved counterexample.

## Reproduction

The isolated branch descends from `0432f4fa7205f3707967b5dcb81b822d7b5995b4`.
The newer catalog and server were read from the wave 9 reference archive.
Only the earlier verified graph change was overlaid in a disposable build.
The original wave 9 graph source matches the parent of that graph fix.
This result therefore applies to the combined test configuration. No
package, shared branch or wave 9 production source was imported into
the isolated branch. The replay used Boogie 3.5.5.0 and Z3 4.13.3.

```sh
set -eu
work=$(mktemp -d)
git archive 592e70e697c42d737c25815aaab7ce29c4d7c653 | tar -x -C "$work"
cp draft/src/library/graph.rs "$work/draft/src/library/graph.rs"
(cd "$work/draft/build/server" && CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --features unified-conformance --bin llmlang-server)
python3 -B draft/build/server/tests/wave9_dependencies.py \
  "$work/draft/build/server/target/debug/llmlang-server" "$work/draft"
```
