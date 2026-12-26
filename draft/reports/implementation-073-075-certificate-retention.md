# Checked certificate retention on the selected package dumps

Base `bafca34a3b2bc993d144ff848e0567f2cd5a66e4`. No published package,
verification rule or solver option changed. The [inventory](implementation-073-075-certificate-retention.json)
covers the 23 checked-in run dumps under packages and examples. It excludes
test fixtures, tools and temporary reconstructions. These are histories,
including earlier attempts. Counts do not establish current verification.

| Selection | Dumps | Distinct runs | With proof | VERIFIED without proof | ASSUMED | UNKNOWN | PROVED_UNDER_ASSUMPTION |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Unified | 6 | 2,484 | 77 | 2,283 | 4 | 0 | 120 |
| Retained labels | 17 | 2,067 | 2 | 1,279 | 567 | 177 | 42 |

The independent reader decodes field 8 of each protobuf run, checks the
logical row digest against its frame, compares available JSON mirrors and
resolves the exact obligation. It lists version hashes, run IDs, context
and toolchain digests, proof keys, complete payload digests and size
histograms. Each of the five stored native formats starts with a 64-byte
key. This convention does not apply to raw Alethe.

* Unified framing has 2 Boolean, 31 valuation and 24 fragment certificates.
  One valuation key occurs six times.
* Linux framing stdlib has 16 fragment and 3 decimal certificates. One
  fragment key occurs seven times.
* The bootstrap Rust compiler has one frame-offset certificate. The
  retained stdlib label has two Boolean certificates. All other dumps
  have zero.
* 79 complete payloads occupy 27,744 bytes before framing, from 65 to
  9,842 bytes. There are 68 distinct payloads and 68 format/key pairs.
  Repeated keys do not authorize collapsing runs or changing callers.

## Producer and writer audit

[ADR-069](../adr/069-package-verification-run-history.md) uses **1–9,999
bytes**, decimal, before Base64. A 10,000-byte payload is already outside
the default inline range. The local constructor and run writer enforce
that boundary. Import accepts well-formed larger evidence within ordinary
package limits. A missing field alone cannot distinguish an old run, a
verdict-only backend, an unsupported formula or a checked oversized proof.

| Route | What reaches a local run |
| --- | --- |
| Boolean enumeration | The typed wire and language registry key plus every checked valuation. The local file is checked again before reuse. |
| Sequence valuation and fragments | The exact current body equation, complete trace and checker for its format. Composed provider checks still require their live premises. Embedded dependency checks do not own a publication. |
| Frame offsets | The checked framing layout witness and selected helper context. |
| U64 decimal | Three role-specific equations gated by the unified owner, exact record, layout and signature. |
| Alethe | A complete cvc5 QF_LIA proof checked by Carcara for the current eligible state construction. The function-owned proof survives commit and re-import. The static case below has no function subject. |

The shared projection in `verification_runs.rs` associates evidence with a
local subject, current obligation and context. Lookup reconstructs that
row and reruns the applicable checker. A changed premise, unknown format,
unsupported formula or untrusted imported status cannot replace it. A
Boogie result or ordinary Z3 verdict alone supplies no certificate.
No eligible owner-bound checked payload was observed missing from export.

## Isolated label experiment

The maintained comparison input was stdlib 0.9.42 with its selected
builtin, syscalls and darwin_io data dependencies. No Darwin execution.
Its original 103 runs include two Boolean certificates. An isolated
version edit to 0.9.42-retention preserved all 53 function rows. The
existing snapshot stayed unchanged across commit and restart. The new
selection produced 272 runs with 17 checked witnesses totaling 3,445
bytes (2 Boolean, 3 valuation, 12 fragment). It has its own history.
Reopening that exact publication in an empty store reproduced every row.

| Ordinary HTTP MCP operation, per store | Direct Z3 | Distinct wires | Boogie batches | Generated | Replayed |
| --- | ---: | ---: | ---: | ---: | ---: |
| New selection, cold verification | 23 | 21 | 1 | 17 | 0 |
| Same selection, warm / commit / reopen after restart, each | 0 | 0 | 0 | 0 | 17 |
| Clean import, cold verification | 6 | 4 | 1 | 0 | 17 |
| Three damaged rows, cold verification | 9 | 7 | 1 | 3 | 14 |
| Either import, warm / restart, each | 0 | 0 | 0 | 0 | 17 |

Both File and SQLite avoided exactly 17 direct checks on clean import.
The remaining checks are two first_observation bodies, one
joins_byte_sequences body and three roles of the same decimal equation.
The labeled profile fails the unified decimal eligibility gate even
though its arithmetic matches. No proof was copied across that boundary.

The controls regenerate valid frames, indexes and snapshot metadata,
then round-trip the modified tables through the SPG reader and writer.
The re-exported run dump is byte-identical. Damaging a trace after its
key, substituting a different query's valid witness and supplying a
12,288-byte opaque third-party payload each restored one exact Z3 query.
The observed key prefixes in that order were d3325217, 13051dc7, 35366bcc
on File and abad8e8a, a26d5dfe, 19b0cbe7 on SQLite. Selection uses the
first fragment run IDs, which can differ between publications. Original
imported rows survived fallback and restart unchanged.

## Unrepresented static subject

On both stores cvc5 1.4.2 and Carcara 1.1.0 produced and checked a
303-byte proof for statics.counter, component 2, revision
`f5b83bddc051720407df5f6dbacebf4ed86a586549f2513c219050bed9507e7a`,
query `e3f43b2fd9a78a0639d94f23edde8b180629dd26c85663c5fb4c8b6e313662df`.
Local replay succeeded and corrupt cache bytes triggered fresh checking.
The proof has no implementation hash. The adopted obligation graph
requires a functions-table caller. Consequently this proof stays in
the local checked cache. Export would need an adopted static subject
and revision identity in the obligation schema. The regression checks
that publication never attaches it to the unrelated value function.

## Reproduction

Use the conformance server and its matching debug dependencies, Z3,
Boogie and the pinned certificate tools. Run from the repository root.
Use fresh directories for the two HTTP runs.

```sh
tests=draft/build/server/tests
deps=draft/build/server/target/debug/deps
server=draft/build/server/target/debug/llmlang-server
work=$(mktemp -d)
python3 -B "$tests/certificate_inventory.py" > "$work/inventory.json"
cmp "$work/inventory.json" draft/reports/implementation-073-075-certificate-retention.json
rustc --edition=2021 "$tests/fixtures/retention_controls.rs" -L dependency="$deps" \
  --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" \
  --extern serde_json="$(ls -t "$deps"/libserde_json-*.rlib | head -1)" -o "$work/mutate"
for store in file sqlite
do
  python3 -B "$tests/retention_target.py" "$server" "$work/mutate" "$store" "$work/$store"
done
python3 -B "$tests/verification_certificate_target.py" "$server"
python3 -B "$tests/unified_static_contract_e2e.py" "$server" --certificates
```
