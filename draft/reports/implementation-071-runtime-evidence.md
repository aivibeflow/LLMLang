# Evidence for the fixed pinned experiment and hosted completion

Based on `56fff0579b2bad96c9d0c8a89d41129565d7e9ea` on Linux x86-64.
This is a verification regression test for the existing scope of
[ADR-040](../adr/040-native-primitive-contracts.md) and the
[fixed placement experiment](implementation-071-fixed-placement.md).

## A stale reviewed input

The baseline failed verification of the ordinary unified `waits` caller
with “hosted completion protocol differs from the reviewed local-task
source”. The reviewed queue wrapper digest still selected the constructor
before fixed batch admission closed. Comparing the complete ordered
token strings from `completion_protocol/synchronization.rs::wrappers`
against `84b0e9835590d2c368be1db48dc98ab747dbbdbd` gave exactly two
changes in `Queue::with_cpu_clock`. Its by-value state parameter became
mutable and it executes `state.preparing_batch = false` before publishing
the queue. At that point it owns the State exclusively. The assignment
cannot invoke callbacks or acquire a lock. It leaves registration,
unlock, notification, wake order and waiter ownership unchanged.

The exact wrapper digest moved from
`4a42c0a76c8dd17d4bffca18d132aab1da2f7c66f3041912b72d49a3da1420bc`
to `751af3d5238695e0823c7fc3f7922eb40b8ff518be653c2b40feeed05f1964b0`.
The verifier and independent queue oracle pin the new value. Reopening
batch preparation must fail even if the five region predicates still pass.
The model contains these regions, so its hash and the affected protocol
bindings must be recomputed. The old digest is never accepted as an alias.

## What each check binds

* `primitive_contracts.rs` hashes the v3 domain and the 16 ordered source
  strings. The exact result for this runtime is
  `sha256:eb137f61ca731bf145236cd9c6b3a87325f413c6c545b50ec0914333f9803360`.
  The scoped boundary additionally binds its schema, target, provider
  implementation, this digest, issuing language and component registry
  and primitive contract. The caller's required hash and compatibility
  context are in its attached call rows. Historical seven-file v3
  evidence requires the issuing toolchain and exact list.
* Unified `completion_protocol::selected` reconstructs each supported
  registration and checks status, target, contract and runtime. Its
  binding covers the profile, selected source and model, operation,
  arity, target, implementation, runtime and primitive contract identity.
  The reviewed syntax includes heavy selection, reservation, settlement,
  discard after handoff and quantum logic. Its scope is the selected
  local-pair operations. Ordinary legacy provider rows make no such
  protocol claim. Hosted implementation correspondence remains ASSUMED.
* `native/scheduling.rs` hashes the source scheduling domain, program,
  dependencies, scope, target, selected compatibility obligations in key
  order, issuing server image digest and projected function rows.
  `verification_runs::server_digest` reads the running image via
  `/proc/self/exe` on Linux. A rebuilt image affects scheduling and
  verification toolchain context. Editing an unused checkout cannot
  change the server already running. Commit compares successful stored
  scheduling evidence to recomputed evidence before accepting the edit.
* The placement pass is compiled into the server. `native.rs` emits
  `heavy_policy.rs` for explicit heavy policy and
  `native_fiber_stack.rs` for stackful execution. The legacy countdown
  build compiles fresh. Unified `publication_storage.rs` also records
  generated source SHA-256, compiler version, selected inputs and heavy
  options when applicable. Neither source scheduling nor the legacy
  artifact path authenticates a final native image. Native is UNCHECKED.

## Focused replay

Run in a clean Linux x86-64 checkout with the server test Python
environment (including Z3), locked Cargo dependencies available offline
and rustc. Use a fresh output directory. The builder archives HEAD,
edits only temporary copies, and restores the input after each build.

```sh
cd draft/build/server
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=128 cargo test --locked --offline --features unified-conformance --lib completion_protocol::tests
cd tests
out=$(mktemp -d)/variants
python3 -B heavy_runtime_variants.py "$out"
PYTHONPATH=.:.. python3 -B heavy_runtime_evidence.py "$out"
```

The test can also take a single baseline binary for a shorter replay.
The default fiber test authors the existing application anew. Fresh run
history can give a different snapshot. To replay the frozen application
instead, pass a second argument naming a JSON list of the original
builtin, libc and pinned_fiber commit replies with accessible
`package_path` and `snapshot_id`. The frozen application used here was
`afabcfa5cb0928fbb1b52a1616454b35d18a0adfa87e9e24afa263b06be4fad6`.
No archive is rewritten. Each imported identity is compared to its
own input.

The independent observer reconstructs the three scoped primitive hash
domains, checks each attached call against the published obligations
and hashes the entire selected scheduling graph. The archived case
has 36 projected functions, 117 compatibility obligations including
four from dependencies, and 37 ASSUMED boundaries with 79 attached
calls. The countdown has eight compatibility obligations and six
boundaries. The observer rejects a substituted image digest, runtime
digest or primitive model. These checks are test assertions.

| Single changed input | Expected observation |
| --- | --- |
| README only | Same executable, source, provider rows and scheduling context |
| Inert placement witness | Different emitted launch and scheduling context |
| Policy comment | Different explicit policy source, identical implicit source |
| Stack assembly comment | Different stackful source and scheduling context |
| Removed live grant insertion | Unified caller verification and commit refused before native execution |
| Uniform quantum 100000 to 200000 ns | Distinct emitted source and path, unchanged source verification |

## Observed on File and SQLite

All 11 focused Rust protocol tests passed. In each store the unified
caller had 17 conditional checks over nine ASSUMED provider bindings.
Both restored the same model
`c1b63b136066ed8ca149d50aae58e2f44451ace74ed0a8107f0c3a044311f78f`
after the invalid server rejected verification and commit. This tests
the reviewed local pair model independently of the pinned experiment.
A forged generated-source digest failed the unified build with
`MissingDependency` and left its previous executable intact.

In the frozen replay, the prior checkpoint's scheduling context
`5efdad40ba744b780c3bb3aeb09d1809a900809a1a4192cf22dd8fd2e7c5a43d`
changed to
`07a838d31540f3153252dcb94dabd1cb68fbae8e07c7f41f521fa83124e30284`
for the test binary
`21f898e0e4b9c5fec339b2fb06e68a85d7180e47c811fd4714b4c50510696f40`.
All 37 provider rows, 79 calls and 36 projected functions remained
identical. The exact executable digest can vary with build environment.

Across stores, six stale countdown commits failed on changed compiled
inputs. The uniform source digests began with `8c7bdafb7de5` for baseline
and documentation, `50bb276c3f12` for placement, `b1ebe15fbfde` for
policy and `6a5640cacb39` for stack. Implicit-policy output was identical
across the policy comment edit. Eighteen legacy builds rejected attempted
unified input replay before invoking the recording compiler. Both stores
recompiled a damaged local image before running it. This demonstrates
regeneration only. The 18 countdown executions and two ordinary unified
executions are Linux UNCHECKED observations.

## Decision only if direct native attestation is wanted

Keep v3 intact. To require a direct claim about those additional bytes,
approve a separate versioned companion receipt for the selected build.
Its canonical input would bind the exact scheduling context and provider
identities to an ordered list of consumed source roles, paths and byte
digests (stack module when stackful, placement pass when selected,
policy module when emitted), with explicit absence for inactive roles.
Include the selected export, mode, policy and effective quantum, target,
compiler and linker identities and flags, generated source and final
image digest. Verify it against the current build before any claim of
image equivalence. Missing inputs, a differing digest or a v3 receipt
alone could never establish that claim. Existing package and primitive
identities would remain unchanged. Historical builds would need fresh
evidence for the new claim. No version, native trust, scheduling bound,
edition or public heavy interface is adopted here.
