# U147 explicit Result projection specializations

Base `7ecc1c8c1a0a070db28f97ac839ddd334df555bd`. This extends the
[explicit sum call route](implementation-073-075-sum-calls.md) under
[ADR-046](../adr/046-generic-user-functions.md). No maintained package
or archived identity changed.

## Maintained scope

The [wire audit](../build/server/tests/current_generic_selection.py)
reads the Wave 14 roster of 625 unified occurrences in 39 selections.
The 80 generic declaration occurrences are in six stdlib selections.
They represent 19 implementations and 18 names. The two push_value
implementations have distinct scopes. The [ledger](../build/server/tests/fixtures/current_generic_selection.json)
binds the declarations and, per importing root, the reference
inventory to the selected version, interface, contract, signature and
implementation. The digests use SHA-256 over compact key-sorted JSON.
The ledger sorts its tuples for comparison and does not encode evaluation
order. Binding scope and signature, contract, body and implementation
identities are checked independently of the specialization test.

| Selection pair | Generic references per root | Distinct referring rows per root | Stored call compatibility rows to those implementations |
| --- | ---: | ---: | ---: |
| Calculator, both Linux profiles | 11 | 1 | 11 |
| Balance transfer, both Linux profiles | 7 | 1 | 7 |
| Compiler, framing and descriptor-bootstrap profiles | 31 | 17 | 0 |
| Framing, same two profiles | 86 | 31 | 0 |

These 270 references are named metadata, counted with multiplicity
across separate graphs. They are not 270 explicit user specializations.
Calculator and balance use fixed application forms with retained stdlib
operations. Both pairs have the expected generic compatibility edges.
Compiler and framing retain exact vector references. Their provider
checks use the [sequence path](../src/server/dependency_upgrade.rs).
The earlier [framing check](implementation-054-callable-discovery.md)
observed U8 in the typed vector call signatures of 31 implementations.
A fixed element type in the [byte vector projector](../src/library/canonical_ast/byte_vector_source.rs)
does not enable inference for user functions. Neither ok nor result_ok
had a maintained explicit consumer in this inventory. The 602 labeled
rows and retired identities retain their separate denominators.

## Reproduced omission

The maintained portable stdlib.ok and Linux x86-64 stdlib.result_ok
share signature `<T, E>(value: Result<T,E>) -> Option<T>` and BodyHash
`6dec79c355349146c4145bcefc83e65e4bf2177fb6c38ee584175fbfcf29b227`.
Their implementation hashes are respectively
`6e9922db409a09f8bfaccd7f7f1932b0553e9e388f60bf96f31aa54695984353` and
`1947213cf368f2656ee0d83f25f0f9561395c974f29fdde9be3d48e35bcdfca6`.
The earlier named projection had a dedicated exact reader. The general
sum checker intentionally skipped that signature. This also prevented
a concrete call such as `stdlib::ok::<Bool,I32>(outcome)` and rejected
the same declaration in an ordinary package at apply.

[Prototype resolution](../src/library/named_function_text/sum_call.rs)
now recognizes that exact declaration and uses the existing positional
substitution. The [provider check](../src/server/structural_result.rs)
reuses the dedicated projection, checks the full named record against
the declared signature and compares the independently typed source
and stored body. The generic binder guard is shared. Only the by-value
match that returns Some of the Ok payload and None on Err qualifies.
Type arguments remain mandatory even when the expected result is known
or an error payload is discarded.

## Focused checks

The [specialization driver](../../tools/bootstrap/check_result_specializations.py)
uses ordinary HTTP MCP to author, verify, commit and restore clean Git
packages on File/O0 and SQLite/O3. Both Linux builds run Rust witnesses
against the emitted concrete callers. Per backend the new driver checks
eight local and twenty imported observations. These are unchecked native
observations. The result projection has an empty public contract and
structural implementation checks. It supplies no parametric behavioral
theorem or solver certificate.

* Local choices VersionHash
  `734e2269e413e7e4a99d8b119ac6efa86ec54f3a3103009617a533c978227648`
  covers direct pins, local selection and renamed binders. Renaming keeps
  the semantic body and changes signature and implementation identity.
  Two equal-typed Result inputs to or_result project to [0,1] and [1,0]
  and select 7 and 11 respectively. The driver rejects shadowed and
  repeated binders, unsupported abstract operations, invalid projections,
  ambiguous prototypes, nonempty contracts, omitted, partial, excess,
  unresolved, swapped and inconsistent arguments.
* The extract consumer binds both real stdlib implementations at each of
  (Bool,I32), (I32,U8), (U32,U8), (I32,I32) and (U8,I32). It independently
  reconstructs every typed tree, signature, BodyHash, ImplHash, binding,
  provider input digest, call context and obligation. Each provider is
  selected independently of its argument tuple.
* Repinning from linux-core stdlib
  `fda3e677bb767ab27d9b95501ff9e922da9f118988ad8070e31b64b6d27fa1b2`
  to linux-examples stdlib
  `7bbedcb422bac0b005a549133916fd2369bf7778b1efdeec80e34120adf05314`
  preserves the ten caller identities and extract VersionHash
  `19dbd9e413902416f3a023b77087a1ef9114b536555caf772e070e10b71059bf`.
  All ten obligations and dependency contexts change. The in-place repin
  is compared with independent authoring, including prior selection
  provenance. A cold import retains the old direct version but has no
  prior authoring report, so previous_imports is null. The new provider
  import set remains mandatory in the proof context. Stale build inputs, import pins and substituted old
  obligation dumps with their matching indexes are refused.

## Scope and reproduction

Only the existing concrete Linux x86-64 synchronous tail application
profile is covered. The checked sum variables have no trait bounds.
Repeated occurrences must agree, with no conversions or inferred
arguments. General nested substitutions, generic forwarding, recursion,
nonempty generic predicates and a universal specialization cache are
outside this implementation. Other dedicated providers keep their own
gates. The record-specific parametric move helper, fixed-integer
arithmetic, builtins and callbacks gained no new authorization.

Run from the repository root with the existing proof and Rust tools.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::sum_call named_function_text::parametric_sum
server=draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/current_generic_selection.py
python3 -B tools/bootstrap/check_result_specializations.py "$server"
python3 -B tools/bootstrap/check_parametric_sums.py "$server"
python3 -B tools/bootstrap/check_sum_calls.py "$server"
```
