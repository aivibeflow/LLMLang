# Linux x86-64 transfer and descriptor assumptions

This review covers two ordinary-return adapters from the released
`syscalls` version 39. The [machine-readable review packet](implementation-073-075-linux-transfer-review.json)
pairs each historical rule, scope, signature and implementation with its
named unified body, typed projection, recomputed identities and exact
selected raw builtin. The packet's version 3 records the two transfer
entries, their rule and contract rows and the approved digest. The owner
approved these two scoped assumptions for the general dependent-call
path in PR #1069. The graph and storage gates still reject the dedicated
adapter representation. Provider conformance, caller proof and
publication require their own evidence.

| Operation | Historic implementation | Candidate implementation | Candidate BodyHash |
| --- | --- | --- | --- |
| `read` | `3c031b9d…` | `7178f42f…` | `08dcb0f0…` |
| `write` | `964206d6…` | `1d2b5fd5…` | `7eeadd3a…` |

## Correspondence

The historical verifier loads the exact released package and uses its
approved ADR-059 rules and native ABI operand decoder. The unified
projector starts from the original named tail call with the active
`USize` count and `I64` result. The test compares the complete typed
projection from both paths and recomputes BodyHash and ImplHash. It
also verifies the converted builtin selection against the original
provider mapping.

Both paths zero-extend the descriptor, pass the buffer address and
count in their original order, zero-pad the remaining words and return
the same signed 64-bit machine word. The source access type and exact
count dependency are retained. The borrow lasts through the single
returning call.

The [ordinary ABI projection](../src/server/dependent_syscall.rs) binds
the seven ABI operands in call order to the exact retained
`builtin.syscall` requirement. It takes the operation number and the
parameter names from the source. It takes integer widths, buffer access
and the extent position from the resolved prototype. The projector
reconstructs the original comparison envelope to check descriptor
widening, argument order, buffer address, count, zero padding and
direct return. Its diagnostic reports the selected builtin's version
and implementation alongside the candidate's body identity. The
projection is a derived compiler view. It adds no field to the
published FUNCTIONS record.

The same projection also encodes an ordinary `return package_call` AST
as a comparison candidate. Its signature records the seven native word
adaptations, including explicit descriptor widening and a scoped buffer
address linked to the count operand. The arguments retain the direct
caller bindings and the literal syscall number and padding. The address
is an adaptation of that one call operand. It is unavailable as a general
expression or stored value. The candidate has its own BodyHash,
ImplHash and primitive call obligation. Native comparison emission uses
this ordinary AST. The server independently decodes the ordinary
operands and reconstructs the reviewed adapter without reading named
source. It checks the exact prototype, target, selected primitive edge
and import fingerprint before reporting conditional correspondence.
The correspondence query binds both implementation identities, the
catalog digest and the new primitive obligation. A changed builtin
publication or retained interface invalidates the correspondence. The
historical approval still identifies the reviewed adapter bytes. A
workspace can store the ordinary candidate and its obligation after
replaying the selected builtin and correspondence. The candidate still
fails the published FUNCTIONS gate.

The correspondence also derives a conditional transfer model for the
ordinary implementation. The checker reads the signed errno interval,
success cap and successful-read frame from the approved registry entry.
It checks that the ordinary buffer and extent operands name the same
prototype parameters and use the same access mode. The proof query
commits to that model as well as the exact primitive obligation. The
native comparison checks equality with the prior reviewed-adapter
model and tests observed results and read suffix bytes against the
ordinary model. A write has no successful-read frame in this model.

```mermaid
flowchart LR
    Source["Named source and dependent prototype"] --> Operands["Typed ABI operand vector"]
    Operands --> Compare["Compare reconstructed adapter bytes"]
    Operands --> Ordinary["Encode an ordinary returning call with scoped operands"]
    Binding["Exact selected builtin"] --> Diagnostic["ABI correspondence diagnostic"]
    Compare --> Diagnostic
    Ordinary --> Probe["Native package lowering and compilation at O0 and O3"]
    Ordinary --> Review["Reconstruct and match the reviewed adapter"]
    Binding --> Review
    Review --> Diagnostic
    Compare --> Probe
    Binding --> Probe
    Probe --> Replay["Check captured result and read suffix"]
    Query["Exact resolved caller query and conditional outcome"] --> Replay
```

The native package lowerer starts from the comparison caller export,
emits both reached wrappers and the selected builtin, and returns the
call edges it emitted. An isolated test supplies the reviewed byte-transfer
comparisons to the lowerer. It checks the emitted edges against authoring
and assumption evidence and refuses a missing publication fingerprint.
The dependent-call fixture recompiles the selected builtin in the same
translation unit. The archived-wrapper fixture links the library built
from the cold builtin import and exercises that artifact separately.
The native wrappers carry the signed syscall word in the success branch
of the compiler's checked result. For example, `-9` is an observed raw
errno word inside that branch. The dependent forwarder propagates the
checked result from its selected callee.
The wrapper emitter consumes the typed operands and lends the slice
only for the selected call. It checks the requested extent at the Rust
entry boundary. The independent operand test fixes the expected register
order and refuses a changed operation number, buffer role, extent or
nonzero padding. The diagnostic and native comparison establish
translation correspondence for their inputs. Outcome and frame evidence
still comes from the exact approved catalog and the caller's verified
entry capabilities. The diagram was checked against the code. GitHub
rendering was not checked.

| Operation | Number | Buffer role | Count and frame |
| --- | --- | --- | --- |
| `read` | 0 | Exclusive writable buffer for this call | A successful return is at most `min(count, MAX_RW_COUNT)`. The existing read model writes the returned prefix and preserves the remaining bytes. |
| `write` | 1 | Shared initialized readable buffer for this call | The same count bound applies to success. The source buffer is read-only for the transfer. |

## Assumption and admission boundary

The historical rules assume the pinned Linux kernel behavior on native
x86-64 with no return interposition. Those kernel and environment
assumptions remain assumptions. The comparison checks operand and
identity correspondence for each candidate. The owner's approval is
bound to the exact catalog, candidate identities and primitive pin.
The server matches the candidate against the catalog digest, canonical
body, signature, contract, exact builtin VersionHash and ImplHash, and
the reviewed builtin publication's empty import map. Authoring and
native comparison use the same target binding and import fingerprint
to derive the primitive call-compatibility obligation.
The authoring diagnostic includes the matching catalog digest when these
identities agree. Unified conditional transfer evidence requires that
match even when the call obligation has been regenerated. Changing the
builtin version or import map invalidates the applicability of the
reviewed assumption.
The general route must still verify the dependent result bound and
buffer frame for the resolved provider.

For an eight-byte request, success six fits the historical model and
success nine falls outside it. A result of six accompanied by a write
to byte index six also falls outside the read frame. The existing MCP
controls reject an unregistered replacement that returns nine even
with the correct scalar signature. The O0 and O3 dependent-call test
captures five observations as JSON on the subprocess's standard output.
Each carries the resolved call query hash, request size, signed result
and eight buffer bytes before and after the call. A separate socket
fixture checks transferred bytes and expected results. The test replays
the observed counts and successful read suffix against the substituted
conditional outcome, and rejects traces moved to another call or edited
to exceed the count, errno range or frame. It applies the read frame
only on success. The write trace checks the result bound. These bounded
observations complement the approved assumptions and do not constitute
general kernel evidence.

## Approved catalog

The current digest is
`0d395dec669cc85e2b8cad35177340c53a4eb21149cffe29924253d5d04b8652`
and the packet records `approved` for its catalog and `comparison_only`
for its candidate adapter rows. The verifier trusts this exact digest.
The production catalog loader rejects a missing entry, a substituted
primitive or a changed result bound. The original decision input remains
available at its [pinned revision](https://github.com/aivibeflow/LLMLang/blob/47155005eabba868f90ff2925b757e38f3389cdc/draft/reports/implementation-073-075-linux-transfer-review.md).

`proposed_catalog.digest` is the lowercase SHA-256 digest of the
compact sorted-key ADR-059 JSON catalog. The catalog header retains the
historical ABI sources, kernel revision and environment assumptions.
The two entries change their wrapper and primitive pins to the active
comparison identities and carry no legacy builtin aliases. The
`contract_rules` map is keyed by `contract_hash:rule_hash` and carries
the exact re-keyed facts. The `contracts` map is keyed by
`contract_hash` and contains one function contract per rule. The
`status` field records the exact digest's approval. The external verifier
recomputes the candidate signature,
body, implementation, rule, contract and catalog identities from the
historical snapshot and the independently checked projection.

## Descriptor operations

The owner extended approval to the descriptor operations needed by
Linux I/O. The four-entry catalog has digest
`1f16d13be3423b745dc8c413725f4d5fdde788346f16605c20f75fb2ea1fb1c7`.
It carries the same kernel revision, target and no-interposition premise,
with the same exact raw builtin. The active result is `I64`. The comparison
preserves the archived ABI operand types, ordering and zero padding.

| Operation | Linux number | Scope of the recorded assumption | Unified implementation |
| --- | --- | --- | --- |
| `open` | 2 | Descriptor result, recorded errors and file effects | `a35d312a…` |
| `close` | 3 | Status and descriptor release effect, including the recorded error qualifications | `f4ac0387…` |
| `fcntl` | 72 | The historical command groups and their documented constraints, including `F_DUPFD_CLOEXEC` and `F_GETFL` | `b0e10b34…` |
| `openat` | 257 | Descriptor result, recorded errors and file effects with the original directory descriptor operand | `2534e4aa…` |

The machine-readable packet records the complete implementation and
signature identities and the exact re-keyed rule keys. Its independent
checker reconstructs every rule from the historical facts and the
verified ABI projection. The Rust gate rejects a change to the approved
`fcntl` command membership. Command selection, provider correspondence,
resource lifetimes and caller proofs require their respective checks.

The exact six-entry union has digest
`269d4ad89de945f181888db1cfa0b006ea045d2048fa04b3c4fc814978606998`.
The production catalog loader verifies the two groups and the union.
The larger 358-entry comparison catalog, dedicated continuations and
platforms outside native Linux x86-64 remain outside this approval.

## Reproduction

Run the exact-package replay and regenerate the packet beside the
independently checked 358-row comparison.

```sh
LLMLANG_LINUX_TRANSFER_REVIEW=/tmp/linux-transfer-review.json \
LLMLANG_SYSCALL_PROJECTION_REPORT=/tmp/syscall-projections.json \
cargo test --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --lib \
  all_shipped_syscall_consumers_agree_with_the_registered_boundaries

python3 tools/check_syscall_projections.py /tmp/syscall-projections.json \
  --transfer-review /tmp/linux-transfer-review.json
python3 -m json.tool --sort-keys /tmp/linux-transfer-review.json > /tmp/linux-transfer-review.pretty.json
cmp /tmp/linux-transfer-review.pretty.json draft/reports/implementation-073-075-linux-transfer-review.json
```

Record codec, exact pin and Linux controls are in
[active_linux_io_boundary_e2e.py](../build/server/tests/active_linux_io_boundary_e2e.py)
and [unified_named_syscall_e2e.py](../build/server/tests/unified_named_syscall_e2e.py).

## Open read_exact prefix frame on returning errors

This follow-up concerns the exact Linux x86-64 read selected by the current
`read_exact` candidate. The approved catalog above supplies the writable
request precondition, the signed result domain and a successful frame for
in-bounds bytes of the passed destination. It supplies no negative-result
frame. The [adapter replay](../src/server/dependent_syscall.rs) carries those
facts through the selected syscall. The [stdlib replay](../src/server/read_prefix.rs)
checks the same destination and length, short-circuits InvalidAccess and
EmptyRequest before entering the syscall, and maps raw `-4` to Interrupted.
The [staged candidate](../src/server/read_exact_staged_plan.rs) proves that
the exclusive loan covers `dst[p..L]` at cursor `p` and retries Interrupted
at the same numeric cursor. An exclusive loan identifies the permitted
operand and its lifetime. Raw writes and retention require provider
correspondence.

For prefix preservation on a returned error, the additional fact is
`dst'[0..p] = dst[0..p]`. A sufficient transferable premise would preserve
caller-owned bytes outside the exact supplied writable range. It can leave
all bytes inside that range unspecified on an error and allow distinct
effects on descriptor state. An induction over the complete loop would
need outside-loan preservation on successful and zero returns as well.
The current successful suffix fact concerns indices within the loan.

At the upstream revision cited by the approved packet,
`adc218676eef25575469234709c2d87185ca223a`, the
[x86-64 table selects `sys_read` for syscall 0](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/syscalls/syscall_64.tbl#L12).
The [syscall body reaches `ksys_read`](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/read_write.c#L701-L723).
[`vfs_read`](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/read_write.c#L549-L578)
checks the range, caps the count, and dispatches through the selected
file operations. The [synchronous iterator path](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/read_write.c#L478-L492)
starts at the supplied pointer with that count. The
[UBUF iterator](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/iov_iter.h#L21-L35)
[limits each step](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/iov_iter.h#L290-L302)
to the remaining extent and advances by the copied count. Its
[user-copy step](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/lib/iov_iter.c#L16-L28)
uses the [per-copy raw access rule](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/uaccess.h#L49-L71),
which confines that copy's stores even on a partial return. The
[pipe example](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/pipe.c#L305-L335)
passes a bounded iterator to its copy and can report EFAULT after an
incomplete copy. Its [interruptible wait](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/pipe.c#L384-L391)
has a separate internal restart result. These source observations cover
the named sites. Reachability of a particular error under LLMLang's valid
loan still needs a proof. The raw copy's residual and a syscall's returned
result describe different boundaries.

```mermaid
flowchart LR
  L["Exact live suffix and count"] --> S["Selected copy sites"]
  S --> C["Per-copy destination bound"]
  C -. "Requires complete effect trace" .-> F["Outside-loan preservation on all selected returns"]
```

An all-return frame would require coverage of the selected file kinds,
legacy `read` and `read_iter` targets, reachable indirect callbacks,
architecture copy and fault paths, and any deferred or device-mediated
writes. The proof would also need the actual same allocation,
noninterfering concurrent and signal-handler writes, and the absence of
retained foreign access after return. One pipe path cannot resolve the
ordinary interface's unrestricted descriptor set. The bounded
[RT-10 interruption observation](../../research/runtime-and-systems/RT-10/RT-10-POSIX-READ-INTERRUPTION.md)
and the scoped [CF-008 assumptions](../../research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/cases/CF-008-linux-pipe-transfer.md)
are separate evidence. This source review leaves the broader frame open.
