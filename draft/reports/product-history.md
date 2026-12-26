# Published certificate replay by obligation

The base is `b5c16dd7b1e7fd6dbef0f8b2b18b4e41a87c9ead`. A fresh Git archive
supplied the actual package directories to HTTP MCP. Rerunning the independent
protobuf inventory reproduced the [committed inventory](implementation-073-075-certificate-retention.json)
byte for byte across 23 histories, 4,551 runs and 79 inline witnesses.

All 68 distinct certified unified root obligations already have published
evidence. There is no missing eligible witness to append to these dumps.
No product file, pin, toolchain selection or historical row changed.

| Clean workspace, per store | Archived runs | Inline | Distinct root rechecks | Linked rechecks | Distinct queries covered | Direct Z3 | Boogie batches |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Linux framing stdlib | 329 | 19 | 14 | 0 | 13 | 0 | 0 |
| bootstrap_spg_framing | 2,139 | 57 | 53 | 3 | 55 | 0 | 0 |
| bootstrap_rust_compiller | 10 | 1 | 1 | 1 | 2 | 0 | 0 |
| stdlib 0.9.42 | 103 | 2 | 2 | 0 | 2 | 21 | 1 |

Counts are cold verification after import in File and SQLite. Compiler and
scalar stdio controls used the base reader. The compiler rechecked its frame
layout and a selected stdlib proof. Scalar stdio had zero certificate or
solver activity and recorded assumptions. The other packages remained
PARTIALLY_VERIFIED. Each linked count is a use of an existing provider proof.
These totals do not measure full package verification coverage.

## Two owners sharing a query

The reader previously stopped at the per-request wire memo. It checked 13
stdlib witnesses and regenerated the fourteenth, despite six archived copies
of the second append obligation on query `f71cb1d2`. Cold, warm and commit
added three duplicate certificates to the working export. Framing similarly
rechecked 55 and regenerated one for `trap_action_json()`, sharing `e0573fa7`
with `sourced_text_json()`.

For a repeated wire with a certificate candidate, the reader now consults
the exact current owner, rule and context, checks the witness again and
counts solver savings only once. Embedded dependency report shapes stay
unchanged. On both stores the two stdlib import passes each checked 11
certificates across ten queries. Cold, warm, commit and restart each checked
14 across 13, with zero generated and zero solver starts. The working
export grew from 329 to 434 runs, retaining exactly 19 witnesses and every
original row. Framing cold verification generated zero and also avoided
duplicate solver credit. Its two import passes checked six and eleven
certificates respectively with zero solver starts.

In disposable copies all six candidates for the second append obligation
were replaced with wrong-role decimal evidence, truncated payloads and
opaque 12,288-byte third-party payloads. The sibling stayed valid. Import
started exactly one direct check, then zero on the second pass. Cold
verification regenerated one certificate, and warm, commit and restart
again checked 14. All damaged rows survived the export alongside one new
witness. This checks transport of well-formed oversized opaque evidence,
without asserting its mathematical validity. The focused Rust history
tests also refused changed layouts, missing dependencies, stale roles and
unchecked verdicts.

## Why 21 labeled witnesses stay local

The historical label resolves to snapshot
`eee98608ddb8b3ee84c2617287605ecc103c93b2fb2907688598dc752a1e1b2f`.
Cold verification rechecked two Boolean witnesses and generated 21 others.
Warm verification and restart each reused all 23 with zero direct starts
or batches. Both stores returned Conflict on commit because the binding
version already identifies a different snapshot. Historical snapshot
identity includes verification history. The original 103 rows remained
unchanged. Replacing the label would invalidate existing archive pins.

In a separate empty SQLite catalog the maintained stdlib publisher selected
the same VersionHash, but only 49 of 53 function IDs matched. Linux read,
write, read_exact and write_all changed, as did the binding hash.
[The comparison](product-history-label.json) lists old and rebuilt IDs and
the exact obligations for every query. All 23 formula keys matched and
zero obligation hashes matched. The alternative export cannot supply the
missing evidence for this snapshot. A separately authorized archival
migration would be needed to change this published history.

The one genuine Boogie batch includes the scalar public and body checks
for `stdlib.unsigned_abs(value: I64) -> U64`. The source digest was
`f57b39b0ad9e028dfb0d8cb2f77c3c9d04584dc0a10d13c2a5d41d22383f4548`,
with 50 procedures verified and zero errors. This route produces no
independently checkable portable witness. Its local receipt cannot be
exported as a checked certificate. Static construction ownership remains
outside this change.

## Reproduction

Use the unified-conformance server with the configured proof tools.
Run the following from the repository root with a fresh output directory.

```sh
T=draft/build/server/tests
export PYTHONPATH=tools/bootstrap:$T:tools
D=$(mktemp -d)
git archive HEAD draft/packages | tar -x -C "$D"
P="$D/draft/packages"
B=draft/build/server/target/debug
python3 -B "$T/certificate_inventory.py" | cmp - draft/reports/implementation-073-075-certificate-retention.json
rustc --edition=2021 "$T/fixtures/damage_scoped_append.rs" -L dependency="$B/deps" \
    --extern llmlang_spg="$(ls -t "$B"/deps/libllmlang_spg-*.rlib | head -1)" -o "$D/damage"
"$D/damage" "$P/profiles/linux-framing/stdlib" "$D/bad"
for store in file sqlite; do
    for mode in clean label framing compiler; do
        python3 -B "$T/product_history_target.py" "$B/llmlang-server" "$P" "$D/$mode-$store" "$store" "$mode"
    done
    python3 -B "$T/product_history_target.py" "$B/llmlang-server" "$P" "$D/bad-$store" "$store" bad --damaged "$D/bad"
done
cmp "$D/label-sqlite/comparison.json" draft/reports/product-history-label.json
```

The driver supports additional warm, commit and restart checks on the larger
roots. Only their measured cold workspace results are reported above.
