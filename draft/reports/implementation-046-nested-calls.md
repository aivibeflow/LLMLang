# ADR-046 closed nested sum applications

This increment extends the [explicit projection route](implementation-046-projection-calls.md).
The maintained roster and previous 11-provider, 29-caller evidence remain
unchanged. No package or language registry rows change.

## Checked boundary

The [named reader](../src/library/named_function_text/sum_call.rs)
accepts closed Option and Result arguments recursively over the existing
Bool, fixed 8/16/32/64-bit integer and ByteVec leaves. The canonical
signature spelling is compact inside each argument. The printer separates
the ordered arguments by comma and space. The caller still supplies every
type argument even for a nullary constructor or a discarded error payload.
The abstract provider is unchanged. Its slots are variables, Option of
a variable or Result of both variables in binder order. Substitution is
simultaneous and positional. Every repeated variable uses the same
argument. Each by-value slot moves once, in explicit invocation order.

The body reader checks the eight-constructor limit both on arguments and
on the entire substituted signature, counting the provider's wrappers.
ByteVec remains the same owned byte vector with the same move rules.
The [obligation builder](../src/server/obligations.rs) accepts the same
canonical keys. The [native projection](../src/server/sum_call.rs)
lowers that checked tree recursively, so a comma inside the first Result
payload cannot split the outer Result. Nested ByteVec still requests std.

## Reproduction

From the repository root run

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::sum_call named_function_text::parametric_sum
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -B tools/bootstrap/check_nested_specializations.py draft/build/server/target/debug/llmlang-server
```

Seven library tests passed. The [HTTP MCP driver](../../tools/bootstrap/check_nested_specializations.py)
authors, verifies and commits five providers, a direct caller, a local
interface caller and seven imported callers per store. The portable
projection is read from linux-core/stdlib and reproduces ImplHash
`6e9922db409a09f8bfaccd7f7f1932b0553e9e388f60bf96f31aa54695984353`.
File/O0 and SQLite/O3 Linux x86-64 reproduce the same versions.

| Selection | VersionHash |
|---|---|
| options initial | `4da49f44e0369c5cff0522394935bd4422aec725cba54acc86b4376167a8d9e6` |
| options replacement | `2fc7c1df49ce4fc9f651e0f173630c4ee7f03e1ce7516e2beff91972fc9e3f9a` |
| client under either pin | `6d5e755dc792ead34ee6421cbe9227f6fbee7dac47f5da34cd0e2c6397d5dff5` |

The driver independently reconstructs the seven imported context and
obligation hashes on each selection, including exact provider inputs,
binding, language, required and provided contracts, ordered types and
selected ImplHash. All seven caller ImplHashes survive the replacement.
All seven dependency proof contexts change. Under the unchanged empty
contract, or_else can return its fallback unconditionally. The pick
witness changes from Ok(7) to Err(42). Each store runs 16 unchecked native
assertions, seven before and seven after the change plus two local calls
after clean Git recovery. Restored tables and source identities agree.

Each store rejects 18 authoring controls including wrong, excess, missing
and unresolved types, a mismatched discarded error, repeated-variable
conflict, double move, unsupported forwarding and nonempty requirements
or guarantees. Old build inputs, old imports and transplanted obligation
files are refused independently. Malformed or absent type lists may
reach the unsupported scalar signature diagnostic before specialization.

## Remaining verification work

[ADR-046](../adr/046-generic-user-functions.md) permits references to
outer binders. The current declaration checker has no generic call node
in its abstract sum expression fragment. The closed application route
requires a concrete caller and one exact edge. Forwarding would need a
binder-relative named and canonical edge, independent parametric checking
of the inner call, composition of both substitutions for each reachable
instance, and transitive obligation and provider replay including cycle
checks. Treating T as a concrete key would conflate distinct instances.
This remains an implementation gap.

The [provider checker](../src/server/structural_result.rs) and caller both
require empty contracts here. Refinement is identical_empty_contract.
There are zero nontrivial preconditions proved. A nonempty rule needs
quantified predicate typing and parametric or exhaustive evidence plus
actual caller entailment for the same substitution. Neither a successful
native example nor one concrete scalar proof supplies that evidence.
No trait constraints, arbitrary generic declarations, inference,
recursion, generic ABI exports or new ownership rules are enabled.
