# ADR-066 — Declare package constants and closed enums

- **Status** — Accepted
- **Accepted** — 2026-12-08
- **Date** — 2026-12-02
- **Scope** — Immutable package literals, closed nominal enums, exact references, persistence, and native lowering
- **Related decisions** — [Exact implementations](020-immutable-objects-and-implhash-calls.md) · [Structure layout](021-structures-and-data-layout.md) · [Package dumps](030-per-table-package-dumps.md) · [Structures](054-structure-operations-and-object-behavior.md) · [Synchronous I/O](060-stdlib-io-sync-files.md) · [Static variables](062-package-private-static-variables.md)

## Context

A package can share immutable values such as a mask or handle sentinel. A closed I/O result also needs distinct names for the alternatives and precise types for their payloads. Both declarations are immutable objects. An enum describes a nominal type, while a literal represents a value. The existing structure table describes record layouts and version-selected structure bindings. Static variables represent storage with an initializer. The constants table supplies a common declaration and identity mechanism for immutable objects. [Type and ownership alternatives](../../research/language-design/RT-04/RT-04-TYPE-EFFECT-OWNERSHIP-AND-CAPABILITY-ALTERNATIVES.md)

## Decision

### Canonical storage

Use `CONSTANTS` with primary key `constant_hash: Hash`, required qualified
`name: String`, and required `canonical_declaration: Value`. The latter
contains a tagged declaration. A name has at least two identifier
segments separated by dots and belongs to the declaring package's
namespace. Each package snapshot admits one row per qualified name. Compute the hash by concatenating the ASCII domain
`llmlang-constant/v1`, one zero byte, and canonical UTF-8 JSON for
`[name, canonical_declaration]`, then taking SHA-256. Canonical JSON sorts
object keys, preserves array order, and omits whitespace outside strings.
Import checks the identity against the validated declaration. MCP authors
the rows with `put_constant {id, name, type, value}` and
`put_enum {id, name, copy_policy, variants}`. The tags distinguish
these objects in storage. New enum rows use `put_enum`. The loader
continues to admit structure-backed enums from existing snapshots,
including their original exact references.

| Tag | Required declaration fields |
| --- | --- |
| `kind: "literal"` | `type: ScalarType` is a fixed-width integer type or `Bool`. `value` is a JSON Boolean for `Bool` or a canonical decimal string within the declared integer type's bounds. Integer types are `I8`, `I16`, `I32`, `I64`, `U8`, `U16`, `U32`, and `U64`. A canonical string contains no leading zeros, leading plus sign, or negative zero. |
| `kind: "enum"` | `copy_policy: CopyPolicy` is `copyable` or `forbidden`. `variants: List<Variant>` is ordered and has one through `U32::MAX` entries. Each variant contains a unique unqualified `name: Identifier` and an ordered `payload: List<ScalarType>`. |

An enum has an ordered nonempty list of named variants. A variant has no
payload or has an ordered tuple of payload fields. The first implementation
accepts fixed-width integer and Boolean payloads. An ordered tuple with no
fields denotes a unit variant. Changing the list, names, order, or payloads
creates a different exact declaration. Two enum declarations with matching
shapes and different names have distinct nominal identities.

### Source references

An authored signature uses `Enum<pkg.Type>`. Resolution replaces it with
an exact type reference `{"constant_hash":"…"}`. Source expresses a literal
reference as `constant::pkg::Value` and a unit variant or pattern as
`constant::pkg::Type::Variant`. A payload constructor takes ordered
arguments, as in `constant::pkg::Type::Variant(value)`. Payload patterns
bind values in order. Canonical source uses `Constant_<hash>` or
`Constant_<hash>::Variant`, as appropriate. These exact references keep
the referenced rows in the build closure. A name resolves among the
calling package and its selected dependencies before an exact reference
is stored. Ambiguous names fail resolution. Constants have no separate
version or target binding.

An exact package version fixes the dependency context for resolving an
authored name. The resolved hash pins the declaration itself in canonical
code and SPG relationships. A new dependency version may declare a
different enum under the same name, for example by adding a variant.
Changing which declaration the code uses requires explicit resolution and
validation of the new variant set; an existing canonical reference does
not silently resolve to the new declaration. A human-readable view can
render the qualified name while preserving navigation to the exact row.

A record field can use `{constant_hash: Hash}` for the exact enum type.
An enum field reference must resolve to an enum declaration. The field type
participates in the record's structural identity and derived layout.

### Persistence

Repository profile `llmlang.spg.tables.v15` writes constants to
`constants.dump` and `constants.index.json` using the existing record and
index framing. The typed Protobuf representation stores one declaration
arm per row. Scalar type identifiers use stable numbers, and integer
literal values use Protobuf integer encodings.

| Message | Protobuf fields |
| --- | --- |
| `ConstantRecord` | `2 constant_hash: string`, `3 name: string`, and `5 canonical_declaration: ConstantDeclaration` are required logically. Fields 1 and 4 and the name `key` are reserved. |
| `ConstantDeclaration` | Required oneof with `1 literal: ConstantLiteral` or `2 enumeration: ConstantEnum`. |
| `ConstantLiteral` | `1 type: ConstantScalar` is required. The value oneof contains `2 bool_value: bool` for `Bool`, `3 signed_value: sint64` for signed integers, or `4 unsigned_value: uint64` for unsigned integers. An explicit zero or false still selects an arm. |
| `ConstantEnum` | `1 copy_forbidden: bool`, where omitted or false means `copyable` and true means `forbidden`. `2 variants: repeated ConstantVariant` preserves declaration order and must contain at least one entry. |
| `ConstantVariant` | Required `1 name: string` and packed `2 payload: repeated ConstantScalar`. An empty payload denotes a unit variant. |

Scalar type IDs are `BOOL=1`, `I8=2`, `I16=3`, `I32=4`, `I64=5`,
`U8=6`, `U16=7`, `U32=8`, and `U64=9`. Type ID 0 is
`CONSTANT_SCALAR_UNSPECIFIED`. A declaration must use an assigned
nonzero ID. Decode to the canonical logical row before
validating the declaration and checking the record Content Hash.
Reject a missing value arm, a value arm incompatible with the scalar type,
or a numeric value outside its declared type. The textual digest encoding
remains 64 lowercase hexadecimal digits.

Text-dump mode emits the wire message's ProtoJSON in `constants.json`,
including its `canonicalDeclaration.literal` or
`canonicalDeclaration.enumeration` field. Scalar IDs appear as Protobuf
enum names. The 64-bit values appear as decimal strings. MCP and graph
operations continue to expose the logical `kind`, `type`, `value`,
`copy_policy`, and `variants` form described above.

Profile v15 includes both the constants and exports dump and index files,
including an empty pair for a table with no rows. Repository profile
selection is independent of the language edition.

### Native representation

A literal reference lowers to its typed value. An enum value is constructed
from its exact declaration and its correctly typed, ordered arguments. The
native backend checks match exhaustiveness and payload bindings. Equality
compares the variant and its payload. The native representation uses an
ordinal `U32` discriminant. For payload enums, the discriminant precedes an
aligned union of tuple payloads. The union uses the maximum payload alignment
and the maximum payload size rounded up to that alignment. Unit-only enums
store the discriminant alone. This layout permits embedding an enum in an
ordinary record field. Enums cannot serve as parent subobjects or cross the
supported C ABI by value, including through containing records.

### Implementation and limits

The draft native backend implements this bounded profile for edition
`2.5.8.1.1`. The [MCP constants fixture](../build/server/tests/constants_target.py)
authors named references, checks exact hash pins, reloads the published
packages, and runs unoptimized and optimized native builds.

Standard library 0.9.0 uses the constants table for `FileAccess`,
`FileCreation`, `IoError`, `ReadOutcome`, and `SeekFrom`. `OpenOptions` and
`TransferError` are record declarations referencing the exact enum types. Historical
stdlib 0.8.0 retains its original structure-backed enum declarations.
Recursive enums, non-scalar payloads, and general proof reasoning about
enum matches remain open.
