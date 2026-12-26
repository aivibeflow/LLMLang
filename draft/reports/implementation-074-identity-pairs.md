# U147 canonical identity pairs

Base `61a60c31dc343d84dc251ad8767a07114a7bdbae`. The existing
[roster audit](implementation-074-named-receipts.md) covers 625 stored
occurrences, including 619 selected occurrences across 39 selections.
The [pair test](../build/server/tests/unified_identity_pairs_e2e.py)
supplements that inventory with controlled changes in isolated publications.
It leaves maintained selections and archives untouched.

## What the oracle checks

The [reader](../src/server/scalar_source.rs) resolves calls and lexical
bindings. The [identity code](../src/library/semantic_identity.rs) hashes
the encoded AST and combines that digest with signature, contract and
applicable target fields. The [named reader and printer](../src/library/named_function_text.rs)
must preserve the identifiers that the binding numbers abstract away.

Each generated consumer exports 28 U8 functions and has two private direct
helpers. An independent package exports one ordered selector. The test
constructs each expected public AST from lexical slots, operator, type,
statement and operand order, inserting exact references from the helper
and interface rows. It compares the entire tree and recomputes BodyHash
and ImplHash with the versioned domains. All 28 BodyHashes must differ
within a publication, including cases that satisfy identical result rules.

| Roles | Rows | Distinction |
| --- | ---: | --- |
| shadow, capture | 4 | Inner slot 3, outer slot 2, initializer reads before binding, return after scope exit |
| arms, choice | 4 | Branch order, explicit early exits versus temporary join followed by a user binding |
| terminal, literal | 4 | Nested choice in a terminal split, U8 literal 7 versus 8 |
| writes | 2 | Ordered local assignments |
| array, store | 8 | Two element orders crossed with two constant indices, read and write places |
| direct, alternate, selected | 6 | Two local implementations with equal contract and signature, imported requirement, both argument orders |

The [ledger](../build/server/tests/fixtures/canonical_identity_pairs.json)
stores each role's ordered ImplHash and BodyHash pair, the two named-text
map digests and both provider receipts. Aggregate digests use SHA-256 over
compact sorted-key JSON. Context entries pair caller, architecture and OS
with the corresponding verification context, in sorted order.

## Publication and recovery

Five fresh MCP runs cover baseline, renamed locals, a compatible provider
replacement, comments with grouped operands, and the exact printed text
of the renamed publication as fresh input. Each commits both packages,
imports clean Git archives into the opposite store, reopens and verifies
again. The printed replay starts without prior consumer rows. Within a
workspace an alpha-equivalent array proposal yields the proven duplicate
warning and retains the existing names. Separate named publications never
share a store. Renaming a parameter unused in the contract preserves the
body but changes the signature. Renaming a referenced parameter without
updating its contract fails. The U16 signature control changes the body.

All five consumers have VersionHash
`23016d9d9950d976a149144baf47e35e4447c752efb5482452a2779791daf6ae`.
The four direct call triples and modular proof query stay fixed across
provider replacement. Both imported callers retain the required interface,
signature and contract. Their 28 target-specific contexts all change
with the provider version and implementation. The test checks each exact
site, successful status and empty assumption list on author and recovery.
Both directions of a stale real version selection fail the Linux build
preflight. Each run also rejects a nonexistent version and nine bad
edits covering pins, suffix, arity, argument type, missing export, escaped
binding, immutable write and unbound contract operand.

No incorrect equality or difference was found in this finite set.
[Terminal split versus grouped value join](implementation-074-terminal-choices.md)
remains a structural distinction. No equivalence by result alone,
statement-bearing value arms, general language completeness, choice of
presentation across publications or native execution is established.

## Reproduction

From the repository root with the existing proof tools on PATH, run

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --features unified-conformance --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
python3 -B draft/build/server/tests/unified_identity_pairs_e2e.py draft/build/server/target/debug/llmlang-server
```
