# Exact parameter modes and concrete specialization visibility

[ADR 054](../adr/054-structure-operations-and-object-behavior.md) and
[plan C04](../../plan-classes.md#c04-use-ordinary-calls-and-add-mcp-parameter-type-discovery)
require a complete one-to-one assignment and the original callable signature.
The existing matcher groups by exact descriptor, consumes explicit outer
modes first, and assigns remaining positions to `any`. Each position has
one mode, so a deficit for an explicit mode cannot be repaired by moving
another explicit selector. Equal arity leaves exactly the wildcard count
after successful constrained assignments. Inner qualifiers and nominal pins
remain part of the descriptor. No matcher or selection change was needed.

## Descriptor rejection

On d5bda5f681895b4112f5a473f99d1990caaaa4ed the ordinary File stdlib
query accepted `Result<>`, `Result<Bool,,I32>`, `Option<U8,U8>` and
`Option<Bool>junk` as empty searches. The signature reader can preserve
a compact descriptor verbatim. Discovery now checks argument boundaries,
nonempty lists and Option/Result arity before matching. Ten malformed
cases including nested object descriptors return `InvalidArguments`.
Valid nested applications with no matching function still return an empty
page. This check assigns no meaning or arity to unknown constructors.
Named selectors still require resolution in the pinned scope.

## Focused ordinary MCP evidence

* `unified_parameter_discovery.py` checks all 16 ordered mode pairs for
  two occurrences of the same Range pin, one named and one exact. The
  oracle tests both assignments against shared/exclusive, value/exclusive
  and exclusive/exclusive signatures. Distinct public bindings for one
  implementation survive alongside reverse-order signatures. Changing
  selector modes invalidates a cursor even with identical results.
  Publication, import, provider repin, stale revision, target, invalid
  type, reversed call and dot-call controls run through MCP.
* `unified_parent_specialization.py` verifies two explicit nominal type
  arguments with one generic forward implementation and two verification
  contexts. Under [ADR 046](../adr/046-generic-user-functions.md) these
  arguments belong to the calls. Discovery exposes both concrete Bool
  callers as local and public rows. It creates no callable record rows or
  generic export. Tables are unchanged and both cold imports reproduce
  the rows. Both successful and early exits run at Linux O0 and O3.
* `unified_multi_enum.py` constructs an ordered call from the returned
  signature with repeated Mode and Bool positions, checks exact slots,
  and refuses a wrong nominal order and a same-type exchange that fails
  the precondition. It runs 54 cases per export at each optimization
  level. `unified_enum_package.py` adds 54 cross-package cases per level.
  Both run on File and SQLite. The legacy `parameter_discovery.py`
  scenario also passed, including its misordered native build refusal.

## Maintained selections

`maintained_parameter_modes.py` reopens the existing ordinary MCP imports
from the [maintained inventory](implementation-054-maintained-search.md).
It checks manifest pins, enumerates raw declarations and target-selected
bindings, and compares complete ordered response objects against independent
permutation enumeration. For groups with a borrow it varies each position
through the four modes while holding the others fixed. Additional probes
cover three equal I64 positions and exclusion of stdlib generic declarations.
Raw package contents are compared again after the searches.

| Selected profile | Root query counts per store |
| --- | --- |
| linux-framing | bootstrap_scalar_stdio 66, bootstrap_spg_framing 100, bootstrap_rust_compiller 97 |
| linux-examples | stdlib 70 |
| linux-syscall-examples | libc 7, syscall_example_ops 4 |
| darwin | darwin_io 10, stdlib 21 |

These are focused unfiltered searches, 375 per store. Darwin is metadata
only. The focused runs reused persisted selections. Reproduce from
`draft/build/server` with a fresh directory by omitting `--reopen`, or
supply the maintained inventory work directory with that flag.

```sh
cargo build --locked --features unified-conformance --bin llmlang-server
server="$PWD/target/debug/llmlang-server"
for test in unified_parameter_discovery unified_parent_specialization unified_multi_enum unified_enum_package
do
    python3 -B "tests/$test.py" "$server" || exit 1
done
python3 -B tests/maintained_parameter_modes.py "$server" "$(mktemp -d)"
```
