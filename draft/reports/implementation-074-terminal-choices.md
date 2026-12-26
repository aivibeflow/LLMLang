# U147 terminal scalar choices

Base `f60763be3f0b1c884112774b9bc9129802d0cb5a`. The ordinary synchronous
[fixed value profile](implementation-074-fixed-values.md) admits an
else-if as a nested choice with one value expression per arm. Separate
[scalar statements](implementation-074-mutable-scalars.md) admit lexical
locals, shadowing, checked updates and explicit returns in branch blocks.

## Dispatch and identity

The [source reader](../src/server/scalar_source.rs) rewrites an immediate
terminal `return if` before the general expression reader sees it. On the
base, the outer return split required a literal else block. This rejected
`return if g { a } else if h { b } else { c };` even though
`return if g { a } else { if h { b } else { c } };` worked.

The ordinary terminal path now uses the same
[single-expression arm check](../src/library/named_function_text.rs)
as named replay. It retains the outer statement If with an early Return
and a nested value choice in the other Return. Normalization numbers the
two temporary joins in the three-test case as 2147483648 and 2147483649.
Only the selected expressions execute. The printer emits parentheses
around the nested choice, logical operators and arithmetic. A choice
originally grouped as `return (if ...);` still takes the value-expression
path, including its outer temporary. Collapsing these already distinct
shapes would change existing identities.

The base also accepted a string suffix on a direct implementation or
required contract literal. The syntax library returned the decoded string
without its suffix. Ordinary authoring and the
[named reader](../src/library/named_function_text/ordinary_scalar.rs)
now reject it. Repeated calls on distinct paths keep their separate
occurrences while sharing one typed direct reference. Stale, missing,
unused and duplicated reference records fail replay.

## Evidence

The [focused MCP test](../build/server/tests/unified_terminal_choices_e2e.py)
uses an independent import and a direct helper with a positive argument
precondition. It checks a nested chain, branch-local shadowing with
early returns and a Boolean and subtraction precedence case. The base
server with explicitly braced nested expressions and the corrected
server with else-if chains agreed on these identities.

| Item | Digest |
| --- | --- |
| Provider VersionHash | `f301f4ed89689f6c6b75815ee42227b89f45d1c33d257d54fb26802284a9600d` |
| Consumer VersionHash | `00138a9324fd48be981f36a73afc90889479b27df4e3b47d8c9c0a351985b0e4` |
| select_byte ImplHash | `5f38b8b39cfba7b83709cc9ed3b9d4b30e9f747f2d5b75e18ab1a1bf762cfa6b` |
| Consumer Boogie source | `aeb865ed90473f99637bae20cc2b39f40832a50ab5769e93495d3bfb9b6c233d` |

File and SQLite independently published both packages. Each replay checks
the three direct triples and verified runs, both imported call paths and
28 target-specific dependency contexts. It reauthors canonical text,
recomputes the wire identities and checks unchanged identity under
alpha-renaming and trivia, with a different pin after regrouping.
Each store rejected 17 invalid edits without advancing the revision.
A zero call argument and the wrong shadowed early return each gave a
source-confirmed counterexample and refused commit. Clean Git imports
into the opposite store began unchecked. Reopening and verifying recovered
the query, contexts, bindings and obligations. Linux x86-64 O0 and O3
observations agreed for all 256 inputs of each export on both stores
(3,072 comparisons). Native execution remains unchecked.

Run from the repository root with the existing proof tools on PATH.

```sh
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- guarded_direct_receipt scalar_branches_preserve value_if
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --features unified-conformance --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/unified_terminal_choices_e2e.py "$server"
python3 -B draft/build/server/tests/unified_named_print_e2e.py "$server"
```

## Remaining boundary

The canonical AST can represent a list of authored statements before a
value join. The ordinary fixed choice grammar still requires a single
tail expression. A local declaration, write or early return inside that
value arm stays refused. Admitting these would require explicit source
rules for fallthrough, precedence of exits over the join, lexical scopes
and evaluation order across pending operands. No change to loop rules,
presentation selection, effects, ownership, public contracts or maintained
package data is needed here. The default profile gate remains unchanged.
