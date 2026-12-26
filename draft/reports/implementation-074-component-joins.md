# U147 conditional component construction

Parent `04b942c1f1f95f25dda34675f462a29b90e5024f`. This extends the
[flat mixed record projection](implementation-074-signed-record-values.md)
with one guarded form of complete parent or embedded record construction
under unified conformance. The edition remains 2.5.8.1.1.

## Representation and proof

The named parent reader retains the ordered declaration pins, root type
hash, scalar parameter types, numbered operand slots, comparisons, branch
order and nested literals. Both arms of a choice must have identical
record shapes. Each must explicitly initialize every component in
declaration order. The replay reader reconstructs and validates the
same body without an AST cache. Existing unconditional, fallible and
factory forms retain their original encodings.

For each occurrence, the constructor checks the declaration, selected
Linux x86-64 layout, physical nested layout pin, field name, scalar type,
host byte order and copy policy. Each branch is checked even if its guard
is unsatisfiable. The proof planner joins the two field maps only after
comparing their complete per-path premises, including path, rules, type,
contract and layout. The same guard selects each field in the child's
state and each corresponding field in its containing state. The planner
does this recursively, so an outer guard also controls each inner choice.
The formula binds the implementation, component and root layout identities
and component path. No other component's guarantee is assumed.

The source subset has only total scalar reads, checked literal magnitudes,
comparisons and complete literals. There are no intermediate assignments
or expression statements that can hide a failed construction. The existing
native emitter receives the checked named block and the exact layout set.
It retains the conditional expression so only the selected arm executes.
The state solver uses integer or Boolean conditional terms over bounded
arguments. Its counterexample includes the failing component values and
the input assignment.

## Reproduction and exact evidence

From `draft/build/server`, build with
`CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --features unified-conformance --bin llmlang-server`.
Run `python3 -B tests/unified_component_joins_e2e.py target/debug/llmlang-server`.
The File and SQLite sessions independently published the same disposable
joins package with VersionHash
`e17179e0036add84252f59f81f53aedb0d722922051f1fb59012395a45b4ea36`.

| Selection | Digest |
|---|---|
| holder | `dc08b9132cb95c484113c7a12ad933e1f3d8914f0548f6bd7378711a8af2de23` |
| holderlayout | `4591a2f38ad60fa7d39c3a319c7ad8dbd4df3d21c32b9bbace7b29d9c9ea912e` |
| holderrules | `833b2908546ad96f6bf4dc6c599e0bd5969a77505b9474d13c96b9f1b5cddc31` |
| holdertype | `4bc71f9a237b0849afa55282491e71e5080a063d93a7f61eaef7356941dffaaf` |
| pair | `d3773d683d45de3aadc321271a4efd864e2d3e0ee0228aeec6f01d422a75cc41` |
| pairlayout | `afbd43bb82d552e477c262be6cfbc60be0fe6aa86b647a34c3ed1f0d8d6b3b8f` |
| pairrules | `e2ba887cd811f765c612c6d6bb041a0cc7a77985801435d5ffbb996849d88a6e` |
| pairtype | `7a7d31e2161154448bd98d8797a7229602ed87ab27b2ac1a4ba31379abb3a713` |
| part | `0352a52fe5b755a485074f039616baa555ef9e27b88d7dff8a7cb95b88a627fa` |
| partlayout | `29afeb27786501716984e11467ae6440359f42cec1e6599d465409a9d55c089c` |
| partrules | `9f82116558e001db6131c833632ca91c38e55a48e1908f1fa3510d4801673234` |
| parttype | `2bf5ca937c137982a3b7342aaded14bf011407126d5e6ae9feb6f058e399c1c1` |
| plain | `64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509` |
| whole | `36b9d1bf5d537434e28bd4c03a9699dfa4a17e21033be2b184b69215ce1e1d51` |
| members | `9b9918370f27a0e3cc326f00b287fb22f219cb132774f292517be2772c10f680` |
| edge | `1571bb103bf70ae5582da527f0694201c42f89f3d3df076b549f4571a6ca7e76` |
| wrap | `2d73b9e9cb2874d36fb786ef86db8baf8dc9a74d7bb1d723d8c56d3991ff7e46` |

Three exports return a Pair with two parent occurrences and an embedded
occurrence of the same Part declaration. The fourth returns a Holder
with an embedded Pair and no direct parent. Each verification produced
29 verified invariant checks, seven for each Pair and eight for the Holder.
The root reads left.amount. Each Part separately checks nonnegative amount
and ready at its declared boundaries. For example the right initializer
uses x only when x is nonnegative. The other arm supplies zero. Reversing
that guard produces a negative witness only at right. Separate mutations
fail only the root bound or the embedded ready rule. Each invalid
workspace failed verification and commit.

Each store checked four named reauthorings, independently recomputed
target-scoped ImplHash and BodyHash, checked all direct signature,
declaration, root type and provided-contract edges, and compared repeated
proof reports. Twelve invalid edits preserved the workspace revision,
two forbidden-copy cases failed, and a guard mutation changed identity.
Clean opposite-store Git imports began unchecked. Reopening preserved
the rows and ordinary verification succeeded. The signed-record and
parent regression suites also passed, including missing, ambiguous and
stale layout controls. Six focused library tests passed with
`CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --lib -- named_function_text::parent_record`
in draft/build/library. They include canonical byte replay, parameter
renaming and forged slot, shape, revision and scope mutations.

The Linux O0/O3 witness used 12 values per signed input, including I64
minimum and maximum, and both flags. Four exports over 288 inputs each
at both levels and stores yielded 4,608 unchecked native comparisons.
The public function contract is empty. The verified statements concern
the declared invariants, not all behavior of the independent Rust oracle.

## Limits

This path requires a contracted root, copyable fixed scalar components
and an empty function contract. Guards are Boolean parameter reads,
equal-type parameter comparisons or I64 parameter comparisons with an
I64 literal. Record choices can occur at the return or in a parent or
embedded record field. Arbitrary scalar expressions, aliases, mutable or
owned inputs, calls, cleanup, statement arms, signed arithmetic, signed
record_result, suspension and loop changes are excluded. There was no
shared catalog change, native Darwin execution or final matrix run.
