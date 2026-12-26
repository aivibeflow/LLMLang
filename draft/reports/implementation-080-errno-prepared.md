# Linux errno storage before the first selector call

Base `860533aba5be5cc1c0f17aefc167d721125218d3`.
[ADR-053](../adr/053-threads-coroutines-and-local-storage.md#L246) requires
lookup without lazy heap allocation or a scheduler transition.
The prelinked path had storage before the first provider call in this
experiment. The late-load path used malloc on first lookup. **Neither
observation discharges the restricted execution requirement.**

## Checked boundary

[Pointer-origin verification](../src/server/pointer_origin.rs) previously
matched a subset of each slot model and copied the supplied assumption
hash. The unified adapter also compared hashes to its selected plan.
The shared origin checker now independently requires one matching primitive
row per role with the caller edge, the selected primitive's exact operation and provided
contract, and the complete registered model. It recomputes the primitive
identity for Linux x86-64 using the live runtime digest, implementation,
language and registry. It rejects stale evidence, a substituted VERIFIED
status and extra claims even when the modified model is rehashed.

The [registered model](../src/library/primitive.rs#L87) assumes an initialized,
address-stable C int for the current OS thread. It says nothing about
when storage materializes. The task slot remains nullable and scoped to
its own interval. Verified origin establishes which slot is returned
under those premises. It establishes neither their existence at entry
nor absence of blocking. [Native lowering](../src/server/native.rs#L6218)
excludes libc errno from the closed scalar runtime required by
[only_features](../src/server/dependency_upgrade/effects.rs#L488).

Both stores reproduced the [previous exact receipt](implementation-080-errno-tls.json)
including the platform pins, public queries, selected contexts, Rust
source and C header hashes. The maintained libc selection still has no
direct C exports. The independent observer uses the seven existing Linux
bindings. Its 14 forwarding obligations remain conditional. For each
caller the harness also rejected an added allocation-free predicate,
nonblocking predicate and empty only_features allowance. The first two
are negative examples of unsupported promises. No new effect syntax or
runtime authorization was introduced.

## Unchecked Linux observations

The earlier linked witness touched the slot before sampling loader state.
[This probe](../../tools/bootstrap/errno_prepared_witness.c) uses DT_NEEDED
without calling the provider first. Two workers start before dlopen of the
observer and two after. Each samples RTLD_DI_TLS_DATA, counts visible
malloc calls around the first selector, checks initial zero and distinct
live addresses, then checks the same owner, slot and value 64 times.
Preparation is outside that interval. Missing storage, a different block,
a wrong slot and a changed value fail the private check. A real failing
dup still produces -1 and EBADF outside the interval.

| Linux x86-64 glibc 2.41, both stores and optimization levels | Workers | Block present initially | First selector malloc calls | Repeated malloc calls |
| --- | ---: | ---: | ---: | ---: |
| Prelinked provider | 16 | 16 | 0 | 0 |
| Late-loaded provider | 16 | 0 | 16 | 0 |

[Rows per store](implementation-080-errno-prepared.json) contain block
presence, first malloc count and repeated malloc count in worker order.
The first two rows of each group are the older threads. The executable
counts calls through its own malloc symbol and checks that instrumentation
with a positive control. Internal allocator paths, locks, loader changes
and scheduling are outside this observation. The 2,048 successful repeated
checks cannot justify a general effect. The existing TLS checks also ran
64 thread destructor observations and 16 injected fsync cases.

## Remaining decision

Ordinary hosted late loading remains available. Keep restricted entry
gated. Neither the existing selector nor the generated C ABI offers a
recoverable TLS allocation failure. The private check can decline a missing
block before touching it. It cannot turn loader failure into an errno
return. No allocation failure was forced inside that infallible path.

1. For a restricted prelinked route, require an approved startup and
   loader model guaranteeing the exact companion and initialized storage
   on each eligible thread before entry. Also establish that subsequent
   lookups cannot allocate or switch even after loader changes. DT_NEEDED
   alone is insufficient.
2. If late loading must support restricted entry, first decide who owns a
   fallible thread preparation and admission step, when its evidence expires
   and how the host declines entry when storage is unavailable. Keep this
   separate from the existing C accessor. The private probe grants no
   foreign pointer or lifetime authority.

## Reproduce

Use the [hosted test prerequisites](implementation-080-errno-tls.md#reproduce)
with GNU libc and an executable-local malloc observer. Seven focused Rust
tests passed. Each store ran ordinary apply, verify, commit, Git restoration,
exact build replay and stale receipt controls.

```sh
manifest=draft/build/server/Cargo.toml
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path "$manifest" --features unified-conformance --bin llmlang-server
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path "$manifest" --features unified-conformance --lib -- errno_slot_evidence errno_adapter::tests scalar_descriptor_vectors portable_binding_does_not_expand exact_observation_receipt_identity mixed_native_receipts
out=$(mktemp -d)
for store in file sqlite
do
  PYTHONPATH=draft/build/server/tests:tools/bootstrap python3 -Bu tools/bootstrap/check_errno_tls.py draft/build/server/target/debug/llmlang-server "$out/$store" "$store"
  cmp "$out/$store/receipt.json" draft/reports/implementation-080-errno-tls.json
  cmp "$out/$store/preparation.json" draft/reports/implementation-080-errno-prepared.json
done
```
