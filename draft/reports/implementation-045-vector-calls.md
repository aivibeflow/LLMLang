# Concrete vector transfer and guarded access

The [ordinary MCP replay](../../tools/bootstrap/check_vector_calls.py) reauthors the
[existing declarations](../docs/lang.md) in a temporary stdlib package.
It checks the portable implementations, contract and interface identities
against linux-core and linux-examples. The maintained packages stay intact.

| Direct provider | Portable implementation | Contract |
| --- | --- | --- |
| stdlib.push_value | `99ff685409b7ffb77cb16beba36d9c71dc7478ecc9e02494af808c24e6179586` | `75b2cd30fae106516f98523cf2cdf25bd7cb979ce0a1737a66ac4f9585916f37` |
| stdlib.extend_from_slice | `9293088e7264fc9ac352b2c2a434e5e315c3ec8c8baec69b9550939b5456e6fc` | `c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c` |

The maintained Linux push binding selects
`eb4f54d3cf9b690ded8d7dd3fb711368d07a0ef2411b1ab89174a8e15497d159`.
Even with the same body and contract this platform-specific implementation
cannot be used by a direct call. The replay includes the actual target
implementation as a refusal control. It makes no package import change.

## Exact scope

The [projection](../src/library/named_function_text/vector_call.rs) accepts
the reviewed named signatures and explicit call patterns only. The canonical
body records the ordered sites, pins, exclusive reborrows, moves, shared
inputs and guard. The following Linux x86-64 callers cover Bool and signed
and unsigned 8, 16, 32 and 64 bit integers. Only push also accepts ByteVec.

| Body | Checked behavior on normal return | Caller guarantee |
| --- | --- | --- |
| push | Transfers one input to the tail after the old prefix | `moves_to_vector_tail(output, value)` |
| extend | Appends the ordered results of cloning the shared input | `appends_clones_in_order(output, source)` |
| both | Completes extend before reborrowing the destination for push | Local check, empty public contract |
| indexed | Reads and appends one Copy element exactly on a strict in-bounds hit, returns the hit bit and leaves the vector unchanged on a miss | Local check, empty public contract |

For example the indexed form uses the following stored spelling.

```text
(output: MutVector<I32>, source: Sequence<I32>, index: USize) -> Bool
{
    if index < slice::len(source) {
        call::<I32>("99ff685409b7ffb77cb16beba36d9c71dc7478ecc9e02494af808c24e6179586", "75b2cd30fae106516f98523cf2cdf25bd7cb979ce0a1737a66ac4f9585916f37", output, source[index]);
        return true;
    }
    false
}
```

The [caller proof](../src/server/vector_call.rs) reconstructs each selected
generic declaration, named implementation and single postcondition.
It replays the concrete call obligations in order. Solver checks compose
the provider poststates at an arbitrary slot, with an uninterpreted
element sort and clone operation indexed by position. The index is a
Linux x86-64 USize and the shared length must resolve to the intrinsic.
The affected vector length must fit on successful reservation. The miss
has no growth premise. Exact source structure excludes duplicate transfers,
aliasing operands and retained borrows. No element capability is inferred
from abstract T. These proofs assume the existing intrinsic semantics and
well-formed input loans. They imply no allocation success, termination,
panic cleanup theorem or verified native execution.

## Reproduction

From the repository root, with Z3 and Linux x86-64 Rust available, run

```sh
cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
PYTHONPATH=tools/bootstrap:draft/build/server/tests python3 -B tools/bootstrap/check_vector_calls.py draft/build/server/target/debug/llmlang-server
cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::vector_call
cargo test --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- --include-ignored vector_call::
```

## Recovered evidence

File (O0) and SQLite (O3) recovered identical ledgers after clean Git
restore, reimport, build and fresh verification of each selection.

| Selection | VersionHash |
| --- | --- |
| Original direct providers | `5bf99586c3349ae3db70f1f09cbd36e5e754d26d8b0645604c2a8b799779c9f3` |
| Three explicit repins | `009389727b4e27932fa4a4b2c0a4460955c45f43f492ff9a0e627cb7639826ce` |

The ordered two-version ledger digest is
`55db7dc6d1de17bc347734b2b62fb6173b038153571f1097607911ed08f55f30`.
Each selection checks 37 active callers, including 19 with both body
conformance and public refinement, 18 with local proofs, and 46 unique
caller obligations. The harness independently reconstructs body hashes
and context keys, including the explicit type and both contracts. Each
provider needs its own verified body and caller-specific refinement.

The compatible replacement uses binder E and preserves the body and
postcondition of push. Its implementation is
`73b46540fe82285e7c8c71afc73857446cb5bf96862fbaa0febcea21518fc8dc`.
Repinning ByteVec push, I32 indexed and I32 both changes four obligation
keys, including the extend edge of the changed two-call body. All 34
other callers retain their exact evidence. This is explicit reselection
in a temporary package. No change to a maintained public signature or
automatic rebinding is involved.

Per store the replay rejects 62 invalid changes, a stale build selection
and transplanted obligation and verification-run tables. Native witnesses
check prefix and suffix order, empty input, bounds including USize maximum,
and allocation identity of the moved ByteVec. Rust rejects three further
cases for conflicting shared and exclusive access, owner reuse, and a
second live exclusive loan. Both native builds per store remain unchecked.

## Linux binding through the maintained decimal emitter

[The focused binding replay](../../tools/bootstrap/check_bound_push.py)
imports clean Git copies of linux-framing builtin and syscalls and linux-core
stdlib `fda3e677bb767ab27d9b95501ff9e922da9f118988ad8070e31b64b6d27fa1b2`.
It publishes the actual framing helper `4c2f` with its current
`decimal_bytes()` contract and ImplHash
`30750f1df424836de81a39129740349b6ef8c1ea0391581a71a06702fe4f84ac`.
The focused caller package contains this one helper. No maintained
product row, signature or reference requires replacement.

The maintained spelling uses `stdlib::push_value`. Its existing typed
projection explicitly supplies U8, an exclusive Vector<U8> receiver,
a U8 value and Unit result. This specialized profile fixes those types
independently of inference. The dependency verifier now checks the
entire specialization and reference at each ordinary framing site
before reusing any provider proof. The selected generic signature hash
is `ce24e1f1be9278e71215da70f87cd544b29f9f68b4fd8c489ec4af59b2e6f8b8`
and interface hash is
`da68e209401299be3c2f1389cc89141826eed7c3ac894a5bcbdcecf62a1cf95f`.
The two sites select the Linux implementation above. Both require
provider body conformance and public refinement. The ordinary caller
proof separately checks sign emission, digit indexing and order.

| Site | Dependency verification context |
| --- | --- |
| Negative sign | `f2918b182cda932c9c6b4d20edbdf7d37575ace7b89e23d225bc1165d0d787fc` |
| Reversed digit traversal | `cababbbe28caf5f8713348b58c4525ee36335c3db7baaaf7a60d1f2b1776d8a8` |

The negative controls cover a wrong explicit type, provider, receiver,
moved output, shortened digit buffer, wrong indexing, duplicate push,
wrong literal, traversal order and a stale stdlib selection. The native
oracle compares unsigned and zigzag-decoded decimal bytes with an
existing prefix. Allocation, runtime and termination premises are unchanged.

```sh
PYTHONPATH=tools/bootstrap:draft/build/server/tests python3 -B tools/bootstrap/check_bound_push.py draft/build/server/target/debug/llmlang-server
cargo test --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- bound_push_rechecks_each_specialization
```

### Same helper with an independently selected stdlib

Run the preceding Python command with `--repin` for a proof-only replay
against linux-examples stdlib
`7bbedcb422bac0b005a549133916fd2369bf7778b1efdeec80e34120adf05314`.
It publishes the same helper in a separate store, restores it from Git and
checks both sites against independently constructed operands. The sign is
U8 literal 45 and the digit is buffer 5 indexed by cursor 6. Both write
owner 3. The previous check reused the observed operands as its expectation.

The selected implementation, interface and public contract match linux-core.
The verification contexts must remain distinct by site and disjoint from
the two linux-core contexts. A stale core import must fail before native
building. After recovery, three changes to only the second push test the
wrong type, wrong provider and wrong receiver while retaining the valid
sign call. The original workspace must still verify with the same contexts.

File and SQLite reproduced the same focused helper package VersionHash
`102b62a99242bbeec58d5a999263716e8f926174d3a34a4d58b0d5376dfb1fa3`
as the core replay. The separately checked import pin changed both contexts.

| Application site | Dependency verification context |
| --- | --- |
| Sign | `0fa30cff0978a54fe6c0acd9a06645f5093df7fbe1120d59fc5b60f0a4970f08` |
| Digit | `aa517ae3cba1d1c55dc977c9436fe68f0f347cb714a4c3087b92d7f87818dc65` |
