# LLMLang SPG persistence

This crate implements the repository persistence layer in the
[architecture RFC] and [ADR-030], including the signature table from [ADR-033]
and architecture and OS bindings from [ADR-036].
The API accepts JSON objects with the columns declared for their table. Each
map key must match the row's primary-key columns, joined with `:` for a
composite key. The binary record contains only the table columns.
The [historical profiles](#repository-profile) and the
[unified candidate](#unified-profile-candidate) share the frame format.
The chosen profile determines the row codecs and identity checks.
Recognizing a package on disk does not enable its publication in the server.

```rust
use llmlang_spg::{load, save, LoadOptions, Manifest, Package, SaveOptions};
use std::path::Path;

fn round_trip(path: &Path) -> llmlang_spg::Result<Package> {
    let package = Package::empty(Manifest {
        language_version: llmlang_spg::LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    });
    save(path, &package, SaveOptions::default())?;
    load(path, &[llmlang_spg::LANGUAGE_VERSION], LoadOptions::default())
}
```

`save` creates a new package directory under an existing parent.
`load` takes the exact composite language versions supported by the caller. Both default to
binary-only operation. Set `write_text_dump` to emit one JSON array per table. Historical rows use
ProtoJSON. Unified ASTs and selected manifests appear as decoded logical values. On load also set `text_dump_dir` to a new directory outside
the package. Load publishes that export only after validating the entire input.

`load_record` reads one indexed frame by Content Hash. It can use a caller-supplied
cache of decoded rows and rechecks cached content against the requested hash
before using it. `rebuild_index` validates the entire table dump and then replaces
its index. Rebuild explicitly before retrying a load that failed because its index
was missing or invalid.

## Resolved graph

The Rust crate root is [draft/src/library/spg.rs](../../src/library/spg.rs).
Use `load_graph` to decode typed rows and resolve their references. Look up a
node by its table and primary key with `Graph::get`. Follow `Node::outgoing`,
`Node::incoming`, or `Node::calls` to traverse resolved nodes. The in-memory graph exposes a JSON view of the canonical IR. In that IR, `struct_impl_hash` is a structure pin and
`callee_impl_hash` with `required_contract_hash` is an exact call pin pair.
For stored native source, `Node::calls` follows the call compatibility rows.

Supply the previous graph in `GraphLoadOptions::previous` when loading another
snapshot. A matching table and Content Hash can share the immutable object.
The loader still checks the current indexes and rereads unified frames,
constants and v16 exact structure rows. Other historical cache hits can skip
frame reads. Previous rows absent from the new indexes are omitted.

Historical manifest dependencies use the caller-supplied map of exact pins
to verified graphs. For unified packages, pass the owning name through
`GraphLoadOptions::package_name` to validate package-bound static variables
and registered primitives. The server validates each publication against
its own rows before building a linked graph. Resolve a package call or
foreign declaration against the importing package's own slots. A linked
graph may contain a structural key shared by several owners.

Use `load` for raw package inspection, per-table JSON output, or full
validation of on-disk frames independently of the graph cache.

## Function signatures

Stage a typed signature with `Package::stage_function_signature` before
writing its function row. The row pins `function_signature_hash`. The
profile selects the representation of `canonical_body`.
`Package::function_signature` reconstructs the
original typed signature. A graph function links to its signature row, and
the signature row links to its exact structure revisions when applicable.
Function contracts carry rules. Each application gets its signature from the
function under verification.

The signature text has the form `(<name>: <type>, ...) -> <type>`. The owning manifest supplies the language definition.
For example, the scalar signature for one integer parameter is
`(value: I64) -> I64`. Parameter order is preserved, spacing is fixed, and
structured type descriptors use compact JSON with recursively sorted keys.
A type name that cannot use the bare syntax is quoted as a JSON string.
Store the signature hash as 64 lowercase SHA-256 hex digits. Hash the domain
`llmlang-function-signature/v2\0`, the language version, a NUL byte, the
ASCII literal `sha256:` and the registry digest, a NUL byte, and the UTF-8
signature text, in that order. The literal preserves the v2 hash input.

In v15 and v16, `FunctionRecord.canonical_body` is a Protobuf `string`.
In those debug dumps, `canonicalBody` contains the original body block as a JSON string.
The server renders structured Change Set shorthand to source before storing the function.

## Platform-specific bindings

`BindingRecord.arch` and `BindingRecord.os` are required strings in fields 6
and 7. Each empty string matches every registered value in that column. The
crate validates nonempty values against the target registry. Look up a row
with `Graph::get("bindings", &[version_hash, interface_hash, arch, os])`.
The row map joins these four values with `:`. For example, a portable row
with version key `v` and interface key `i` has storage key `v:i::`.

## Repository profile

The historical reader checks `profile` and `language_version` in `manifest.json` before
opening table files. The historical profile names are `llmlang.spg.tables.v15`
for the 15 baseline tables, `llmlang.spg.tables.v16` for the exact-layout
edition, and `llmlang.spg.tables.v17` for callable-effects packages with
typed function bodies and the additional `imports` table. Historical manifests
also carry the language component registry digest and can declare a
`dependencies` map of package names to exact versions.

The profiles share the dump framing. Each profile defines its own metadata.

- Each historical table has a lowercase `<table>.dump` and
  `<table>.index.json`, even when empty. The index is a JSON object mapping
  lowercase SHA-256 hex digests to zero-based offsets at the start of a frame.
  Index keys are sorted and the compact encoding ends in a newline.
- Each dump starts with `LLSPG\x0b\r\n`. Frames follow in ascending row key order.
  Each comprises a little-endian 32-bit compressed length, a little-endian
  32-bit uncompressed length, a 32-byte Content Hash, and a raw LZ4 block.
  The writer uses LZ4 fast mode with acceleration 1. The uncompressed size limit
  is 1 MiB per record and the metadata size limit is 16 MiB per file.
- Each block carries the table's own message from the
  [SPG Protobuf schema](proto/spg.proto), such as `FunctionRecord` for
  v15 functions and `VersionRecord` for historical versions. Cargo generates
  these Rust types with Prost and a bundled `protoc`. Columns have explicit
  field numbers. Structured columns such as exports, state signatures, and
  layouts use declared messages and closed `oneof` variants. Logical value
  nesting is limited to 24 edges from the field root. The unified
  `SemanticFunctionRecord.canonical_body` tree has a separate limit of 36
  edges from the AST envelope root. The Content Hash path allows the
  additional levels only after validating the complete semantic function,
  including its table key and both identities. Historical records retain
  their previous limit.
- Content Hash is SHA-256 over the bytes `llmlang-spg-content/v1\0` followed by
  compact UTF-8 JSON for the record's `content` and `key`, with object keys sorted
  recursively. It is independent of framing and compression. Textual
  SHA-256 digests use 64 lowercase hexadecimal digits.
- Optional `<table>.json` files contain readable records in frame order.
  They are never read as package inputs.

## Unified profile candidate

The Protobuf manifest `manifest.pb` has exactly `profile`, `language_version` and
`language_component_registry_digest`. The first two values are equal.
Even an empty `dependencies` member is rejected. In memory, explicitly
call `Package::as_unified_profile` on a package with no dependencies.
Adding a table alone cannot select this format. The
[server conformance build](../../docs/server.md#author-a-unified-profile-package)
exercises edition `2.5.8.1.1`. Production activation still requires AG-3.

The [storage schema](proto/storage.proto) defines the manifest, table
indexes and nested values. A `<table>.index.pb` contains a strictly ordered
sequence of 32-byte Content Hashes and unsigned 64-bit frame offsets.
The empty index is zero bytes. Never mix historical and unified metadata.
The server descriptor `package.pb` records the package name and selection.

Full package reads check the closed set of 17 tables, including the dump
and index for every empty table. These keys follow
[`Row::primary_key`](../../src/library/graph.rs). In `structure_bindings`,
`abi` and `version` come from `target_abi_profile`.

| Table | Protobuf message | Storage key |
| --- | --- | --- |
| `bindings` | `BindingRecord` | `version_hash:interface_hash:arch:os` |
| `constants` | `ConstantRecord` | `constant_hash` |
| `contract_rules` | `ContractRuleRecord` | `contract_hash:rule_hash` |
| `contracts` | `ContractRecord` | `contract_hash` |
| `exports` | `ExportRecord` | `version_hash:interface_hash` |
| `function_signatures` | `FunctionSignatureRecord` | `function_signature_hash` |
| `functions` | `SemanticFunctionRecord` | `impl_hash` |
| `imports` | `UnifiedImportRecord` | `library:type` |
| `interfaces` | `UnifiedInterfaceRecord` | `interface_hash` |
| `static_variables` | `StaticVariableRecord` | `static_variable_hash` |
| `structure_bindings` | `ExactStructureBindingRecord` | `version_hash:structure_name:abi:version` |
| `structure_layouts` | `ExactStructureLayoutRecord` | `layout_hash` |
| `structure_types` | `ExactStructureTypeRecord` | `type_hash` |
| `structures` | `ExactStructureRecord` | `struct_impl_hash` |
| `verification_obligations` | `VerificationObligationRecord` | `obligation_hash` |
| `verification_runs` | `VerificationRunRecord` | `run_id` |
| `versions` | `SelectedVersionRecord` | `version_hash` |

An `imports` row carries `library`, `type` and optional `version`. Use the
complete key from `Import::key` for graph lookup. Library names can contain
colons. A published `native_package` row requires the provider's VersionHash.
The four native-library policies are `shared_library_only`,
`shared_library_first`, `static_library_only` and `static_library_first`.
A foreign body references its exact library and policy and carries its
symbol and `callingConvention`. A package call retains its required
interface, contract and signature. Provider selection happens separately.

The `canonical_body` field is a `SemanticAst` message with a version
and either a local or a foreign object. `selected_manifest` is a
`SelectedManifestRecord` with typed collections and roots. Reconstruct
the canonical hash inputs from their validated values. Use
`unified_record_proto_json` to inspect a unified workspace row.
`canonicalBody` and `selectedManifest` expose readable logical values.
The loader does not read these diagnostic projections. The generic
`StoredValue` codec accepts finite binary64 reals and exact signed or
unsigned integers. It permits 96 child edges from depth zero. The
tighter logical record and AST limits still apply.

### Unified identities

For each domain below, hash the UTF-8 domain, one zero byte and the
specified input with SHA-256. The [semantic identities](../../src/library/semantic_identity.rs)
and [publication projection](../../src/library/selected_manifest.rs)
use canonical JSON for their hash preimages. AG-1 leaves the static
variable formula open for owner approval.

| Identity | Domain | Input |
| --- | --- | --- |
| BodyHash | `llmlang-semantic-ast/v1` | Canonical AST envelope bytes, including the encoding version |
| ImplHash | `llmlang-implementation/v2` | Object with `function_signature_hash`, `body_hash` and `provided_contract_hash`. Include both `arch` and `os` if either is nonempty. |
| InterfaceHash | `llmlang-server-interface-v2` | Object with `name`, `public_contract_hash` and `function_signature_hash` |
| Static variable hash (proposed inputs) | `llmlang-static-variable-v1` | Object with `package`, `language_version`, `language_component_registry_digest`, `name`, `struct_impl_hash` and `canonical_initializer` |
| VersionHash | `llmlang-selected-publication/v1` | Canonical `SelectedManifest::projection()` bytes |

The selected manifest includes the roots, member identities, binding tuples,
exports, contract requests and import keys. It excludes import versions and
verification history. Re-pinning a provider alone preserves the importing
VersionHash. Replay compares the actual package and native selections.
A verification run alone changes neither the version nor the build
selection. A binding label is optional server metadata.
The [profile tests](tests/unified_profile.rs) cover the wire round trip,
identity substitutions, import pins and verification history.

## Staged scheduling-effect evidence

V15–V17 reject scheduling-effect rules. The inactive typed codec uses the
five bit positions in [ADR-070](../../adr/070-scheduling-effect-contracts.md).
Only `coroutine_wait` implies another effect, `coroutine_switch`.
Permission preset order has no effect on normalization. Positive evidence
and unresolved bits stay separate.
The staged Rust helper unions summaries on the same invocation boundary.
An explicit exclusion expands by the ADR's policy rules and reports known
violations separately from effects whose absence is unproven. It consumes
supplied evidence without resolving providers or changing edition admission.

The following map records facts at exact boundaries for a future adopter.
Each row leaves effects beyond its stated evidence unknown until separately
checked. The map supplies neither a complete invocation bound nor a new
admission rule.

| Exact boundary | Known possible effects | Boundary detail |
| --- | --- | --- |
| Registered Linux x86-64 `builtin__syscall` with the raw syscall result model | `kernel_entry` | The raw operation can enter the kernel. A wrapper's blocking and yielding behavior needs separate evidence. |
| `builtin::task_yield` and successful `builtin::task_fiber_yield` selected by the exact hosted primitive checker | `coroutine_switch` | The task schedules itself ready. The stackless effect is charged when polled, and a refused fiber yield stays in its execution interval. |
| `builtin::task_completion_wait_for` selected by that checker | `coroutine_wait`, `coroutine_switch` | The pending path can park. Immediate readiness has no inherent wait or forced yield. |
| Exact Linux x86-64 `syscalls.sched_yield` wrapper selecting raw syscall 24 | `kernel_entry`, `thread_switch` | ADR-070 identifies the OS yield. The existing catalog pins the wrapper and raw provider, while scheduling-mask admission remains pending. |
| `builtin::thread_join_i64` selected by the exact hosted primitive checker | `thread_block` | Joining a live thread can block. Separate offload charges the delegated join to the native worker. |

The [hosted primitive checker](../../src/server/builtin.rs) verifies the
wrapper implementation, contract, signature, body and target. The
[syscall catalog](../../packages/syscalls/contract_rules.json) supplies the
wrapper and raw-provider evidence for the archived routes. A name match,
foreign signature or unresolved dynamic target supplies no scheduling
evidence.

### Native direct-await evidence handoff (planned)

The staged SPG checker recognizes a complete zero-argument pinned await
wrapper and accepts separately supplied native evidence for other bodies.
The following handoff extends the existing callable-effects edition in
memory. It leaves persisted call obligations and edition admission alone.

1. In [the native source visitor](../../src/server/native.rs),
   `visit_expr_await_mut` checks the caller kind and closure depth, strips
   operand parentheses and uses `direct_pin` to read the implementation
   and required-contract hashes. Keep one entry per direct await in visitor
   order, together with that pair. Use the index in that list as a site
   identifier within this body resolution. A span from the prepared AST
   can help diagnostics. Spans and site indices can repeat across bodies
   or preparations, so carry the caller implementation and selected
   target with the evidence and keep it within the same resolution.
2. In `resolve_source_body`, attach the sites to `SourceResolution`
   after validating the direct calls. Check the full pair against
   `source.direct` before transferring a site. Reuse existing provider,
   required-contract, target, safety and async-signature checks. This
   validates the binding and callable kinds. Consume it as fully typed
   occurrence evidence only after native lowering and argument type
   checks succeed. Keep sites separate from compatibility obligation rows.
3. Project the validated sites to the SPG check for this caller only. The
   SPG call link checks the exact pair but may deduplicate occurrences.
   One activated occurrence contributes its inline path even if the same
   pair also has cold occurrences. Another body using that pair needs its
   own evidence. Keep argument evaluation, potential wait and cleanup in
   caller evidence. Leave aliases, dynamic or foreign implementations,
   unselected providers and unsupported placement unresolved. Keep the
   existing native rejection for malformed or disallowed source.

First test the native visitor and resolver with two direct awaits and a
cold construction sharing the same pins in one body, then reuse the pair
in a second cold-only body. The first resolution should carry two distinct
sites, and the second should carry none. Exercise a synchronous callee and
an unmatched required-contract pin as refusal cases. The existing
`check_callable_effects` MCP fixture provides admission controls for
direct await and synchronous-callee rejection. The staged SPG regression
checks that evidence stays with its caller even when the graph links
both callers to the very same provider and contract.

## Imports and function bodies

This section describes historical v17. See the
[unified profile candidate](#unified-profile-candidate) for flat import rows.
In v17 an import identifies a native library provider. All functions bound to
symbols from the same provider can share one import row.

| Column | Type | Constraint |
| --- | --- | --- |
| `import_hash` | SHA-256 hex string | Primary key. Compute the SPG Content Hash under key `llmlang-c-import-provider/v1` over the provider object. |
| `provider` | `CImportProvider` | Required. Contains `abi` and `linkage`. Both archive and system linkage use the base `library` name. |

The ABI selects an exact architecture and OS. The build resolves a named
archive using the selected target and the server library search path. A symbol name and function signature
have no effect on the import identity.

The v17 Protobuf `canonical_body` has a `oneof` with two variants. The
`source` variant stores a source block string. The `foreign` variant
requires two strings, `import_hash` and `symbol`. Its import hash is a
foreign key to `imports` in the package. The function still pins its
LLMLang signature in `function_signatures` and its provided contract in
`contracts`. The verifier interprets a `foreign_effect` rule as an external
assumption for the selected symbol. A `foreign_abi` rule pins the native
lowering of variadic arguments and borrowed buffers for a foreign body.

The ProtoJSON view of a source body is `{"canonicalBody":{"source":"{ ... }"}}`.
The view of a foreign body is
`{"canonicalBody":{"foreign":{"importHash":"<hash>","symbol":"abs"}}}`.
The graph links the function independently to its import, signature, and
provided contract.

The reader preserves published v15 snapshots with inline declarations.
An edit can materialize v15 declarations that carry only provider and
symbol information while retaining their function identities. Legacy
aliases and embedded effects stay readable under v15. To publish those
legacy functions in v17, author the ABI types and effects explicitly
through the signature and contract.

The directory publication implementation is tested on Linux.

Run `cargo test --locked --manifest-path draft/build/library/Cargo.toml` from the repository root.

[architecture RFC]: https://github.com/aivibeflow/LLMLang/blob/main/draft/RFC.md
[ADR-029]: https://github.com/aivibeflow/LLMLang/blob/main/draft/adr/029-caller-scoped-verification-obligations.md
[ADR-036]: ../../adr/036-canonical-platform-identifiers.md
[ADR-030]: https://github.com/aivibeflow/LLMLang/blob/main/draft/adr/030-per-table-package-dumps.md
[ADR-033]: ../../adr/033-function-signature-storage.md
