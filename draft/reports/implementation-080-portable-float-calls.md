# Exact portable libm calls in ordinary numeric bodies

Starting at `97a5511af27d016d4609e88e09c26a04952a9522`, a fresh File
import of linux-core libm
`a8d5a70d86c5d6d0570a61fd490a5e162ecbf9cfc1adb94796917dffa4313a27`
succeeded. Applying a function with signature `(value: F32) -> F32`,
the public contract of `libm.abs_f32` and body `{ libm::abs_f32(value) }`
failed with `ValidationFailed` and `unsupported named floating source`.
The archive reauthoring harness already rewrote names into direct calls.
That bypassed the ordinary named-source gap in this particular test.

## Historical denominator and current selection

The three historical refusals reproduce on File and SQLite before and
after the change. [The existing limb implementation](implementation-073-075-libm-lanes-and-limbs.md)
preserves square-root functionality under different identities.

| Historical implementation | Reason | Maintained replacement |
| --- | --- | --- |
| `46487e6708ebf6fc11a153930c90a8546567a9a46efa7eae58eaed50bdfc85de` | Odd band uses U128 arithmetic | `1b2303796d893b78a3f0fad401bab562bf7294fbcbe914d56c7ad5602288e7f2` |
| `e9a75b321f93e7be6230a213eed018d64a3e1cde6fa55a1a32cd720d2eac4a26` | Even band uses U128 arithmetic | `d00916d62dee1cc5fd1a8c2c757e56f113aeb151a0401abce70e7aff9f0b1605` |
| `fa63d5a6d86aa364261c2cc0c272322ffcb0219d0046211f5d234cde1b401e67` | Unavailable exact F80 callees | `2dc8e188e8b3c10a4e00f626dc74197230518c06200a76e8f5db998aacf36408` |

Historical coverage stays **131/134**. Recovering those exact bodies would
require an arithmetic decision for [bit-only U128](../adr/implementation-073-075-ast.md)
and matching proof and backend semantics. The maintained portable plan
excludes 13 hardware implementations and includes the three replacements.
It stores 121 implementations and binds 113 distinct implementations through
143 rows. No archive, public contract, target capability or hardware
assumption changed here.

## Named selection

The [reviewed table](../src/library/named_function_text/portable_float_pins.json)
contains the implementation and required public contract for each current
local libm name whose signature uses F16, F32 or F64 and excludes FP8 and
F80. The harness regenerates the mapping from the exact imported version.
The 58 names designate 35 implementations, of which 27 have a private
contract different from the public requirement.

Both frontend readers project the named call to the existing typed exact
call with its ordered arguments. The stored source retains the spelling.
The live portable catalog must resolve it uniquely to the pinned
implementation and public requirement. The ordinary prover and native
emitter still consume that selection. Explicit `call` syntax retains its
provided-contract check. The existing verifier checks the selected
implementation and its public refinement. This scope does not add a
general cross-package float resolver or a new summary rule.

## File and SQLite evidence

The [driver](../../tools/bootstrap/check_portable_float_calls.py) admitted
58/58 names on each imported maintained publication in disposable changesets
of 35, 21 and two calls, separating equivalent aliases. There was no full
archive verification. For proof tests the driver separately reauthors
exact maintained provider closures, checks each selected hash, and adds
one forwarding caller per implementation. Each caller requests the body's
actual provided guarantees and its compatibility edge must retain the
provider interface's public requirement.

| Group | Named callers | Floating checks per store |
| --- | ---: | ---: |
| bits, absolute value, copy sign and classification | 10 | 70 |
| words, reinterpretation both ways | 6 | 30 |
| half, F16 conversions with F32 and F64 | 4 | 22 |
| round16 | 4 | 56 |
| round32 | 4 | 32 |
| round_basic64, truncation, floor and ceiling | 3 | 21 |
| sqrt16 | 1 | 5 |
| sqrt32 | 1 | 5 |
| sqrt64 | 1 | 16 |
| round_ties64 | 1 | 16 |
| **Completed** | **35** | **273** |

All ten groups verified, committed, built and verified after daemon
restart on each store. Totals count the first completed caller workspace
checks, including repeated providers across groups. They exclude preflights,
restart, negative cases and incomplete arms. They are not solver-start
counts. The [paired record](implementation-080-portable-float-calls.json)
includes the tested server digest, caller identities, source digests and
versions. Build inputs and exports matched across stores. The builds retain
status `unchecked`.

The native tests use bit masks for sign and classification and compare
each bit-cast direction separately. For F16 they cover every encoding.
The conversion oracle constructs consecutive finite values in units of
2^-24, extending one step to 65536 for the overflow tie. For each sign and
each of 31,744 intervals, both source precisions test the exact midpoint
and its two immediate neighbours. This includes F64 neighbours lost through
an intermediate F32 conversion. The integral oracle checks encoded exponents
and discarded bits. The square-root oracle compares an integer square root
and exact remainder to the midpoint, including normalized subnormal inputs.
Wide vectors sample high words and low-bit patterns. Computed wide NaNs
are checked by classification where payloads are unspecified.

After restart both stores rejected an extra target binding, a changed
implementation, the public hash used as a private direct contract, a wrong
width, a missing operand and a misspelled name. The revision stayed fixed.
A false claim that absolute value preserves every bit failed verification
and commit. Four named-float Rust tests and the unified coverage check
passed. The existing F80 conversion regression progressed from 29/119 to
119/119 checked obligations and reported 67,771 native comparisons.

## Limits and adverse results

* The F64 ties-to-even provider is
  `abd7cce15e6f507bca8eabcc6bbbd67972255e29440ed9c06ba9bcac4fc75707`.
  Both combined runs reached 18/32 before the time limit. The focused
  staged variant verified 20/20 provider checks, then reached 27/32
  on both stores. The first pending body was caller
  `58a3b5e06e1ce70273cdb72a12bf4920f2cc9c7fe17fd070cdd5fe45ad76cf24`.
  Its 56-rule guarantee must be established through an empty public
  requirement. The private guarantee is not available as a public summary.
  Keeping that provider but omitting its forwarding caller gave SQLite
  29/29 and File 16/29 before timeout. Removing the unused ties provider
  from the separate three-operation test gave the paired 21/21 above.
  Isolating only the ties call and its five actual providers gave 13/13
  then 16/16 on both stores. The same caller hash and all 56 rules were
  retained. The combined group remains sensitive to the deadline.
* F64 square root selects
  `f90f7f390fcb960b10ace69420f8a072a933a1a6d34b8dd7af6264b966e02a20`.
  File hit the time limit on this body after five of 13 checks in the
  five-provider closure. It did not reach the caller. SQLite verified
  13/13 before adding the caller and 16/16 afterwards. An isolated File
  run without competing groups also verified 13/13 then 16/16 and matched
  the SQLite publication, build inputs, exports and native results.
  This does not establish a unique cause for the timing variation.
* The incomplete attempts are excluded from the totals.
  No extra deadlines, raw saved statuses, hardware substitutions or new
  assumptions were used. The Linux numeric entries in the previous
  [linker report](implementation-080-numeric-repin.md) remain conditional.

## Reproduction

The server was built from the production changes in
`84f0dc516cfa153150775b24c83878961ac2e865`. The following uses the
repository's Linux Rust and solver environment with Z3 4.13.3. Each driver
invocation needs a new directory. Run groups serially. A pending proof
stops the driver. The combined `round64` diagnostic is separate from this
passing recipe and previously exhausted its time budget.

```bash
set -eu
export PYTHONPATH="$PWD/draft/build/server/tests:$PWD/tools/bootstrap:$PWD/tools"
CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=256 \
  CARGO_PROFILE_RELEASE_INCREMENTAL=true cargo build -j4 --locked --release \
  --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
bin=$PWD/draft/build/server/target/release/llmlang-server
root=$(mktemp -d)
for store in file sqlite
do
  for arm in historical catalog bits words half round16 round32 round_basic64 round_ties64 sqrt16 sqrt32 sqrt64
  do
    python3 -B tools/bootstrap/check_portable_float_calls.py "$bin" "$root/$arm-$store" "$store" "$arm"
  done
done
CARGO_PROFILE_TEST_DEBUG=0 cargo test -j2 --locked --manifest-path draft/build/library/Cargo.toml \
  --lib -- named_float_
python3 -B draft/build/server/tests/unified_numeric_e2e.py "$bin"
python3 -B tools/check_unified_coverage.py
```
