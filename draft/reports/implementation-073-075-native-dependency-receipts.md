# Native dependency receipts through publication

Focused Linux x86-64 evidence for U133, U055, U027 and U052.
Base `368222b31906ad703cbfd02cc66d55cf91d5bf63`.
Implementation `4096a9348a8e395b41cfb9169610a3c01bf7bbee`.
This extends the [typed callback checks](implementation-073-075-native-callbacks.md).
It leaves publication identity, archived bytes and scalar dependency
upgrade rules unchanged.

## How to request and replay the check

On an ordinary unified workspace with C exports, include the following
object as `native_candidate` alongside `workspace_id` and `expected_revision`
on `verify_workspace`.

```json
{"target":"linux-x86_64","artifact_kind":"c_shared","optimize":false}
```

Check `report.ok`, inspect the assumptions, and retain the full
`native_candidate.build_inputs` from that verification. Commit the same
revision. After a restart, use the three options above plus `package_name`
and that object as `expected_build_inputs` on `build_package`.
The receipt comes from the candidate before publication. No successful
build is needed to obtain the expected value. Partial checks such as
`expected_native_resolutions` check only the specified portion.

The [common build path](../src/server/lib.rs) resolves the selected export
closure, lowers it, computes the header and stages the exact static and
shared providers for architecture, symbol and linkability checks.
Candidate mode stops before compiling the generated Rust or publishing
any output. The daemon records the request and checked inputs for the
revision. Commit repeats the check, including after restoring the
workspace. A failed dependency recheck cannot overwrite the preceding
candidate. Changed inputs require a successful new verification. Without
a candidate request, the existing declaration-only workflow still permits
publication before installing a native library.

The [receipt](../src/server/publication_storage.rs) includes the target,
optimization, runtime, package and binding selections, transitive
import pins, selected native implementations, layouts, ABI, provider
identities and generated Rust digest. Unified Linux C builds also bind
the generated header digest, verbose Rust compiler version and the
hashes of the launcher and sysroot compiler. The build repeats the
compiler fingerprint check before publishing the outputs. Older complete
C receipts missing these inputs are stale. Regenerate a candidate to
obtain current inputs. No migration of an old digest is implied.

`INPUTS_CHECKED` applies to this input selection. Foreign behavior
remains `ASSUMED`. The built output still reports
`verification_status: "unchecked"`. A matching receipt cannot establish
C behavior, validate an arbitrary address, prove compiler correctness,
or make a build reproducible across arbitrary tool environments.

## Evidence and controls

The [in-process lifecycle fixture](../src/server/native_dependency_tests.rs)
uses a single logical library and symbol, two import policies, a native
package relay and an exporting client. A raw typed function pointer
and integer are forwarded by value. The [relay check](../src/server/foreign_tail.rs)
recomputes each hop's exact selected binding, owner, version, prototype,
rule-free contract and compatibility obligation. It rejects cycles and
checks the layout closure before following the next edge. The leaf
supplies the native resolution and external premise. Each program
resolves its own declared slot.

| Check | Observation |
| --- | --- |
| Same symbol in both policies | For input 10 and a doubling callback the compiled caller observes 23 via the archive and 27 via the shared object. |
| Separate export closures | Each single-export candidate succeeds with only its own provider installed. Adding the unused form without the symbol leaves the selected receipt intact. Both C callers observe 33. |
| Transitive selection | The client receipt contains client → relay and relay → vendor. Native owners are the exact vendor version. Independently hashed provider bytes match both resolutions. |
| Provider availability | Removing either required form or its own function symbol refuses the candidate even when the other form defines that symbol. |
| Machine and target | A shared object with an AArch64 ELF machine tag fails Linux selection. The Darwin binding walk selects its distinct library. Linux ignores that absent provider. A Darwin C candidate is refused. |
| Changed selection | Replacing a valid archive between verification and commit fails after restart. A missing transitive shared provider followed by different valid bytes cannot pass commit against the prior selection. Restoring the originals succeeds. |
| Replay mutation | Forged header, generated source, compiler version or digest, target, transitive pin, policy and callback convention fail full replay. Replacing the selected shared bytes leaves the previous output usable after rejection. |
| Aggregate callback | The [nested Frame fixture](../src/server/foreign_tail_tests.rs) checks that candidate and verification resolutions agree, replays from a reopened store and refuses an altered callback-only layout. |

The [HTTP test](../build/server/tests/native_candidate_e2e.py) uses separate
daemon processes and private file and SQLite stores. It hashes the
selected shared provider, generated C header and both compiler files
independently. A changed launcher with identical version output blocks
commit. A restored launcher permits commit and exact cold build. A
separate version-reporting change blocks replay, leaving the existing
artifact intact. The C caller compiled with O3 observes 16 for input 7
and an increment callback. No Darwin artifact is executed.

## Limits

This is a scoped U133 result. Candidate generation covers Linux x86-64
C shared exports. Transitive relays use ordered or permuted direct
by-value operands. A new trampoline or borrowed-copy site still needs
a direct foreign boundary. General calls, state invariants, retained
loans, new calling conventions and foreign ownership transfer remain
outside the check. The compiler probes do not inventory every linker,
SDK, sysroot library, environment variable or runtime-loaded dependency.
They assume stable tools during execution and do not authenticate the
host. No whole-catalog readiness or cross-platform conclusion follows.

## Reproduction

Run from `draft/build/server` with the locked dependencies cached and
the Linux compiler, linker and binary utilities installed.

```sh
CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked --lib -- \
  native_dependency:: typed_foreign_tail_nested_aggregate unified_callback_export \
  unified_shared_provider_is_bound unified_foreign_declaration unified_native:: \
  unified_build_receipt_records unified_archive_staging unified_transitive_foreign \
  linux_shared_imports abi_evidence_is_canonical a_foreign_declaration_migrates \
  unified_build_replays_only_the_exact active_darwin_build native_static_mcp --test-threads=4
CARGO_PROFILE_DEV_DEBUG=0 cargo build --features unified-conformance --offline --locked --bin llmlang-server
python3 tests/native_candidate_e2e.py target/debug/llmlang-server
```

The focused Rust run passed 27 tests with 713 filtered out and none ignored.
The HTTP test passed for both stores. The run used rustc 1.85.1 and GCC 14.2.0.
