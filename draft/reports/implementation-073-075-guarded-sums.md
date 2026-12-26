# Named nested and guarded sum exits

Parent `539c6ac56e9a75c179bdfacd32517c66674064b0`. This extends the
[explicit propagation route](implementation-073-075-try-fail.md).
The concrete parameter list may mix Option of Bool and Result of Bool
and I32. Each question mark still requires the full declared result type.
A tail match may stand alone, appear directly in another arm, or follow
a propagation. An arm may return explicitly or finish with a value.
[By-value generic providers](../adr/046-generic-user-functions.md) can
also nest the same exhaustive unguarded matches and return directly.

## Guard semantics and limits

The [v1 rules](../src/library/canonical_ast.rs) in `lower_match_arms`,
`guarded_arm` and `check_match_exhaustiveness` define the encoding and
coverage. A concrete success arm can test its own Boolean payload, as in
`Some(flag) if flag` or `Ok(flag) if flag`. Both ordinary constructors
must follow, success first. The guard contributes no coverage. A false
guard reads the same numbered temporary and dispatches the complete
remaining suffix. Both readers bound the fragment to one guard per body
before normalization, since the v1 tree copies that suffix.

The [named projection](../src/library/named_function_text/parametric_sum.rs)
and [independent reader](../src/server/callable_source.rs) resolve bindings
inside each arm. The [native check](../src/server/structural_result/propagation.rs)
checks the exact payload ID, temporary reference and repeated suffix.
It counts each source attempt once and checks the suffix from the
pre-arm live set. The existing native match carries the guard directly.
Attempts still lower to explicit residual returns. Nested owners leave
ordinary scopes in [ADR-063 order](../adr/063-structure-cleanup.md).

The route requires the exact empty contract. It grants no additional
generic operations, inferred instances, arbitrary guard expressions,
nonterminal match joins or general destructuring. It produces no solver
certificate. A different legal branch is a different implementation
and cannot satisfy a recorded build input selecting the original.

## Replay

From `draft/build/server` run the following focused check.

```sh
cargo build --locked --features unified-conformance --bin llmlang-server
python3 -B tests/unified_guarded_sums_e2e.py target/debug/llmlang-server
```

The [HTTP test](../build/server/tests/unified_guarded_sums_e2e.py)
compares an independent guarded tree including the duplicated suffix,
checks body and implementation hashes, renames binders in a separate
workspace and rejects a conflicting spelling of an immutable row.
It distinguishes wildcard and bound errors and a changed selected branch.
Six implementations recover with identical rows and version
`7692a594139ba4225d886e9be723c2f390f3f7a4ca503fa96e85055958711c64`
on File and SQLite. Each Linux x86-64 O0 and O3 witness compares 195
concrete results and four non-Copy destruction traces. The nested generic
witness passes explicit type arguments from Rust. The seventeen rejected
bodies include missing coverage, invalid guard scope, consumed slots,
unsafe propagation and attempted cleanup loss. A nonempty contract also
fails. Both stores reject changed version, implementation binding,
capability graph digest, refinement contexts and expected imports. The last two controls supply
spurious inputs to an otherwise dependency-free package. Cold build
status remains `unchecked`.
