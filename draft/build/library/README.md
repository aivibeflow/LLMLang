# LLMLang SPG persistence

This crate implements the repository persistence layer in the
[architecture RFC] and [ADR-030], including the signature table from [ADR-033]
and architecture and OS bindings from [ADR-036].
The API accepts JSON objects with the columns declared for their table. Each
map key must match the row's primary-key columns, joined with `:` for a
composite key. The binary record contains only the table columns.
The Toolchain owns semantic identity calculation and verification, and supplies
verified graphs for pinned package dependencies.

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
binary-only operation. Set `write_text_dump` to emit one JSON array of ProtoJSON
messages per table. On load also set `text_dump_dir` to a new directory outside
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
`Node::incoming`, or `Node::calls` to traverse resolved nodes. Canonical IR is
preserved as JSON. In that IR, `struct_impl_hash` is a structure pin and
`callee_impl_hash` with `required_contract_hash` is an exact call pin pair.
For stored native source, `Node::calls` follows the call compatibility rows.

Supply the previous graph in `GraphLoadOptions::previous` when loading another
snapshot. A matching table and Content Hash shares the immutable object and
skips the frame read and decode. An index remains required, and a fully cached
nonempty table needs no dump access. Previous rows that the new indexes do not
select are omitted. Declared dependencies participate in reference resolution
through the caller-supplied map of exact pins to verified graphs. A missing or
ambiguous target fails the load.

Use `load` for raw package inspection, per-table ProtoJSON output, or full
validation of on-disk frames independently of the graph cache.

## Function signatures

Stage a typed signature with `Package::stage_function_signature` before
writing its function row. The row stores `function_signature_hash` and
body-only `canonical_body` as LLMLang source text. `Package::function_signature` reconstructs the
original typed signature. A graph function links to its signature row, and
the signature row links to its exact structure revisions when applicable.
Function contracts carry rules. Each application gets its signature from the
function under verification.

The signature text has the form `(<name>: <type>, ...) -> <type>`. The owning manifest supplies the language definition.
For example, the scalar signature for one integer parameter is
`(value: I64) -> I64`. Parameter order is preserved, spacing is fixed, and
structured type descriptors use compact JSON with recursively sorted keys.
A type name that cannot use the bare syntax is quoted as a JSON string.
The signature hash consists of `sha256:` and the lowercase SHA-256 hex digest
of `llmlang-function-signature/v2\0`, the language version, a NUL byte, the
registry digest, a NUL byte, and the UTF-8 signature text, in that order.

`FunctionRecord.canonical_body` is a Protobuf `string`.
In the debug dump, `canonicalBody` is a JSON string containing the original body block.
The server renders structured Change Set shorthand to source before storing the function.

## Structure declarations

[ADR-054] structure authoring is available in language edition `1.5.8.0.0`
(`STRUCTURE_LANGUAGE_VERSION`). `StructureDeclaration` decodes and validates the
canonical payload with exactly the ADR's named fields. `Package::stage_structure`
derives the `structure_types` and `structures` rows and returns the three
identities: structural (representation-independent shape), type (shape plus
normalized representation requirements), and declaration (`struct_impl_hash`).
`Package::stage_structure_layout` records a resolved target layout separately;
`Package::stage_structure_binding` selects an exact declaration for a name in a
version. `Package::version_selection_digest` covers a version's function and
structure selections and keeps the published scalar function-binding identity
when no structure selections exist. `canonicalize_declaration` and
`canonicalize_type_descriptor` resolve authored names against a
`StructureCatalog` to the exact reference `{"struct_impl_hash":"sha256:…"}`.
`load_graph` recomputes every structure identity from the stored rows, validates
type-row agreement, contract attachments, binding name agreement, copy
propagation, layout uniqueness, and version selection digests, and rejects
missing pins. Earlier scalar packages load unchanged.

## Target layout derivation

`derive_c_layout` resolves the physical placement of one declaration for the
`c` representation on the pinned Linux x86-64 profile: consecutive slots in
declaration order, natural member alignment (one byte under `packed`), the
record alignment raised to an explicit `alignment` requirement, and the size
padded to that alignment with the array stride equal to the size. It returns
no descriptor for the default representation, whose placement stays a
compiler decision, and it rejects `F80` and SIMD vector fields, whose
lowering does not match the pinned C placement on this target.
`scalar_field_layout` pins the size and alignment of every registered scalar
kind. The staged descriptor stores `size`, `alignment`, `stride`, and the
ordered `{"name", "offset"}` fields.

## Platform-specific bindings

`BindingRecord.arch` and `BindingRecord.os` are required strings in fields 6
and 7. Each empty string matches every registered value in that column. The
crate validates nonempty values against the target registry. Look up a row
with `Graph::get("bindings", &[version_hash, interface_hash, arch, os])`.
The row map joins these four values with `:`. For example, a portable row
with version key `v` and interface key `i` has storage key `v:i::`.

## Protocols and exact implementations

[ADR-054] dynamic protocols (language edition `1.5.8.0.0`) persist in the
`protocols` and `protocol_implementations` tables. `Package::stage_protocol`
validates the ordered slots — canonical signatures decoded by
`decode_slot_signature` against the restricted `Self` receiver placeholder
(`{"self": mode}` in the first parameter named `self`, concrete types
elsewhere, no generics) and locally staged function-kind slot contracts —
and hashes the canonical name and ordered slot pins under the edition's
protocol domain. `Package::stage_protocol_implementation` checks the total
provider map in slot order, provider platform independence, and callable
compatibility (the provider signature must equal the slot signature with
`substitute_self` applied for the implementation's receiver revision), and
hashes protocol, receiver revision, and provider list into the
implementation identity. `load_graph` recomputes both identities and
rechecks every slot and provider reference; conformance is explicit and
nothing resolves an implementation by method shape.

## Repository profile

The draft specifies the storage contract and leaves the physical encoding to a
profile. This crate writes `llmlang.spg.tables.v11` and still reads the
published `llmlang.spg.tables.v10`, whose table set omits the two protocol
tables; a reader that only knows the earlier profile reports its format
boundary for the current manifest.

- `manifest.json` contains `profile`, `language_version`, `language_component_registry_digest`, and `dependencies`.
- Each table of the package's profile has a lowercase `<table>.dump` and
  `<table>.index.json`, even when empty. The index is a JSON object mapping
  lowercase SHA-256 hex digests to zero-based offsets at the start of a frame.
  Index keys are sorted and the compact encoding ends in a newline.
- Each dump starts with `LLSPG\x0a\r\n`. Frames follow in ascending row key order.
  Each comprises a little-endian 32-bit compressed length, a little-endian
  32-bit uncompressed length, a 32-byte Content Hash, and a raw LZ4 block.
  The writer uses LZ4 fast mode with acceleration 1. The uncompressed size limit
  is 1 MiB per record and the metadata size limit is 16 MiB per file.
- Each block carries the table's own message from the
  [SPG Protobuf schema](proto/spg.proto), such as `FunctionRecord` for
  `functions.dump` and `VersionRecord` for `versions.dump`. Cargo generates
  these Rust types with Prost and a bundled `protoc`. Columns have explicit
  field numbers, and other structured fields such as contract signatures use a shared recursive
  `Value` message. It supports null, bool, signed 64-bit integers, strings,
  lists, and objects with sorted UTF-8 keys. Nesting depth is limited to 24.
- Content Hash is SHA-256 over the bytes `llmlang-spg-content/v1\0` followed by
  compact UTF-8 JSON for the record's `content` and `key`, with object keys sorted
  recursively. It is independent of framing and compression.
- Optional `<table>.json` files contain ProtoJSON messages in frame order.
  They are never read as package inputs.

The directory publication implementation is tested on Linux.

Run `cargo test --locked --manifest-path draft/build/library/Cargo.toml` from the repository root.

[architecture RFC]: https://github.com/aivibeflow/LLMLang/blob/main/draft/RFC.md
[ADR-054]: https://github.com/aivibeflow/LLMLang/blob/main/draft/adr/054-structure-operations-and-object-behavior.md
[ADR-029]: https://github.com/aivibeflow/LLMLang/blob/main/draft/adr/029-caller-scoped-verification-obligations.md
[ADR-036]: ../adr/036-canonical-platform-identifiers.md
[ADR-030]: https://github.com/aivibeflow/LLMLang/blob/main/draft/adr/030-per-table-package-dumps.md
[ADR-033]: ../adr/033-function-signature-storage.md
