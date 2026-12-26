# U147 fixed scalar and array choices

Based on `6bef5e4dc554850410a5887e33c4c568e0394709` with the same
2.5.8.1.1 unified-conformance gate. This extends the ordinary synchronous
reader and named replay using the existing ADR-073 canonical ValueIf
normalization and the [fixed local array rules](implementation-074-array-writes.md).

## Semantics

Both arms must supply one tail expression. A Boolean test selects equal
fixed scalar types or, in a local initializer, fully initialized scalar
arrays of equal element type and extent (1 through 256). An else-if is a
nested choice. The canonical expression text retains the user's names.
The expression adapter tag exists only during conversion. Stored ASTs use
the existing If and matching TempLet ids with the type at each join.

The ordinary reader retains the existing checks against hoisting through
a short-circuit right operand, pending effects, loop tests and element
writes. A local can hold the chosen replacement before the write. The
validated join has exactly one branch-final definition on each path.
In the transient projection for both proof and native emission, a fresh
slot precedes the branch. Its inert seed cannot be read by either
initializer because the validated binding first enters scope at the join.
Only the chosen branch executes its checked expressions. Array elements
are assigned in order to fresh storage. Reads of a joined array into a
local or enclosing choice copy its elements by index. This conversion
applies only to the ids of actual array joins. A failing initializer
exits before any consumer. No new wire version or runtime call is needed.

## Evidence

Build with `CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --features unified-conformance --bin llmlang-server`
in `draft/build/server`. Run `python3 -B tests/unified_fixed_values_e2e.py target/debug/llmlang-server`.
The disposable choices package has VersionHash
`bc3ea2a9eb1896b10bc808d98c1e05804ffb0fbcd2577519c7dc69327f64624d`.

Each File and SQLite author session checks nine public contracts plus
the positive-input identity helper. It recomputes ten BodyHash and
ImplHash pairs, checks the three exact call edges, required contracts,
compatibility obligations and successful runs, then reauthors all nine
printed public bodies. Renaming a local preserves identity. Reversing a
comparison changes it. Thirteen rejected edits preserve the workspace
revision, including stale implementation and contract pins, wrong shapes,
whole-array aliases, unsafe hoisting and an async choice. Five separate
source counterexamples per store exercise division by zero, checked
overflow, a wrong return, index 2 into length 2 and a zero argument to
the positive-only helper.

Both clean opposite-store Git imports start unchecked. After reopening,
the function rows match and ordinary verification succeeds. Linux x86-64
O0 and O3 witnesses compare all 256 byte inputs for each export against
independent Rust expectations, 9,216 comparisons in total. These are
unchecked native observations. Existing fixed-array update and mutable
scalar MCP regressions also passed, along with 12 filtered canonical
temporary tests in the library.

## Limits

This does not admit general aggregate aliases, record or enum choices,
statement-bearing expression arms, ownership transfers, suspension,
dynamic iteration, or new inference from call results. Existing exact
signature and target checks still apply. No catalog or edition change,
native Darwin execution or full release matrix was attempted.
