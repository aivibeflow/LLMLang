# Versioned native providers and their Linux prerequisites

U133 remains partial. This extends the [native lifecycle](implementation-133-native-lifecycle.md)
at `8c8ac85694636b63096ffc620f23ddd8f9b5b339`. The
[accepted resolver](../src/library/native_candidates.rs) consumes the
environment's exact version string. Neither a package pin nor the loader
name of a shared object establishes that version.

## Reporting a version

For a staged Linux x86-64 file under
`native-libraries/linux-x86_64`, place the existing serialized
`NativeArtifact` record beside the file, appending `.native.json` to its
full filename. For example, for `libexample.so`, write
`libexample.so.native.json` using the following fields and substitute
the file's actual lower-case SHA-256 digest.

```json
{
  "library": "example",
  "abi": "linux-x86_64-sysv",
  "form": "shared_library",
  "provenance": "staged",
  "version": "release-07",
  "identity": "<64 lowercase hexadecimal digits>"
}
```

Use `static_archive` for `libexample.a`. This is a local discovery input,
outside the package format. The environment asserts the version. The
[reader](../src/server/unified_native/inventory.rs) checks the other fields
against the selected location, target, form and bytes. Existing machine
and symbol checks still apply. A missing report leaves the version
unknown and cannot satisfy a version pin. A malformed or contradictory
report fails discovery. No release is inferred from a filename, SONAME,
ELF symbol version or request. No new version ordering or fallback rule
is introduced. Raw metadata bytes contribute `metadata_sha256` to the
selection and are rechecked during staging.

## Supported closure

The versioned archive route checks the undefined symbols remaining after
extracting the selected objects and their internal prerequisites. External
requirements in those members fail closed. Existing unversioned archive
handling remains unchanged.

The [Linux shared route](../src/server/unified_native.rs) records
`shared_inventory` in the native resolution. The root's identity, linkage,
policy, target, symbol and ABI remain in the enclosing receipt. Its
inventory includes ordered DT_NEEDED edges, strong requirements with
their ELF types, and optional weak references. Every reachable dependency
has its own requirements, origin and SHA-256. Dependencies share the
root's ELF64 little-endian x86-64 shared-object profile.

* Private edges must literally name
  `$ORIGIN/libllmlang_native_<sha256>.so`. The sibling's bytes must match
  its name. The server copies and rechecks every private companion in the
  build directory, then publishes those files together with the root
  before exposing the consumer. Private strong requirements must resolve
  to ordinary functions within the requesting object's own closure.
* For `libc.so.6` and `ld-linux-x86-64.so.2`, the GNU C toolchain's
  canonical file must agree with a mapping of the hosted server process.
  Their hashes and symbol dependencies are recorded when reached.
* Other bare names, arbitrary paths, search paths, filter and audit
  redirects, ambiguous strong definitions and missing requirements are
  refused. The linker still probes the selected inputs without running
  the provider. A failed check cannot select a different profile or form.

Older complete receipts without applicable inventory fields need a fresh
candidate. The native resolution digest binds this inventory independent
of the contract-only caller query. A changed artifact with the same exact
version must pass fresh selection and validation before its new evidence
can be used. No new foreign contracts or ownership guarantees follow.

## Reproduction and results

Run from `draft/build/server` with the Linux GNU toolchain, binutils and
unified conformance tools installed. The schema checks use jsonschema 4.

```sh
cargo build --locked --features unified-conformance --bin llmlang-server
python3 -B tests/unified_native_inventory_e2e.py target/debug/llmlang-server
python3 -B tests/native_candidate_e2e.py target/debug/llmlang-server
python3 -B tests/unified_record_callback_repin_e2e.py target/debug/llmlang-server
python3 -B tests/unified_callback_repin_e2e.py target/debug/llmlang-server
python3 -B tests/unified_mcp_schema_e2e.py target/debug/llmlang-server --state-store file
python3 -B tests/unified_mcp_schema_e2e.py target/debug/llmlang-server --state-store sqlite
cargo test --locked --manifest-path ../library/Cargo.toml --lib -- native_candidates:: abi_contract::
cargo test --locked --features unified-conformance --lib -- \
  unified_native::tests:: native_dependency:: unified_shared_provider_is_bound \
  linux_shared_imports_require unified_transitive_foreign_import unified_archive_staging \
  typed_foreign_tail_aggregates unified_build_receipt_records_the_resolved_native_artifact_reproducibly \
  unified_archive_changes_after_resolution_are_terminal unified_callback_export
```

The [HTTP fixture](../build/server/tests/unified_native_inventory_e2e.py)
authors two exact imports with the same logical library, symbol and version.
The static import reaches a second archive member. The shared import
reaches two private objects, libc and the GNU loader. File and SQLite
each restart between verification, commit and build. For input 7 the
compiled caller obtains 21 and 25. A different leaf and rebuilt parents
produce 21 and 37 after re-verification. Both stores returned the following
identities on this toolchain.

| Evidence | Digest |
| --- | --- |
| Package before and after | `abb2c41bb5092d4ef4b4b4d68e80ae7ab42a333a4bf34a529a16356735c09038` |
| Original native resolutions | `77ed8bb197b4fb23601664c9d49b820fc8e52484d89a8a1ea75262232df575a3` |
| Replacement native resolutions | `42d2bc8c09f741c1f443446e9a7900fa067f8dddc8717345ad1c32f6c59854b0` |

Controls remove a transitive file before commit and alter only the
metadata bytes. Further checks change the machine, contents, version,
provenance, ABI, library or form, omit receipt fields, introduce an unresolved
archive symbol, substitute data for code, remove a required definition
and request a bare loader name. Rejected builds leave the prior consumer,
header and companions intact.

The focused server filters passed 19 tests and the portable resolver and
ABI filters passed 26. The HTTP schema checks passed for both stores.
The callback regression retained modular query
`8ad32cf92d604185d0dcc479f5899e00f3af989c8d39f7f63b7583baecd6817a`
and checked the reused procedure independently of provider evidence.

## Remaining decisions

General system library discovery needs an authoritative release source
and rules for loader search paths, caches, alternate system roots and
interposition. External prerequisites of versioned archives need an
explicit selection policy. These cases have no inferred mapping here.
The inventory covers declared provider dependencies, excluding arbitrary
later dlopen calls, the entire compiler and host runtime environment,
and optional weak-symbol bindings. As with the existing staged loader,
execution assumes stable published files, a compatible GNU host and no
interposition. This is a build and replay check, with no runtime
authentication or general ELF correctness theorem. Native behavior
remains `ASSUMED` and builds remain `unchecked`. No Darwin execution.

## Linux ELF OS ABI compatibility

On `6db7c9aaf31f57e761ce0be1a8172750629efaca` the ordinary consumer
build selected both an archive and a shared object after GNU elfedit
changed their OS ABI to FreeBSD and the fixture refreshed their version
reports. The receipt identities matched those files. Loading the test
shared object directly on the GNU/Linux host failed with
`ELF file OS ABI invalid`. The machine, byte order and ELF class had
all remained unchanged.

The Linux x86-64 [archive check](../src/server/c_abi.rs) reads EI_OSABI
from each member's numeric ELF identification bytes in GNU readelf
output. The [shared check](../src/server/unified_native.rs) reads the
same byte directly for selected roots and the
[dependency inventory](../src/server/unified_native/inventory.rs).
Both accept System V (0) and GNU/Linux (3). An incompatible tag fails
after selection, including when another linkage form is available.
This checks an explicit target constraint. It does not establish the
implementation's calling convention, behavior, ELF ABI version support
or general loader compatibility.

Run the inventory command above and the following command from
`draft/build/server` with GNU elfedit available.

```sh
python3 -B tests/unified_native_preference_e2e.py target/debug/llmlang-server
```

The inventory test rejects both incompatible candidate forms, a second
archive member and a transitive shared leaf with rebuilt content-addressed
parents. The preference test exercises ordinary builds against the pinned
routes provider. Both stores reject the incompatible selection without
publishing a fallback. Replacing System V with GNU requires fresh artifact
and metadata identities while preserving bindings, owner, implementation
and contract. Exact replay of the new inputs executes the consumer with
result 21. Restoring the original bytes restores the original replay.
