# Rechecking signed child invariants and closed result equations

The [two selected constructors](static-typed-paths.md) now export eight
independently checkable function witnesses. The [query and proof
digests](static-typed-replay.json) extend the original evidence. Removing
the child and equation sections reproduces the original data exactly,
including both VersionHashes and the declaration revisions. No product
row changed. No static proof subject was added.

## What each witness proves

* For each child the fresh QF_LIA query fixes one integer x to n and
  negates x >= k. For n >= k the inequality x >= n from the equality
  contradicts x < k. Unit coefficients eliminate x. The local producer
  emits the Alethe clause and resolution steps for this exact shape.
  Carcara must validate them against the entire query. The configured
  cvc5 executable digest remains visible in tool metadata. It produced
  the root proofs. The child proofs use the local producer because the
  configured cvc5 output for negative constants did not pass checking.
  The symbol binds the constructor, root, child, layouts, contracts
  and occurrence path. The left and right wires have 320 and 316 bytes.
  Their proofs have 460 and 452 bytes. The 493-byte root wire and its
  307-byte proof remain unchanged.
* Each 645-byte typed body equation defines both actual and expected
  leaves and negates the entire conjunction of signed width and equality
  conditions. Only a selected nullary initializer with the exact provided
  contract and signature can use this route. The key covers the language
  and component registry, full job with typed path premises, exact script
  and negated guarantee. The existing valuation checker receives no
  substitutions from the proof. In declaration order, every definition
  reduces to a ground integer from constants and previously checked
  terms. Checked integer operations preserve the mathematical result
  or decline the proof. Boolean operations and comparisons reduce the
  sole assertion to a constant. With zero free atoms there is exactly
  one valuation. The 67-byte payload selects the exact key, assertion
  and false node. Replay reconstructs and checks all three. The MCP
  test independently reconstructs the original context and asks Z3
  to check the equation and a satisfiable wrong-sibling substitution.
* The parser accepts at most 16 KiB of query, 96 closed integer
  definitions, 8192 distinct nodes and 65536 units of term construction
  work. Unsupported terms, arithmetic beyond the checker range and
  unproved claims stay on the solver path. These limits apply to
  this proof strategy. The package reader still accepts valid external
  certificates above the local storage threshold.

History lookup checks current selected obligations. After an edit a
local witness can still prove an unchanged wire by fresh checking even
when its former publication run no longer matches. The server reproduces
the annotated typed result from the current job before accepting it.
Construction checks, body equations, type validation, finite evaluation
and installation retain separate responsibilities.

## File and SQLite measurements

Each row describes one ordinary MCP request per store. The two stores
agreed. No measured verification or commit started a Boogie batch.
Counts exclude the independent query checks in the test process.

| Request | Direct Z3 checks | Generated | Rechecked | Local verdict hits |
| --- | ---: | ---: | ---: | ---: |
| Verify first constructor | 9 | 4 | 0 | 0 |
| Warm first or its commit | 0 | 0 | 4 | 5 |
| Change one slot to the second constructor | 4 | 4 | 4 | 5 |
| Warm second selection or its commit | 0 | 0 | 8 | 5 |
| First verify after clean Git import | 5 | 0 | 8 | 0 |
| Restart and verify | 0 | 0 | 8 | 5 |
| Exchange equation witnesses across providers | 7 | 2 | 6 | 0 |
| Exchange a construction and an equation witness | 7 | 2 | 6 | 0 |
| Truncate all eight witnesses | 13 | 8 | 0 | 0 |
| Prefix each of six Alethe proofs with 12 KiB of whitespace | 5 | 0 | 8 | 0 |
| Change child minimum from -20 to -19 in a separate draft | 7 | 4 | 0 | 2 |
| Tighten to -1 with left value -2, without selecting the invalid slot | 7 | 2 | 0 | 2 |

Cold verification previously required eleven direct checks and restart
required four. Five cold checks outside this certificate set still use
Z3. On restart those five use the ordinary local verdict cache. Changing
the child minimum produced disjoint witness keys. Tightening it rejected
the left child. Only unaffected verdicts were reusable. Verification
after corruption regenerated the exact original witnesses.

Both Git publications were recovered in clean stores with full table
comparison. Import does not expose verification counters. A separate
Linux execve trace around the clean current import observed no external
solver or checker starts. Package rechecks above belong to the following
verify request. Flat signed, nested arithmetic and recovered Linux x86-64
builds exited with status 9 per store. These are unchecked execution
observations. Startup behavior and target support are unchanged.

## Reproduction

Follow [the pinned setup](static-initializer-calls.md#reproduction)
through compiling the matching damage fixture. Put Z3 on PATH.

```sh
python3 -B "$tests/static_typed_paths.py" "$debug/llmlang-server" "$work/damage" >"$work/replay.json"
cmp "$work/replay.json" draft/reports/static-typed-replay.json
cargo test --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- closed_component_lower closed_result_rechecks sequence_certificates::tests proof_certificates::tests result_receipts_bind decimal_equations_need --test-threads=1
```
