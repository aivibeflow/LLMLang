# One scoped iterator event in an ordinary caller

[ADR-045](../adr/045-generic-builtin-interfaces.md) supplies the unique
shared sequence source and the exclusive MutIterator receiver convention.
[ADR-046](../adr/046-generic-user-functions.md) supplies explicit direct
specialization. The [MCP reproduction](../../tools/bootstrap/check_iterator_chain.py)
uses three ordinary direct calls in each LLMLang caller. The source includes
each exact ImplHash and required contract hash. The quoted pairs below
are abbreviated for readability.

```text
(source: Sequence<U8>, item: Option<U8>) -> Option<U8>
{
    let mut cursor = call::<U8>("iter", "enumerates_slice", source);
    match call::<Shared<U8>>("next", "first_iterator_event", cursor) {
        Some(view) => call::<U8>("keep", "empty", view, item),
        None => item,
    }
}
```

The tested Linux callers use U8 and I32. A direct pin selects a portable
implementation within the exact owning package. There is no interface
lookup or inferred specialization. The two cursor pins reproduce the
[earlier iterator witness](implementation-046-borrow-input.md).

| Provider | ImplHash |
| --- | --- |
| stdlib.iter | 5ecd24bdd0b10bca494c39e2a66fbd719fd63e87b55913e16c600b395e4d934f |
| stdlib.next | 1eda5da52fce5accec677611290fdbdfe6ddb45040b5ed2d3ba64d56065949ac |

## Proof boundaries

1. The named projector compares the whole parsed token tree. Only the
   input sequence supplies the cursor. One exclusive pull ends before
   the match arm. Its yielded shared reference still depends on the
   sequence. The only use is argument zero of the scoped consumer. The
   cursor and the reference cannot appear in the owned result or escape
   their blocks. The consumer moves only the independent sum and may
   propagate None. The other arm returns the sum directly. There is no
   read of the referenced element or additional use of the owned slot.
2. Admission and lowering reproject the exact caller and replay the
   source, target and contract checks of the three pinned providers.
   The generic consumer must pass the existing abstract shared-input
   checker. Its empty contract promises no relation between input and
   output tags. Each ordinary call obligation includes the complete
   ordered type arguments, contract hashes, caller and callee identities
   and dependency context.
3. The sequence solver checks every unsigned 64-bit source length for
   the first event from position zero. Given the cursor and first-event
   relations, the yielded index is in bounds, the post-cursor remains
   in range and the two exits transfer the independent sum exactly
   once. The solver checks those scalar consequences. The source and
   lexical checks establish the uses and lifetimes. Reconciliation
   requires verified body and caller refinement rows for both exact
   implementations, contracts and rules. The two caller checks fail
   closed if provider evidence is missing.
4. Rust lowers the same pins and argument order with an exclusive
   reborrow of the cursor. Linux execution is unchecked. Observations
   cover five lengths and four inputs per length at each selection.
   Changing the U8 consumer from keep to clear makes the nonempty
   branch observable. The source remains usable after the call.

## Evidence

File O0 and SQLite O3 independently author, verify, commit, recover
from clean Git archives, reopen and build. Each selection has two
caller checks, six independently reconstructed call obligations, two
sequence provider bodies, two public refinements and four caller
refinements. The changed U8 direct pin changes its BodyHash, ImplHash
and three obligations. The I32 sibling retains all five identities.
Each store refuses 23 source or pin changes, stale build inputs and a
transplant of the old obligation and verification-run tables together.

| Temporary publication | VersionHash |
| --- | --- |
| Initial | d62e832803d101f423f8457e4e9c38ea3ba6b110922ae46267e23e87c4d7c259 |
| U8 consumer repinned | a6dac0b9521fc90e9f5a2bd7d11ef5eb72bd113f043c7858835644a944c586c3 |

Matched ledger digest
`01ad5174fa2c6c0f72393adb0c73c3a1ae0f29fd6b8e617bf3fe60c879708cca`.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::iterator_chain named_function_text::sum_call named_function_text::parametric_sum
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- iterator_chain::
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -B tools/bootstrap/check_iterator_chain.py draft/build/server/target/debug/llmlang-server
```

The existing body type checker excludes owner iterator elements. The
native ByteVec example remains a witness only. A general returned loan
would need a checked relation identifying the precise source and its
lifetime through every possible exit. This block introduces no such
relation, general callback retention, recursion, termination guarantee,
or new contract syntax. No maintained package or archive is changed.
