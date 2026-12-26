# Signed and nested static constructor evidence

The isolated branch merges the exact [typed result dependency](implementation-074-typed-result-paths.md)
at `22171beeb2a0ebe5e28b4ca9c7d4fc758bcfa028` into
`38f51a510e3ac546da3a8bc29db776ec3defea3a`. The function-owned
construction proof and the [earlier helper graph](static-helper-dag.md)
remain in use. Static declarations still select exact nullary calls.

## What was checked

[Ordinary MCP](../build/server/tests/static_typed_paths.py) constructs
two occurrences of one copyable Cell with I32 field x. Each occurrence
has a write invariant x >= -20. Finish requires right.x = 7 at operation
exit. The public result promises both left.x = -2 and right.x = 7.
The typed result query has no arguments or input assumptions. Separate
construction jobs check left, right and the root. Their exact premises
include component paths, the root and local declaration, type and layout,
rule, boundary and function. The query for the root equality retains
both fields even though the rule reads only one.

One declaration retains the first function while another changes to a
second function promising and returning -3 on the left. The two
[proofs and package versions](static-typed-paths.json) record the
selected implementation, contract, result context, declaration revision,
construction query, proof and toolchain identities. Each publication
binds its own selected package input. Its obligation and run IDs change.
The test preserves the first export separately in Git, restores both
exports in fresh stores and compares every table to its original.
An unchanged root wire is checked again under the new package context.

Each exported root witness contains 307 bytes of Alethe for a 493-byte
wire. The test independently spells the full wire, checks its digest,
runs Carcara again and verifies that the selected package run belongs
to the initializer. Exchanging these payloads leaves the verdicts intact
and forces exactly two new solver checks.

## Measured verify_workspace requests

File and SQLite produced identical numbers. Each row counts one request.
No Boogie batch started. Commit, build and import are separate operations.

| Selection | Direct Z3 starts | Generated root proofs | Checked replays |
| --- | ---: | ---: | ---: |
| First | 9 | 1 | 0 |
| Warm first | 2 | 0 | 1 |
| Changed selection | 6 | 1 | 1 |
| Warm changed | 4 | 0 | 2 |
| Cold Git recovery | 11 | 0 | 2 |
| Restart | 4 | 0 | 2 |
| Cold with exchanged witnesses | 13 | 2 | 0 |

The child inequalities did not yield checked certificates with this
toolchain. Both remain genuine solver checks per selected constructor on
warm verification. The typed result and other compatibility and
composition checks use their ordinary verification mechanisms.

## Controls and limitations

The same physical paths were exercised as explicit parents with
`(-4i32 * 2i32) + 6i32` and `10i32 - 3i32`. A flat I8 constructor
returns -42 and -128. Build-time materialization checks every literal
and operator at its own width. Ordinary proof separately uses mathematical
integers with range goals at every operation. The finite expression trees
contain no recursion, allocation, effects or cleanup. No proof relies
on runtime state.

A swapped result fails only the public mapping. Setting left to -21
fails only its child invariant. Setting right to 8 fails only the root
invariant. All three refuse slot selection and commit. Further controls
cover overflow masked by later subtraction, minimum times minus one,
mismatched widths, unsupported division, absent implementation, wrong
contract and wrong record type.

The Linux x86-64 builds exit 9. The separate signed native probe reads
-42 directly from the emitted image at O0 and O3. These unchecked
observations do not confer a new entry ABI. The direct image must match
the constructor layout and needs no runtime phase. This scope excludes
general pure evaluation, non-integer mappings and new helper roles.
No maintained static declaration or product identity was migrated.

## Reproduction

These counts and commands describe the original checkpoint
`bf2797d6578989f1a2edd2907b1a80ac60641afc`. The current test compares
the original identities and adds [child and result replay](static-typed-replay.md).

Follow [the setup](static-initializer-calls.md#reproduction) through
compiling the matching damage fixture. Use the same pinned tools.

```sh
python3 -B "$tests/static_typed_paths.py" "$debug/llmlang-server" "$work/damage" >"$work/typed.json"
cmp "$work/typed.json" draft/reports/static-typed-paths.json
python3 -B "$tests/static_helper_e2e.py" "$debug/llmlang-server" --damage "$work/damage" --dag >"$work/dag.json"
cmp "$work/dag.json" draft/reports/static-helper-dag.json
cargo test --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- static_ only_features_hosted_main --test-threads=1
cargo test --offline --manifest-path draft/build/library/Cargo.toml --lib -- static_ unified_projection_and_closure
```
