# ADR-046 parametric scalar contracts on explicit sum applications

[ADR-046](../adr/046-generic-user-functions.md) already separates the
declaration from its specializations. A proof for one tuple authorizes
only that tuple. A public guarantee needs parametric evidence or a
separately justified exhaustive domain. Repeated variables impose equality
of resolved types. A declaration cannot use operations discovered only
after specializing its payload. No new quantified syntax or type class
decision is needed for the following subset of [explicit forwarding](implementation-046-chains.md).

## Parametric argument

The new [observer projection](../src/server/structural_result/observer.rs)
applies to a by-value generic sum with fixed Bool or I32 parameters and
a fixed Bool or I32 result. The abstract variables occur only in the
existing Option and Result positions. The [two typed readers](../src/server/structural_result.rs)
must agree on the exact named body. The normal binder, move and arm
checks still apply.

1. For each sum parameter, forget the payload and retain the outer
   constructor as one unconstrained private Boolean. Retain every fixed
   scalar with its original name and type. Every concrete input maps to
   such an assignment. The solver may also consider extra assignments.
2. A leaf return must reference an original fixed scalar input of the
   result type. A match on an original sum parameter selects the same
   arm as its private bit. Recursing on both exhaustive arms establishes
   the same scalar exit under any payload substitution. Payload bindings
   do not appear in the projection environment. Unsupported exits fail.
3. Check requires and ensures against the visible scalar surface before
   adding any private variables. Recheck both required and provided rules
   on the solver path. Substitution leaves these predicates unchanged.
   Ordinary Boogie VCs prove body conformance and public refinement with
   arbitrary tag bits and arbitrary scalar arguments in the input domain.
4. A forwarding body must reproduce its checked explicit call and
   positional substitution. Local calls pass private bits at the same
   positions as the original sums. A package call uses a bodyless public
   declaration with only the original scalar parameters in order.
   Discarding a sum argument here preserves the exact public predicate
   because it cannot mention that argument. Each caller proves the
   callee's preconditions and must establish its own result contract.
   Each selected provider independently needs verified body and refinement
   evidence. Induction over the checked acyclic chain gives the closed
   instance under the same explicit ordered tuple.

The structural translation and the existing backend remain trusted.
The package edge still requires exact agreement of required, provided
and interface contract hashes. The ordinary verifier also checks local
interface refinement separately. There is no inference, trait constraint,
new payload predicate, foreign assumption or recursion rule. This does
not prove ownership operations, arbitrary invariants on T, or machine
code equivalence. A predicate such as equality of two unconstrained T
values still needs an admitted equality operation and its proof model.
Checking an I32 instance cannot supply that capability to T.

## Evidence

The [MCP replay](../../tools/bootstrap/check_sum_contracts.py) compares
File/O0 and SQLite/O3 to [one exact ledger](implementation-046-contracts.json).
It reconstructs the semantic BodyHash and all three ordered call keys
in each revision from caller, selected callee, type list, language,
provided and required contracts, target, interface and provider inputs.
The dependency context additionally commits to provider proof and tools
and the composed path for a forwarding provider. Build evidence binds
the selected graph. The named wire reader recognizes the abstract sum
parameter even when the call result is a scalar.

* A portable Result provider requires nonnegative value and ensures
  result equals value. The selected Linux chain crosses two package
  boundaries and a local binding. The closed tuple is Option<U8>, Bool.
  Replacing the exhaustive match by a direct return changes the provider
  query, both imported contexts and both imported obligations. The local
  obligation and the relay and client VersionHashes stay identical.
  The test imports the base and relay from clean Git without the old
  client before replacement, then restores all three revised packages
  in a fresh daemon. This is ordered republication.
* A separate Option observer ensures the returned Bool equals flag.
  The Result<U8,I32> and U8 callers have two distinct obligations and
  share one parametric provider query.
* Each store refuses a private bit and a sum in source predicates, a
  wrong Err return, a stronger false interface promise despite successful
  body checks, swapped arguments violating an imported precondition,
  omitted, reversed and short type lists, stale build inputs, and two
  transplants of old obligations together with their verification runs.
  The body and precondition witnesses are confirmed by replay of the
  projection and of the public contract respectively. The precondition
  replay does not rely on the completed, unused constructor bit.
  The swapped-argument test isolates the requires clause. In an earlier
  probe with both requires and ensures, Boogie reported two errors and
  the diagnostic replayer returned UNKNOWN. That probe also blocked
  publication. [The follow-up](implementation-046-constraints.md) now
  confirms both violations on separate models for this observer case.
* Each store runs ten native assertions across the two Result builds
  and the Option build. Native output remains unchecked. The prior
  empty-contract ledgers remain independently reproducible.

## Reproduce

Use the same Boogie and Z3 tools as the proof receipts.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::sum_call named_function_text::parametric_sum
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
python3 -B tools/bootstrap/check_sum_contracts.py "$server"
python3 -B tools/bootstrap/check_sum_chains.py "$server"
python3 -B tools/bootstrap/check_forwarding_sums.py "$server"
```
