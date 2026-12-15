# Linux x86-64 read and write transfer review

This review covers two ordinary-return adapters from the released
`syscalls` version 39. The [machine-readable review packet](implementation-073-075-linux-transfer-review.json)
pairs each historical rule, scope, signature and implementation with its
named unified body, typed projection, recomputed identities and exact
selected raw builtin. It is an input to an admission decision. The
current graph and storage gates still reject the unified adapters.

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

| Operation | Number | Buffer role | Count and frame |
| --- | --- | --- | --- |
| `read` | 0 | Exclusive writable buffer for this call | A successful return is at most `min(count, MAX_RW_COUNT)`. The existing read model writes the returned prefix and preserves the remaining bytes. |
| `write` | 1 | Shared initialized readable buffer for this call | The same count bound applies to success. The source buffer is read-only for the transfer. |

## Assumption and admission boundary

The historical rules assume the pinned Linux kernel behavior on native
x86-64 with no return interposition. Those kernel and environment
assumptions remain assumptions. The comparison proves the checked
operand and identity correspondence for each candidate. Authorizing
either candidate would additionally require an explicit unified
admission decision bound to the exact candidate and provider, with the
dependent result bound and buffer frame verified in that profile.

For an eight-byte request, success six fits the historical model and
success nine falls outside it. A result of six accompanied by a write
to byte index six also falls outside the read frame. The existing MCP
controls reject an unregistered replacement that returns nine even
with the correct scalar signature. The runtime checks observe short
read, unchanged suffix, EOF, negative errno, partial write and the
existing stdlib consumer. These checks complement the historical
conditional model.

## Reproduction

Run the exact-package replay and regenerate the packet beside the
independently checked 358-row comparison.

```sh
LLMLANG_LINUX_TRANSFER_REVIEW=/tmp/linux-transfer-review.json \
LLMLANG_SYSCALL_PROJECTION_REPORT=/tmp/syscall-projections.json \
cargo test --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --lib \
  all_shipped_syscall_consumers_agree_with_the_registered_boundaries

python3 tools/check_syscall_projections.py /tmp/syscall-projections.json
python3 -m json.tool --sort-keys /tmp/linux-transfer-review.json > /tmp/linux-transfer-review.pretty.json
cmp /tmp/linux-transfer-review.pretty.json draft/reports/implementation-073-075-linux-transfer-review.json
```

Record codec, exact pin and Linux controls are in
[active_linux_io_boundary_e2e.py](../build/server/tests/active_linux_io_boundary_e2e.py)
and [unified_named_syscall_e2e.py](../build/server/tests/unified_named_syscall_e2e.py).
