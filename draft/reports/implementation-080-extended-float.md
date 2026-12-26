# Selected FP8 and extended numeric callers

Base `3e9d5d3ff04d57efaf8f3762539f5fcad56cf6d9`. The [machine record](implementation-080-extended-float.json)
includes the selected public and provided hashes, prior UNKNOWN body IDs,
fresh isolated obligations and the incomplete grouped checks. All changes
here are local authoring, projection and tests. The package and its
published evidence remain unchanged.

## Which rows were missing?

The 694-row [historical snapshot](../build/server/tests/fixtures/package_equivalence_snapshot.json)
classifies representations. It includes 134 libm source identities.
The [maintained mapping](implementation-080-composed.json) selects 121
roles, excluding 13 hardware implementations. The old U128 odd and
even band bodies and their caller still fail the historical replay
(131/134). Their [limb replacements](implementation-073-075-libm-lanes-and-limbs.md)
have distinct implementation hashes. Neither the hardware decisions nor
the U128 restriction is needed for the new callers.

The Linux core publication
`a8d5a70d86c5d6d0570a61fd490a5e162ecbf9cfc1adb94796917dffa4313a27`
has 113 selected implementations and eight internal helpers. There are
132 portable bindings and 11 target-specific bindings. Latest history
status is VERIFIED for all 388 obligations (132 body, 143 public
refinement and 113 compatibility). Of 1,519 historical rows, 375
UNKNOWN entries touched 189 distinct obligations (16 body, 60 public
refinement and 113 compatibility). These observations do not authenticate
a new proof. The earlier [incomplete full-package runs](implementation-073-075-maintained-cache.md#paired-libm-checkpoint)
remain UNKNOWN.

Eight of the sixteen formerly inconclusive bodies are the two FP8
formats' ceiling, floor, truncation and ties-even implementations.
The new groups exercise all eight and their F64 ties-even dependency.
The other seven are F16 ceiling, floor, truncation and ties-even,
F32 ties-even and the F64 and F80 roots. Their independent earlier
checks are documented in [portable calls](implementation-080-portable-float-calls.md),
[modular root](implementation-080-modular-sqrt.md) and the limb report.
No claim about the whole-package deadline follows from those checks.

## Named typed source

Before the change, ordinary MCP apply on the current imported catalog
refused `sqrt_e4m3fn`, `from_f64_e5m2`, `to_bits_e4m3fn`, `ceil_e5m2`
and `ceil_f80` with “unsupported named floating source”. The projection
table only covered 58 smaller-width roles. The proof reader already had
the underlying exact operations. The shared projection now pins 26 FP8
and 20 extended spellings in addition to those 58. Applying all 104
to the real publication in separate alias layers admitted 76, 26 and
two names on both stores. This step establishes admission only.

For each new role the positive test authors the provider closure from
the maintained plan and checks the actual implementation hash. The
wrapper promises the provided contract, calls the public interface,
and retains its own body, public refinement and compatibility edge.
Of the 46 new spellings, 26 have matching provided and public guarantees.
The 20 with empty public guarantees still require expansion. The
verifier still needs provider evidence and the exact selected public
relation before a summary is applicable.

## Fresh checks

Each table row is an independent workspace on File and SQLite. Both
stores produced identical cold proof rows and committed version and
obligation hashes per row. Each successful commit and reopened
verification started zero additional direct checks. A Linux x86-64
build also succeeded for each group. The builds are marked unchecked
and provide no solver evidence.

| Named calls | Names | Verified rows per store | Direct starts per store |
|---|---:|---:|---:|
| FP8 square roots | 2 | 10 | 26 |
| FP8 bit casts, absolute value and copy sign | 8 | 48 | 128 |
| FP8 and F32/F64 conversions | 8 | 44 | 128 |
| FP8 ceiling | 2 | 31 | 84 |
| FP8 floor | 2 | 31 | 84 |
| FP8 truncation | 2 | 29 | 76 |
| FP8 ties-even | 2 | 36 | 261 |
| Floating inputs widened to F80 | 5 | 35 | 92 |
| F80 narrowed to floating results | 5 | 25 | 90 |
| F80 sign and rounding | 5 | 26 | 149 |
| F80 sign and rounding aliases | 5 | 26 | 149 |
| Integer inputs widened to F80 | 8 | 47 | 127 |

The 12 scoped groups cover 54 names on 49 distinct provider pins,
58 selected or internal implementations including dependencies, and
1,394 direct starts per store. The 388 checks include repeats and
correspond to **378 distinct isolated obligation IDs**. The equal
count of 388 on the full publication is coincidental. Only 69 IDs,
all compatibility checks, also occur in the full publication with
identical obligation records. The other 319 full-package IDs (132
body, 143 public refinement and 44 compatibility) are listed under
`active_obligations_outside_groups`. They received no new matching
evidence here. No proof was copied across contexts.

The six-caller combined FP8 ceiling/floor/truncation scope was
deadline-sensitive. On the initial FP8 build, both stores completed
69 checks with 192 starts each. On the extended build during competing
runs, File finished 27/69 in 30.727 s and SQLite 26/69 in 30.462 s.
Both stopped with 81 starts. The incomplete rows include the F64 floor
body on both stores and ceiling on SQLite. Later calls and refinements
also waited on the shared deadline. The machine record retains every
inconclusive row. The table uses independent per-operation workspaces
on the extended build. Their success does not change either UNKNOWN
response or the deadline.

## Integer widening

The ordinary named reader missed the existing `f80_from_integer`
projection. It now shares the AST spelling classifier for eight signed
and unsigned input types, retaining the declared width. The server
checks a [separate set of pins](../src/server/f80_widening_pins.json)
through the same catalog check as the other F80 conversions. Each
selected provider must have the exact provided/public contract, no
target override and a resolvable body. The emitted AST and exact
compatibility edge are checked separately for every wrapper. The
existing 18 truncation and integer-result spellings are unchanged.

After reopening, stale implementation expectations failed without
a revision change. Tests also refused target overrides, replacement
bindings, a mismatched direct requirement, wrong arity, and signed
or narrower operands at a U64 call. Five incorrect postconditions
gave concrete models and blocked commit on both stores.

| Probe | Input bits | Observed result bits in rejected model |
|---|---|---|
| E4M3FN root of negative zero claimed positive zero | 80 | 80 |
| E5M2 negative NaN root claimed unchanged | ff | 7e |
| E4M3FN root with negated operand claimed positive one | 38 | 7f |
| F64 widening of negated one claimed positive exponent/sign | 3ff0000000000000 | bfff8000000000000000 |
| U64 maximum claimed to lose its low bit | ffffffffffffffff | 403effffffffffffffff |

The final named inventory has 104 exact references, 26 dedicated
conversion spellings including the two truncation aliases, 11
platform bindings, and two remaining portable names outside these
routes. **sqrt_f80 and sqrtl** select the same limb-based provider
`2dc8e188e8b3c10a4e00f626dc74197230518c06200a76e8f5db998aacf36408`.
The expensive provider proof and implication from six public rules to
98 provided clauses need separate coverage for a strong forwarder.
No new F80 root caller or scheduling experiment was introduced.
This is an implementation and proof-cost gap. The retired U128
arithmetic and excluded hardware would require separate decisions.

## Reproduction

Use a locked unified-conformance release server and Z3 4.13.3. Run
the following with the repository test and bootstrap modules on the
Python path, SERVER pointing at the binary and OUT a fresh directory.

```sh
for store in file sqlite
do
  python -B tools/bootstrap/check_portable_float_calls.py \
    "$SERVER" "$OUT/$store-catalog" "$store" catalog
  for group in root words convert ceil floor trunc ties widen narrow extended aliases integers
  do
    python -B tools/bootstrap/check_extended_float_calls.py \
      "$SERVER" "$OUT/$store-$group" "$store" "$group"
  done
done
```

The extended groups used the exact-reference implementation at
`4f8fe699ab5cfbd988c824c70a03d03f0d1f8d69` with the narrower rounding
groups and control assertions added. The integer group and final
catalog inspection used the subsequent widening build. No broad
119-case driver, hardware replay or global mixed proof was run.

The library test filters `named_function_text::floating::tests::` and
`f80` passed five tests each, with ignored tests included. The unified
coverage check passed with 679 equivalent, 10 declarations and five
existing bootstrap framing gaps. The independently imported File and
SQLite inventories were byte-identical.
