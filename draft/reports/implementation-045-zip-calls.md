# Explicit calls to the selected zip provider

[ADR-045](../adr/045-generic-builtin-interfaces.md), the
[RFC](../RFC.md) and the [language reference](../docs/lang.md) specify
`pairs_in_order(left, right)`. The [MCP replay](../../tools/bootstrap/check_zip_calls.py)
publishes the portable stdlib.zip implementation and four Linux x86-64
callers in temporary packages. It independently checks the portable
binding, selected pin, body, interface and contract against linux-core and
linux-examples. It leaves the catalog unchanged.

| Identity | Digest |
| --- | --- |
| Portable zip ImplHash | `cd15f9cc9ed2f8b17890de9654d0fbc00ba4c86c3efe296ebc17abf8d659f992` |
| Required, provided and public contract | `18fa62431b449f6237b5b73563c78a7e0d32da16c4a0238d23b5af8ed11486ac` |
| Postcondition rule | `9a262c9f0ece3d73aa06664181d06547e532b2fd00e4941e4176dc599174cb8c` |
| Mixed ordered types VersionHash | `442c19010732e2f7b6e0abd69fd3f5469d38dabf9fd59720fe56c7a8a3ae70d4` |
| Mixed and equal types VersionHash | `9e9e7a9b96de9db32e35a1ed8c50aa6a4760b915ae28770f1fb02fa6911d1caa` |

The first publication selects ByteVec with I32 in both orders. The next
adds ByteVec with ByteVec and I32 with I32. For example, the first caller
uses the following signature and body.

```text
(left: Iterator<ByteVec>, right: IntoIterator<I32>) -> Iterator<Pair<ByteVec,I32>>
{
    call::<ByteVec, I32>("cd15f9cc9ed2f8b17890de9654d0fbc00ba4c86c3efe296ebc17abf8d659f992", "18fa62431b449f6237b5b73563c78a7e0d32da16c4a0238d23b5af8ed11486ac", left, right)
}
```

## What the caller proof consumes

The [named projection](../src/library/named_function_text/observation_call.rs)
requires both explicit type arguments and both input slots, in order.
This closed form uses the rule's parameter names and passes the two owners
exactly once in a direct tail call. The output retains any input borrows.
The projection rejects copies, extra pulls, local aliases, escaping
locals and substitute receivers. It grants no Copy capability to T or U.

The [provider proof](../src/server/sequence_proof.rs) checks the conversion
and iterator factory against intrinsic resolution, the move closure, two
ordered loops, their exits and the tuple expression. The
[caller](../src/server/observation_call.rs) reprojects the selected source,
recomputes its ADR-029 obligation with both type arguments and forwards
the resulting iterator unchanged. The body and public results depend on
verified body conformance for that provider and verified refinement for
that caller, with the exact rule and contract. Missing evidence yields
UNKNOWN. A concrete wrapper with the same postcondition cannot satisfy
the provider check.

| Normally returning pull | Left steps | Right steps | Ownership outcome |
| --- | ---: | ---: | --- |
| Left absent | 1 | 0 | None |
| Left yields, right absent | 1 | 1 | Drop the unpaired left item and return None |
| Both yield | 1 | 1 | Move both into the ordered pair |

Construction converts the right input once and pulls neither iterator.
The symbolic check starts counts at zero. For an arbitrary finite prefix,
right steps equal emitted pairs plus discarded left yields and cannot
exceed left steps. The query proves preservation and the three transition
cases under the provider relation. The test obtains countermodels for an
unconditional or duplicate right step, lost discard and premature pair.
Counts are mathematical integers. There is no assumption about the next
event after an absence, fusion, termination or independent source effects.
Typed ownership, intrinsic behavior and ordinary cleanup remain premises
of the count argument.

## Evidence

File O0 and SQLite O3 author, verify, commit, restore clean Git copies,
restart, reverify and build both selections. The two initial calls retain
their identities. All four BodyHashes, ImplHashes, verification contexts
and obligation keys are distinct. Both stores reproduce ledger
`d777b6303ab82678c4abe709b9125a592c75c1febff9c2f09fd92eb213da51ac`.
Each rejects nine provider changes, forty malformed applications and
one concrete provider substitution, stale build inputs and transplanted
obligation and verification-run tables.

Native results remain unchecked. The event log records conversion, a
left miss, a right miss, a pair and another left miss. A deallocation
counter watches the unpaired owner. Distinct live allocations with equal
contents witness pair order. Both borrowed inputs can be reused after
dropping the iterator. Four negative compilations per store check live
borrow conflicts and use after move for each input.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::observation_call named_function_text::owned_event named_function_text::iterator_chain
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- --include-ignored observation_call:: iterator_chain:: owned_event:: sequence_proof::checked_iterator_observation sequence_proof::checked_slice_observation
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
for suite in zip_calls observation_calls owned_events iterator_chain
do
    python3 -B "tools/bootstrap/check_${suite}.py" draft/build/server/target/debug/llmlang-server || exit 1
done
```
