# Closed unsigned static constructors

Base `2d178af14f43c387d8f794f96ca5457b47d2753a` already supported
[empty-contract constructors](static-initializer-calls.md). This extension
uses ordinary edition 2.5.8.1.1 on Linux x86-64 SysV v1. It changes no
product package or proof owner. The [measured identities](static-result-calls.json)
are from temporary MCP packages.

## Admission and proof

A static call pins the constructor and its identical required and provided
function contract. The additional case has one unconditional `ensures`
rule. No precondition is discharged by assumption. Compare the exact
all-field decimal `record_result` against evaluated values in declaration
order. Reject missing, additional, false or differently spelled guarantees.
The ordinary record verifier also checks the original source and every
required arithmetic side condition. The structure checker independently
requires the actual projected state to satisfy its invariant.

The result is a direct copyable record literal. Starting at each unsigned
field, visit literal leaves, checked same-width binary operations and
proof-mode conversions. Intermediates must fit their own width before
returning to a parent. Reject zero divisors. Each recursive call descends
to a strict subexpression of the finite AST. No recursive function,
helper call, runtime read, allocation, cleanup or loop can enter the tree.
Startup emits only the existing stores. The evaluation leaves the typed
operator tree and named function text intact.

## File and SQLite

Two slots initially share the same function returning (42, 5). Changing
one slot selects a second function returning (42, 6) with a new exact
contract. The invariant remains `n == 42`. The second call changes the
declaration ContentHash and selected VersionHash. The original function
remains selected through the other slot. Type and layout stay fixed.
The new selection restamps obligations. Git recovery and restart preserve
the resulting tables, including six runs with two construction witnesses.

| Verification request per store | Direct Z3 | Generated | Rechecked |
| --- | ---: | ---: | ---: |
| Shared constructor | 3 | 1 | 0 |
| Warm | 0 | 0 | 1 |
| Second constructor and guarantee | 2 | 1 | 1 |
| First verification after clean Git import | 3 | 0 | 2 |
| Warm and restart, each | 0 | 0 | 2 |
| Swapped certificate payloads | 5 | 2 | 0 |

Each request started zero Boogie batches. The two 304-byte Alethe
certificates cover construction only. The driver independently reconstructs
each 491-byte QF_LIA query and runs Carcara against the payload. The
remaining cold checks are type compatibility and two result obligations.
The existing specialized decimal proof route has a different signature
and layout. Ordinary stored verdicts do not replace these checks.

The driver rejects overflow before a compensating operation, underflow,
division by zero, narrowing loss, mixed widths, static reads, effects,
calls, loops, portable selection, preconditions, stale pins and false
guarantees, wrong declarations and noncopyable storage. The ordinary
verifier also rejected the false body claim and blocked commit. The normal record constructor requires Linux x86-64.
No new target, resource ownership or general purity inference is enabled.

The restored Linux executable returned 9 on each store. A separate
`native_static_closed_arithmetic_matches_checked_projection` test generated
the actual startup plan from a one-field MCP constructor. The first hook
observed 42 at O0 and O3 on each store. This test reads private storage
through an instrumentation hook because LLMLang has no general static
read expression. These four observations do not establish the proof.

Use the [same environment and damage helper](static-initializer-calls.md#reproduction),
rebuilt against this library. Then run

```sh
python3 -B "$tests/static_result_e2e.py" "$debug/llmlang-server" --damage "$work/damage" >"$work/result.json"
cmp "$work/result.json" draft/reports/static-result-calls.json
```
