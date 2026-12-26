# Linux wrapper and libc recovery

Starting at f6b05a21305c043eb2577448cfa7c178558ea1f9, the
[closure runner](../../tools/bootstrap/check_linux_libc_closure.py)
published three additional private scalar implementations with the six
Linux libc functions. The [packet](implementation-080-linux-residuals.json)
names every residual operation. No new syscall boundary was authorized.

## Publication and recovery

The private functions decide pthread creation input status, join failure
status and whether a successful join should store an output. The runner
stages each original total scalar body with its original contract using
ordinary workspace operations. The unified bodies and implementation
hashes differ from their historical records. All three survive cold
recovery without probe interfaces. They establish no thread, callback
or address lifetime property.

The published selection stays at libc 4f379209. Under
[ADR-075](../adr/075-content-addressed-binding-versions.md), the unbound
helpers are outside the selected roots. A version check alone would
miss their absence. Each cold store checks the nine archived bodies,
recomputes their identities, verifies all three private proofs, checks
the six selected implementations and calls the six exports from the
emitted Linux library. The separate test bindings exercise 20 cases
at each of O0 and O3. They remain outside the combined publication.

The initial extended verification and both cold stores had two verdict
hits and three misses. Warm checks had five hits and zero misses,
including all six scalar body and refinement procedures. Ten errno
checks retained their conditional status and ten origin checks passed.
The runner compares the exact caller evidence before and after adding
helpers and after recovery. It rejects changed roles, errno calls,
targets, provider versions and expected binding inputs. A second builtin
publication retaining the raw implementation also failed the import gate.

The optional private consumer profile recovered 274 implementations
and 262 selected bindings across 13 packages on SQLite. All versions,
imports and native build inputs matched the
[271 implementation baseline](implementation-080-memory-native.md).
The three extra rows are private. The earlier profile remains available.
Runtime sources, launcher and libm pins and hardware review status are
unchanged. The separate MemoryReader and 41/42 Linux stdlib selections
were unaffected. Native status remains unchecked.

## Syscall review

The historical verifier reproduced 358 records, 355 bindings and 359
call obligations. The ordinary MCP run published the same nine
conditional wrappers and refused all 349 remaining proposals without
changing the workspace. Raw primitive selection alone cannot authorize
a new wrapper. [ADR-059](../adr/059-linux-syscall-result-domains.md)
requires matching implementation, provider, contract, ABI and approved
catalog. The historical AbiResult rows and the proposed I64 wrappers
have distinct identities.

The [checker](../../tools/bootstrap/review_linux_residuals.py) partitions
the residuals by outcome first, then operand requirements. This counts
each row once even when several obligations apply.

| Primary blocker | Rows | Evidence required in addition to exact catalog review |
| --- | ---: | --- |
| Scalar descriptor calls used by libc | 5 | Exact ordinary correspondence and errno conversion below |
| Other scalar tails | 79 | Operation-specific effects and returns, including pause's error-only domain |
| Integer address or context operations | 21 | Address-space, object lifetime or command-specific argument interpretation |
| Byte count | 3 | pread64, pwrite64 and getrandom need distinct operand positions or offsets and transfer frames |
| Other buffers | 22 | Eight counts are I32 or U64, thirteen also have other addresses, flistxattr has its own result and size-query behavior |
| C strings alone | 46 | NUL extent, stability and release for each path or string |
| Other pointers | 151 | 136 pointer forms and 15 also carrying strings need layout, direction, extent, alias and retention rules |
| Profiled commands | 10 | Exact selectors and group preconditions |
| Special control | 9 | Four contextual, two image replacement, two nonreturning and one fork case need their continuation models |
| Unbound dedicated | 3 | rt_sigreturn, vfork and uretprobe require dedicated adapters |

### Pending scalar descriptor group

Review the five-entry comparison catalog identified in the packet
under native Linux x86-64 without return interposition. Preserve the
pinned v6.12 declarations and effects. The checker derives proposed
ordinary AST, interface, implementation and raw call hashes from the
original register order, zero padding, extension widths and exact builtin
selection. It cross-checks the encoding against close, fcntl and lseek.
It also records an aggregate digest of the other 79 scalar preimages.
These are offline proposals. Current ordinary scoped ABI validation
does not accept them. Neither the packet nor native comparisons enter
the trusted registry.

For dup and dup3 the requested normal success range is 0 through
2147483647. For fsync, ftruncate and fchmod success is zero. All five
reserve raw errno words from -4095 through -1. Check U32 descriptor
conversion, signed I32 flags, signed I64 length and the U16 mode
conversion against the specific declarations. A later libc admission
must prove narrowing only on the success branch, return -1 and write
the negated errno on failure, and leave errno unchanged on success.
An arbitrary I64 cannot justify the historical raw-negative test.

### Fourteen remaining libc functions

Five require the scalar group above. Three use reviewed read, write
and openat wrappers but still lack the
[foreign loan premises](implementation-073-075-linux-foreign-loan-proposal.md).
Four more require both new providers and address proofs for pread,
pwrite, pipe2 and truncate. In particular pipe2 needs an exact two-I32
output and failure frame. The final two, pthread_create and pthread_join,
need the start, registration, claim and wait protocol, callback and
context lifetime, handle ownership and optional result store. Linux
File read_exact retains its all-return confinement, release and isolation
gate. No proof or control here discharges it.

## Reproduction

Use the unified-conformance server and the
[composed inputs](implementation-080-composed.md#reproduction).
Retain the same framing, numbers, launcher and refreshed stdio inputs.
Use fresh work paths. The projection test writes its historical report.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
LLMLANG_SYSCALL_PROJECTION_REPORT="$out/projection.json" cargo test --locked \
  --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib \
  all_shipped_syscall_consumers_agree_with_the_registered_boundaries
python3 -Bu tools/bootstrap/review_linux_providers.py "$out/projection.json" "$server" "$out/all.json"
python3 -Bu tools/bootstrap/check_linux_libc_closure.py "$server" "$root/file/catalog" "$out/private"
python3 -Bu tools/bootstrap/check_libc_decisions.py --server "$server"
compose raw raw_guard --base "$root"
compose consumers private_consumers --base "$root"
compose combined recover --previous "$previous" --store sqlite --stage0 "$stage0" \
  --refreshed "$out/refreshed/catalog"
python3 -Bu tools/bootstrap/review_linux_residuals.py "$out/projection.json" "$out/all.json" \
  "$out/private/libc.json" "$out/combined/recovery.json" "$out/residuals.json"
```
