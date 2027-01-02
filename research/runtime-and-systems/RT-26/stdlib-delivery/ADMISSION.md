# Decision requested for mediated File delivery

**Recommendation for review.** Select private staging for the first
strict, explicitly mediated, synchronous buffered Linux x86-64 LP64
provider. Keep the existing ordinary functions synchronous. Require a
separate host submission and claim boundary for coroutine use. Refuse
strict admission until every gate below is satisfied. This choice
authorizes neither a kernel assumption nor deployment. No decision
about a direct-write provider is necessary.

[Adapter and controls](README.md) at
`958ddbbd94a57b7f7b746f6e08c3dc441734b619` use the package selection of
`e6e790707fa9339bcc724f8475091c338e478392`. The separate unified references
below are read-only at #1069 `4a8412d75a43851af5bbcf26f53114dfe1159cf2`.
The two selections have different identities. This review adds no run,
assumption, public contract, admission or research verdict.

## What a caller observes

| Choice | Visibility and cancellation | Additional resources and obligations |
| --- | --- | --- |
| Private staging | Only the surviving owner's successful claim publishes the typed result and its prefix. Until then the worker can consume input without any caller-visible destination write. A completed private discard delivers zero. | For maximum N, initialize N private bytes and copy k reported bytes on claim. Cover actual retained capacity and metadata separately, including any receipt clones. Allocation can fail before start. |
| Direct write | The provider writes caller storage during the loan. Before releasing access, the survivor must identify and charge every delivered prefix even if the child disappeared. A dropped message cannot establish zero. | Avoid the second buffer and copy. Retain the exact destination, its provenance and exclusive access through every foreign return and cleanup. Unspecified writes on errno make equivalence with a preserved caller suffix unsafe to assume. |

Example for either design, with a five-byte request and two reported
bytes followed by EOF, the exact error is `UnexpectedEof` with
`transferred = 2`. With staging, cancellation after consumption leaves
five held. Claim copies two bytes, spends two and releases three.
Discard after definite private completion spends zero and releases five.
Neither restores the descriptor position. With direct writes, returning
access to the two-byte prefix requires accounting for it even without a
claimed message. If visibility is uncertain keep the hold. The size of
a syscall, read-ahead and discarded transport do not set the logical
debit. No latency, memory or transport bound follows from that debit.

## Typed provider contract

Use the [selected File and result types](../../../../draft/adr/060-stdlib-io-sync-files.md#decision).
The shared input is `(file: &mut File, dst: &mut [U8])`. The selected
[interfaces](../../../../draft/packages/stdlib/interfaces.json),
[bindings](../../../../draft/packages/stdlib/bindings.json) and
[bodies](../../../../draft/packages/stdlib/functions.json) for stdlib
0.9.42 have these Linux instances. Hashes in this table are prefixes
for review only.

| Instance | Signature hash / implementation / public contract | Result and progress projection |
| --- | --- | --- |
| read | `9e961098` / `b128be45` / `e32822e5` | `Result<ReadOutcome, IoError>`. Bytes(k) requires 0 < k ≤ N. EmptyRequest requires N = 0. Eof requires N > 0. The latter two and Err deliver zero. |
| read_exact | `104a3a35` / `f6b04326` / `64c40369` | `Result<Unit, TransferError>`. Success delivers N, including zero. Err delivers the cumulative reported k < N and preserves the actual cause. Retry only Interrupted with unchanged progress. |

A successful read has the public prefix rule. The empty exact contract
does not supply a progress proof. Derive it from the checked loop or an
admitted equivalent contract. Reject a contradictory provider result,
retain the hold and disable strict reliance on that provider. Never
truncate a reported overrun into an apparently valid receipt.

The following is a proposed capability interface, in mathematical
notation. A checked operation supplies its result type R, dispatch,
effect bound, maximum and total projection over admitted outcomes.
Resolve these from typed declarations and verification evidence. No
runtime selection by package name, example or hash is needed.

~~~text
admit<R>(selection, evidence, liveGrant, activeTask, scope, invocation,
         exclusiveFileLoan, exclusiveDestination[N], operation<R>)
    -> Denied | Unsupported | Existing(state) | (OwnerRight<R>, StartRight<R>)
execute<R>(StartRight<R>, privateStorage[N]) -> SealedCompletion<R>
publish<R>(OwnerRight<R>, matching SealedCompletion<R>) -> R
discard<R>(OwnerRight<R>, matching SealedCompletion<R>) -> Unit
~~~

* Bind the immutable request to the selected provider and operation,
  maximum, acquisition and destination loan. Key it by grant generation,
  scope lifetime, invocation, metric and window. Retain the initiating
  task lifetime across migration and delegation. A retry with that key
  and request observes state only. A changed request conflicts. Only the
  authority can issue a fresh key. Denial and unsupported coverage are
  outer admission outcomes, never fabricated File errors.
* Reserve the entire path before dispatch. Check the active grant and
  task, scope, provider and ceilings at admission and revalidate the
  start right under the ledger's serialization before invoking the
  provider. Revocation blocks pending starts. Release an unstarted hold
  only by consuming the unused start right. Never debit nested steps
  again. An unrelated nested effect needs its own authority.
* Separate the host-owned destination loan from the worker's private
  storage. The worker receives only the exclusive File lease and storage
  with valid transfer evidence. Losing the child cannot free either
  early. Publish a sealed, owned result after foreign release. Bind
  result, prefix, operation and owner together. Require synchronization
  from provider completion to observation. Losing the receipt leaves
  capacity held. Cancellation requests do not settle.
* Serialize claim against discard. Validate all bounds and identities
  first. Under exclusive observation, copy exactly the prefix and
  commit its charge before exposing either output. Require an infallible,
  non-suspending transition after commit and before access returns.
  Discard requires a terminal private result and proof of no prior
  publication. Same-receipt replay cannot repeat a copy or debit.
  Foreign, conflicting or stale receipts cannot settle the operation.

## Which premises can be used

**Existing #1106 selection.** Its [syscalls.read](../../../../draft/packages/syscalls/functions.json#L86)
is `3c031b9d4aeaeabca997a31c3b7210f6c4631d06176e3a1ed3ca1d73007ee04e`
with `(fd: U32, buf: WriteBuffer<count>, count: Usize) -> AbiResult`.
[ADR-059](../../../../draft/adr/059-linux-syscall-result-domains.md#L156)
makes possible effects insufficient for a frame.
[ADR-060](../../../../draft/adr/060-stdlib-io-sync-files.md#L75)
uses the successful boundary assumptions for the checked wrapper.
Neither grants errno confinement or all-return release for this older
selection. Prefer replay against the approved unified route. Keeping
this older wrapper would require independent approved correspondence
and all-return evidence for this exact boundary.

**Approved only in the pinned unified context.**
[ADR-059 on #1069](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/adr/059-linux-syscall-result-domains.md#L144-L166)
records a conditional ASSUMED kernel fact. The unified signed I64 route
uses the following exact [replay inputs](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/src/server/memory_read/file_frame.rs#L196-L239).

~~~text
File read       90fe191633b62f2cb8405586009c94d3ed6c22ecb44b9bbe6058d0651bccdd2e
syscalls.read   ee30be7192c42af4629e78a1e56f32b68c6d21f1df37be1d25039d0746b91627
builtin         7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037
provider query  345b98ff27ba5f7d4968272e6c81f348f778f67444ae90a9b722b36af4207451
~~~

Require native transfer correspondence without interposition. Exclude
direct or asynchronous kernel I/O. Offloading a synchronous call keeps
its loan synchronous only if it lasts until actual return. On every
normal return, including errno, stores stay within the exclusive suffix
and no retained or deferred access remains. Errno in [-4095, -1] leaves
the suffix unspecified. Success is bounded by min(remaining, 0x7ffff000)
per call. This cap does not bound the compound request. No assumption
about termination, retry count, content, cursor isolation or durability.

**Still required from the caller and verifier.** Under the
[unified ADR-052](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/adr/052-ownership-and-memory-model.md#L56)
the assumed absence of external descriptor-table interference and
relevant mode changes applies only in a closed verified process.
Establish the following obligations independently.

1. Track the [affine acquisition](../../../../draft/adr/065-affine-resource-contracts.md#decision)
   through metadata checks, all loans, retry gaps and disposal on every
   exit. Prove a stable applicable synchronous buffered descriptor,
   access checks, no internal close, replacement, mode change or alias
   conflict. Include initialization, signals, callbacks, sibling tasks,
   runtime workers, foreign code and cleanup. A duplicated stdin can
   share position and flags. Exclude claims of consecutive stream bytes.
2. For each step prove a live initialized allocation, representable
   offsets, 0 ≤ p ≤ N and base + N within that same allocation. Reborrow
   only [base+p, base+N) with p < N. Suspend parent access. Keep receiver,
   result, errno, destination and staging disjoint. Exclude alias or
   external writes through observation. Release before retry or exit.
   Advance only on checked positive counts. Preserve the previous prefix
   on every other edge. Recheck captures, retained results and pending
   destruction at every migration or suspension.
3. Prove the host's authority, synchronization, exclusive delivery,
   disposal and scheduling effects. A Rust handle or successful native
   run supplies no LLMLang proof. An unchecked process, substituted wrapper
   or unverified runtime needs new evidence or a separately scoped trust
   decision. This proposal requests no such expansion.

## Where to integrate after review

The dashed edge below is the missing production admission step. The
adapter exercises the lower path with a trusted host and unchecked
package build. It cannot issue the top-level evidence.

```mermaid
flowchart TD
  A[Resolved typed call and selected process] --> B[Check loans, dispatch, effects and closure]
  B -->|missing evidence| X[Refuse strict admission]
  B -. verified provider and active grant .-> C[Owner reserves one outer call]
  C --> D[Dedicated worker runs synchronous operation]
  D --> E[Private typed terminal result]
  E --> F[Owner claims and publishes prefix]
  E --> G[Owner discards unobserved result]
```

1. **Selection and verification.** At the resolved outer call, bind the
   exact signature, nominal layouts, target, implementation, required
   and provided contracts, import graph and selected provider inputs.
   Recheck on any selection change. Preserve the [success proof gate](../../../../draft/src/server/lib.rs#L1747).
   On unified inputs use the [typed File transfer](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/src/library/canonical_ast/file_transfer.rs#L22)
   and [loan check](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/src/server/memory_read.rs#L77-L111).
   The [interval report](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/src/server/memory_read/interval.rs#L225)
   covers provider slices. The [staged entry](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/src/server/memory_read/entry.rs)
   still refuses publication. A production verifier must close the
   process graph and check runtime participants before applying the
   environment premise. Do not promote a failed-edit diagnostic.
2. **Host admission.** Extend the [submission boundary](provider.rs#L125)
   with the checked selection, active task grant and explicit retry
   identity. The adapter currently creates a fresh one-file ledger and
   key per submission. [Ledger reserve](../../../../draft/src/server/read_quota.rs#L401)
   compares the maximum on recorded invocations. Bind the complete
   request above before allowing external retries. Keep
   [QueuedRead](../../../../draft/src/server/mediated_read.rs#L122)
   as the single start owner. Charge the outer result under
   [ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md#L44-L51).
   Do not intercept the inner raw syscall.
3. **Execution.** Keep blocking calls on an admitted OS thread. For
   coroutine access use a separately typed submission and cooperative
   wait. Never silently insert suspension into a synchronous signature.
   [ADR-053](../../../../draft/adr/053-threads-coroutines-and-local-storage.md#L29)
   and [ADR-070](../../../../draft/adr/070-scheduling-effect-contracts.md#L118-L140)
   exclude inline thread blocking on stackful and stackless paths.
   Account for kernel entry and possible thread blocking on the helper,
   coroutine wait and switch on a parking caller, plus actual allocation,
   synchronization, wake and cleanup effects. The
   [offload path](../../../../draft/src/server/native_local_tasks.rs#L1973-L2031)
   includes lazy pool creation and queue mutexes, including cancellation
   cleanup. Moving the read alone cannot certify these paths. Require
   preprovisioned workers and verified nonparking submission, wake,
   failure and cleanup paths, or keep coroutine admission closed. No
   inline fallback. The [ordinary scope](../../../../draft/src/server/native_local_tasks.rs#L5370-L5378)
   remains unchanged.
4. **Settlement.** Use the [owner claim](provider.rs#L242) as the
   visibility boundary. Replace reliance on a trusted result assertion
   with checked projection and explicit violation quarantine before
   production. Join worker, delegated and cleanup events once under the
   original [ADR-056 attribution](../../../../draft/adr/056-resource-accounting-and-attribution.md#L30-L46).
   The host-only controls do not establish process closure, strict
   scheduling, general attribution or a service overshoot bound.

The next review can approve the proposed visibility and resource policy
independently of implementation admission. If approval is withheld,
preserve existing synchronous behavior and refuse strict mediated calls
without the required evidence. Keep RT-26 c3 open.
