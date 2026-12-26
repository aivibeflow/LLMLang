# U147 finite scalar iteration and control flow

Extends [the initial counted projection](implementation-074-counted-scalars.md)
at `7a89e4f19c9a909c64bb6215e865c46b8f9ad9a4`. The edition remains
2.5.8.1.1 on the unified-conformance route. Neither the wire encoding
nor the ordinary release gate changes.

## Source and projection

The existing For node evaluates its iterator once, binds or discards each
element in order and exhausts at its end. The scalar route admits fixed
local scalar arrays and initialized array expressions, including repeated
scalar literals. Both the source reader and the independent named reader
retain the traversal and its pattern. Array literals share the existing
element, width and extent checks. An inline array is initialized in full
before the first iteration even for a wildcard or immediate break.
Iteration reads fixed scalar elements by value. Writing the traversed
array inside its body or writing the element binding is refused.
No allocation primitive, iterator provider or implicit borrow is added.

Three structural corrections are relevant to nested loops. A pattern
gets its own scope so an outer local with the same name survives. A
wildcard gets the same loop depth as a binding. Counter and endpoint
write checks now descend through For and Loop bodies as well as While.

The counted route accepts strict and inclusive comparisons with an
initialized counter, a literal or immutable literal local endpoint, or
the length of a known fixed array. Only let initializers may intervene
between the counter definition and the loop. In a conjunction the first
comparison must force exhaustion before any later operand is evaluated.
A false guard disables subsequent tests. Checked overflow at an inclusive
maximum remains observable. The upper bound is end minus start plus one
for an inclusive endpoint, clamped below by zero. For zero trips a single
false guarded copy retains all syntactic dependencies. No dynamic
termination argument is inferred.

The typed validator independently re-derives the unit increment and
rejects other writes. The common proof and native expansion uses separate
loop and iteration flags so exits under nested if/else branches skip the
correct suffix. A continue in a counted loop must follow its increment.
A nested traversal gets fresh flags. Returns and failures exit immediately.
The projection admits at most 256 possible iterations per loop, 2,048
visited statements across expansion and twelve nested guarded suffixes.
These implementation budgets supersede the initial counted limits.

## Ordinary MCP evidence

File and SQLite produced identical selections. The new tests verified,
committed and independently Git-restored the following disposable packages.
Clean imports started unchecked. Verification preceded Linux x86-64
O0 and O3 execution.

| Package | VersionHash |
|---|---|
| iteration | `59314e2b8e943162bb1e6cf75c202ff186a06853fa174983a58593b100047b01` |
| stdlib (isolated test provider) | `b2480c22dc3313a7fbaaa37c775ab0d6f7f674e363209b4308b775a3e3e0c240` |
| consumer | `580bd0c41d4d435103cc542236a279bd8da40f776e870b99a9b4d4f6fc95cb3d` |

Eight scalar exports plus the qualified consumer gave 9,216 unchecked
native comparisons across both stores, both levels and all 256 byte
inputs. The eight bodies were reauthored from canonical text. Independent
AST and implementation hash checks, a local rename, element permutation,
direct pins including a zero-trip call and the imported reference were
checked. The consumer has one source site across 14 target checks despite
two runtime iterations. Only Linux x86-64 ran natively.

Per store, twelve local and two imported edits were refused. Four further
cases produced confirmed source counterexamples and refused commits.
They exercise division by zero in a later initializer before an immediate
break, inclusive overflow, a false postcondition after a break and a
second-iteration array bounds failure. The previous counted suite retained
its exact package version and the array-update regression passed.
Sixteen focused library tests passed.

## Reproduction

```sh
(cd draft/build/library && CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --lib -- for_traversal loop_)
cd draft/build/server
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --features unified-conformance --bin llmlang-server
for suite in static_iteration iteration_import counted_scalars array_updates
do
    python3 -B "tests/unified_${suite}_e2e.py" target/debug/llmlang-server
done
```

General dynamic bounds still need checked progress, invariant preservation
and exit consequences. General cursor protocols, owners, borrowed sequence
iteration, range constructors, unconditional loops, midpoint and non-unit
measures, arbitrary effectful calls and suspension remain outside ordinary
scalar projection. Specialized routes retain their own checks. This evidence
does not certify native compilation or the full language edition.
