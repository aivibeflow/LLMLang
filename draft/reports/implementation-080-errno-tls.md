# Hosted errno on existing Linux threads

Base `fbf1074c07ba40f9e76daf80680dc3fc1ca693fb`. The
[maintained selection](implementation-080-linux-descriptors.json) passed
ordinary File and SQLite verification, build and Git recovery. The
[fixture receipt](implementation-080-errno-tls.json) matched byte for byte.
The seven C signatures and thread isolation behaved as expected in these
runs. **Allocation-free lookup after late load remains open** under
[ADR-053](../adr/053-threads-coroutines-and-local-storage.md#L246).

## What is selected

The publication named libc has no selected C exports. Direct export of
the errno accessor and close failed ordinary binding validation in
[lib.rs](../src/server/lib.rs#L1616). The independent observer fixture
adds seven Linux x86-64 System V C exports to the
[public forwarding bodies](implementation-080-public-errno-calls.md).
It retains the original libc, syscalls and builtin pins. The header has no
errno pointer accessor. The private C witness observes the context
companion directly, within the owning live thread only.

The seven body and seven refinement checks consume the exact public
predicates and retain PROVED_UNDER_ASSUMPTION. Separately, the maintained
libc report has 20 conditional checks and 20 verified pointer origins
across the seven adapters and location, get and set. The two slot primitives
remain ASSUMED. The OS-thread slot is non-null, initialized and stable for
that thread. The nullable task slot takes priority during its active
interval. These are required premises. The witness never installs a task.
No conclusion about FLS migration follows.

## Storage and ABI

* [Hosted Rust library output](../src/server/native_errno.rs) uses private
  const-initialized TLS. [Hosted shared output](../src/server/native.rs#L6466)
  instead links the [context companion](../src/server/native_errno_provider.rs).
  It uses a zeroed thread-local C int and an initially null task pointer.
  [Adapter lowering](../src/server/errno_adapter.rs) selects these slots.
  Raw errors from -4095 to -1 write the positive code and return -1.
  Success leaves the slot unchanged.
* [C wrapping](../src/server/c_abi.rs#L1202) derives prototypes and the
  synchronous calling convention from the selected signatures. The
  witness uses the exact generated types, including unsigned 32-bit mode,
  signed 64-bit length, and signed 64-bit seek offset and return. Both
  levels passed all seven operations including a seek above 2^33.
* [Independent startup](../src/server/native_errno_start.rs) initializes
  the self pointer and zero before ARCH_SET_FS. Its selector reads FS:0
  and has no installed task. It is outside this hosted run. The older
  [origin fixture](../build/server/tests/libc_errno_origins_target.py)
  uses a separate snapshot profile.
* The check reconstructs the ordered [primitive runtime digest](../src/server/primitive_contracts.rs#L148)
  from 16 files and compares the current proof packet. An exploratory
  change to native.rs invalidated the stored call obligations at import
  on both stores and was reverted. No runtime change or repin was needed.
  The companion SONAME uses the provider source SHA-256. It is checked
  against the response, companion DT_SONAME and consumer DT_NEEDED.
  It does not authenticate arbitrary loaded binaries. The consumer source
  and header have separate build-input hashes. Stale source, header and
  provider binding controls failed. A wrong-width C alias and a scalar
  disguised as the reserved location symbol failed admission.

## Linux observations only

On glibc 2.41 with rustc 1.85.1, both optimization load orders ran with
and without a prelinked context, on each store. Each process ran two
waves of four pthreads. Two workers started before the first dlopen.
All 64 worker cleanups checked the live slot from a pthread key destructor.
The witness joined before unloading and used no expired pointer. It
checked distinct simultaneous addresses, initial zero, explicit clearing,
success preservation, errors, and the remaining consumer after releasing
one handle. Sixteen separate fsync injections covered 0, -1, -4 and -4095.
Native status is unchecked throughout.

In each late-load run RTLD_DI_TLS_DATA reported no provider block for
8/8 workers before first lookup and a block afterward. In each linked run
the executable had already touched the provider on each worker. All eight
retained that address and value across entry to the shared consumer.
The provider's thread accessor calls __tls_get_addr on this build. These
measurements establish first-use materialization here, without identifying
the allocator. A Rust const initializer alone cannot establish that the
loader never allocates on lookup. Broader admission needs evidence of
preinitialized storage for every eligible thread before lookup, including
threads already running when the companion arrives, or a separately
approved restriction on loader arrangements. No loader restriction,
foreign pointer right or replacement libc ABI is introduced here.

## Reproduce

Use Linux x86-64 GNU, Rust, Python with z3-solver, Git, cc, readelf and
strace with injection support from the repository root.

```sh
manifest=draft/build/server/Cargo.toml
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path "$manifest" --features unified-conformance --bin llmlang-server
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path "$manifest" --features unified-conformance --lib -- errno_adapter::tests scalar_descriptor_vectors portable_binding_does_not_expand exact_observation_receipt_identity mixed_native_receipts
out=$(mktemp -d)
for store in file sqlite
do
  PYTHONPATH=draft/build/server/tests:tools/bootstrap python3 -Bu tools/bootstrap/check_errno_tls.py draft/build/server/target/debug/llmlang-server "$out/$store" "$store"
  cmp "$out/$store/receipt.json" draft/reports/implementation-080-errno-tls.json
done
objdump -d --disassemble=__llmlang_context_v1_thread_errno_slot "$out"/file/recover/artifacts/libllmlang_context*.so
```
