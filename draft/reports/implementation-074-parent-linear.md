# C08 immutable transfers and qualified scalar loans

Base `501aad038fae8281c62eb0f7f797bf241248923c`. This checks the current
ADR-052 move and loan rules with ADR-054 physical parent identity. Previously
the complete identity route required Copy, and reads of a nested leaf could
only encode argument zero. Repeated fields in a diamond need both an argument
slot and an ordered physical path.

## Checked boundary

* For a complete transfer the signature has one owner, zero or more explicit
  loans and optionally a final Bool controlling one early return. Each simple
  local binding moves the live owner to the next slot. Each return must name
  the currently live slot with exactly the original nominal result. Only
  fallthrough can move again. This structural check runs on the canonical
  body and on replay. It does not infer ownership from scalar equality.
* With only loans the same control flow can return a scalar of the exact
  leaf type. Slot zero retains the existing path encoding. Other arguments
  use an explicit slot with their path. Direct whole-argument calls remap
  paths by the exact formal permutation and retain the selected implementation,
  required contract and branch guard. The provider needs independent scope.
* The server resolves the selected layout recursively, including the separate
  occurrences of the same ancestor. Each role has its own input invariant
  checks. The sole transferred root also has result checks over the unchanged
  physical fields. The solver checks these invariants. The move sequence and
  exit origins are checked structurally and bound into the state check
  evidence and verification run context. Missing or changed origins fail
  replay. There is no new public result relation.

This route requires static component contracts, scalar or structure fields,
and empty function clauses. It excludes implicit upcasts, extraction of a
parent as a whole value, alias escape, implicit disposal of another owner,
mutable updates during the move chain, destructor work, resources and
variants. Copy paths retain recursive Copy checks. Existing direct tail call
mapping still requires distinct slots and does not project an early-return
callee body. These are limits of the checked subset. No general restriction
on shared borrow multiplicity is inferred. No signed or nested record_result
extension is used.

## Reproduction

From `draft/build/server` run

```sh
cargo build --locked --features unified-conformance
python3 -B tests/unified_parent_linear.py target/debug/llmlang-server
cargo test --locked --features unified-conformance --lib -- record_mutation::evidence verification_runs::tests::exact_observation state_solver::projected_receipts
```

From `draft/build/library` run
`cargo test --locked --lib -- named_function_text::record_mutation named_function_text::record_call`.
Related server MCP scripts are unified_record_call, unified_record_mutation,
unified_multiple_parents, unified_record_package, unified_explicit_parent and
unified_record_boundary, with the same binary argument.

The MCP case authors 11 functions including the independent constructor.
Repeated verification returns 224 state rows per report. The test checks
the seven physical component paths for each role and applicable result,
including both arms of the guarded calls. It commits and imports a clean
Git checkout into empty File and SQLite stores. Each replay recomputes
the ten transfer and observation BodyHash and ImplHash values, checks graph
edges, reauthors named bodies and exercises 16 rejected authoring mutations
plus a rejected provider replacement with unchanged workspace revision.
These include duplicate and stale moves, returning a loan or losing another
owner of the same type, wrong path or width, overlapping arguments and a
stale selected callee.

| Identity | Hash |
|---|---|
| family VersionHash | `c7602c3f91a35b06c40c171e6227c304b71ee99d5113865873ecc2b0b71bedd6` |
| identity ImplHash | `9298b8a4b218938a048a52ba1f411c20f5aca9ce0fbabd5e467d4e6f22082d14` |
| chain ImplHash | `3d8fe78c8defad841e811f960094a9da7fdd926e487e07af32ee74647473de1d` |
| give ImplHash | `17545e9ceafa5e2efa52d89857db03c8e1c24e24318329f512c3c17e2f1daed1` |
| read ImplHash | `97375fa823e06d56360d1c2aaaedfb0e0037e65c008ac9534b79550bdf7c072f` |

Unchecked Linux x86-64 observations at O0 and O3 on each restored store
compare both guards against independent expected sibling values and the
original complete owner. Each build also checks two rejected native clients
for use after move and simultaneous borrow and move. These observations
do not establish native verification or foreign ownership authority.

Focused results on this branch were 15 library tests, 6 server tests and
7 MCP scripts passing. Independent File and SQLite authors produced the
same VersionHash and all 11 implementation identities. The restored stores
passed 34 negative MCP controls in total, four unchecked positive executions
and eight native compile refusals. The release matrix was outside this run.
