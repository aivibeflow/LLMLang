# Static constructors with closed scalar helper calls

This extends [closed unsigned results](static-result-calls.md) at
`db9e26bac4393da7040d2d1a38e7290468805378`. The
[identities and certificate measurements](static-helper-calls.json) are
from ordinary temporary MCP packages. Product packages are unchanged.

## Proof boundary

The nullary constructor remains local to Linux x86-64. Its flat unsigned
result has one unconditional exact `record_result` guarantee. Each direct
helper is a local portable ordinary scalar function. A platform-dependent
function requires a binding and is ineligible for this direct call.

The helper takes one `x: U8`, returns U8, and its entire typed body is a
return of checked addition of binding zero and a U8 constant D. Require
the identical provided and required contract with exactly `x <= K` and
`result == x + D`. K and D are decimal U8 literals. Check K + D fits
before using any actual argument. For every admissible x, zero is a lower
bound and K + D is an upper bound on x + D. The ordinary scalar verifier
independently proves helper conformance and refinement.

Every helper is a leaf in the function call graph. Nested argument
expressions are strict finite subtrees. Check intermediate widths and
each closed argument in postorder. One call compatibility obligation per
distinct pin pair includes a check of all its argument occurrences.
For result verification and native lowering, substitute the argument once
into the verified addition. Match the exact sites in the named syntax
against the typed projection. The stored AST and regenerated text retain
the calls. The graph and server resolve both original pins. The structure
invariant uses the computed values. The build materializes those values
before installing any slot. This proof uses no observation of live storage.

## Measured checks

The first helper adds 1 under a limit of 41. Its three arguments are
40, 41 and 4. The second adds 2 under a limit of 40 with arguments
38, 40 and 3. Both produce (42, 5). Changing the helper, contract and
arguments changes the constructor and declaration revision even though
the field values, result guarantee, type and invariant agree. A second
slot retains the original constructor. Each export was checked for
function-owned body, construction and call compatibility history.

| Request per store | Direct Z3 | Boogie batches | Certificates generated | Rechecked |
| --- | ---: | ---: | ---: | ---: |
| First constructor | 4 | 1 | 1 | 0 |
| Warm | 0 | 0 | 0 | 1 |
| Replace one slot | 3 | 1 | 1 | 1 |
| First verification after fresh Git import | 5 | 1 | 0 | 2 |
| Warm and restart, each | 0 | 0 | 0 | 2 |
| Exchange the two witnesses | 7 | 1 | 2 | 0 |

File and SQLite produced the same projections and counts. Each 304-byte
Alethe witness covers the construction invariant. Carcara rechecked each
independently rebuilt 491-byte query. The five direct cold checks cover
type compatibility, two result guarantees and two precondition conjunctions.
The scalar batch remains necessary. Swapping payloads while retaining
the original obligations started exactly two additional checks.

The negative driver exercises 16 rejected constructor submissions per
store, including a valid inner call whose result exceeds the outer bound,
a failing last occurrence, stale or substituted pins, platform and
signature mismatches, a helper that can overflow outside the actual
arguments and an incorrect body. An invalid workspace also failed
verification and commit. Helpers containing calls, loops, mutable reads,
allocation, foreign work, resources or cleanup are outside the exact
body grammar. No general termination or effect rule is added.

The restored Linux executables exited with code 9. The separate
`native_static_checked_helper_matches_checked_projection` test generated
the startup plan for two nested helper uses around a checked product.
A probe at the first hook read 42 on File and SQLite at O0 and O3.
These four observations exercise installation and do not replace the
proof. The prior closed arithmetic report reproduced byte for byte.

Use the [same tools and damage fixture](static-initializer-calls.md#reproduction)
rebuilt against the current library. Then run

```sh
python3 -B "$tests/static_helper_e2e.py" "$debug/llmlang-server" --damage "$work/damage" >"$work/result.json"
cmp "$work/result.json" draft/reports/static-helper-calls.json
```
