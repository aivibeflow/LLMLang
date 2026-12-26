# U035 and U009 dependency replay on the named catalog

This focused check starts at `22eb4dc76306c340553be70bcc90798a82bcf38b`.
The [ledger](implementation-074-named-dependencies.json) references the
[wire inventory](implementation-074-named-catalog.json) by path and
VersionHash. All 440 occurrences retain the previous cross-host stream
digest `d716828b136644289e08c088bcfe9e227bf4c9c68e72e815f30d99de05911fcd`.
That stream covers the exact named source, canonical AST, BodyHash,
ImplHash and original wire digest. The 602 labeled rows stay outside
this comparison. No publication files changed.

## What changed

The graph walker now follows the paired implementation and required
contract in checked stream dispatch's `record_direct` table. The two
framing bodies use 31 entries at 76 ordered direct operations. Their 72
import operations use the separate qualified reference table. Multiple
sites can collapse to one graph edge. The order is committed by the
canonical body and the site's ordered operand digest.

Each of the three Linux stdlib selections gained eight missing edges.
Open carries the File and options structures plus access, creation
and error constants. Close, seek and release each carry the receiver
structure. The graph also follows the exact nominal fields in ordinary
frame input, launcher, scoped read/write buffers and write_all forwarding.
Inline policy digests and provider versions are not local nominal keys.
Only type fields contribute body-surface record spellings. Text payloads
and symbols do not select structure types.

## Checks and limits

The [MCP test](../build/server/tests/named_dependencies.py) restores
clean Git copies with separate catalogs for colliding selections.
It reconstructs exact call pairs from reference shapes, checks each
qualified prototype against the selected provider and its bindings,
and classifies nominal tokens against the package tables. It compares
outgoing edges, version membership, signature and layout pins, proof
links and transitive inspection edges. It also compares the File and
SQLite receipts. Run IDs and timestamps are not stable proof inputs.
The ledger compares obligation identities and contexts, verifies each
run's obligation edge and counts statuses without replaying solvers
for historical UNKNOWNs.

A local hosted cold operation carries a name and ordered arguments.
Four occurrences resolve to three exact task interfaces through the
selected Linux bindings. Their edges are present in call obligations.
The body alone does not pin a local implementation. Inline scoped
operations use the enclosing provider table. No arbitrary callback
target discovery or static-variable access occurs here. The mutation
test refuses an unknown callback, a forged implementation and a forged
required contract. A comment containing decoy references preserves the
original identity. A focused graph test separates byte and symbol data
from typed record evidence.

## Results

Of 440 stored rows across 29 roots, 437 are manifest members. The other
three are portable Linux core libc helpers. The ledger lists their exact
ImplHashes. Across the 29 selections the walk found 332 direct, 120
float-direct, 28 interface and 31 dispatch reference entries. It checked
605 package references plus three release-close references, 18 embedded
provider implementation pins, four explicit provider contexts, 17
toolchain primitive references and ten foreign import declarations.
There were 16 retained type-to-layout rows and no static declarations.

All 341 distinct local call triples and three selected cold worker
triples had matching call obligations. Of 275 distinct qualified
triples, 134 had them. The other 141 consist of 116 vector provider
pairs, 16 trap pairs and nine syscall example operation pairs. These
remain typed dependencies. A missing separate call obligation does
not establish verification or authority. Counts deduplicate per
selection and sum across selections.

The 478 distinct local obligation triples expand to 564 edges across
the inspected dependency closures. The graph includes 517 body,
326 public refinement and 478 call obligation records. Retained run
statuses include 375 UNKNOWN, 60 NOT_RUN, 137 PROVED_UNDER_ASSUMPTION
and 30 ASSUMED. No inference about current proof validity follows
from historical run status.

## Stale evidence

Both stores refused the archived bootstrap_scalar_stdio import with
`call obligations disagree with the resolved source`. This also occurred
before the graph changes. The test retains that refusal and reauthors
the four named sources in a temporary workspace through the existing
stdio preflight. Both stores reproduced version
`f70491eabf661bb289473b93672cb784a29722c307249a2dd2dd72e713772ef7`
with stdlib `8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`.
The `stdio_contexts` table compares all archived and fresh call rows by
caller, callee and required contract. Read matches. Stdin, stdout and
write_all have changed verification contexts and obligation hashes.
The stale import still needs an independently reviewed evidence refresh.
The fresh conditional checks grant no additional descriptor, foreign
or runtime authority.

## Reproduction

From the repository root on Linux x86-64 run

```sh
(cd draft/build/library && cargo test --locked --lib -- graph:: graph_membership::)
(cd draft/build/server && cargo build --locked --features unified-conformance --bin llmlang-server)
python3 -B draft/build/server/tests/named_dependencies.py draft/build/server/target/debug/llmlang-server
```

The focused graph suite passed 36 tests. The two-store check used
ordinary MCP and separate fresh captures per profile. Darwin rows
are metadata only. This run contains no native execution claim.
