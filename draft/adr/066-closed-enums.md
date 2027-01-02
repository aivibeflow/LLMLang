# ADR-066 — Named constants, closed enums and UTF-8 strings

- **Status** — Accepted design
- **Source decisions** — [ADR-066](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/066-closed-enums.md) · [ADR-067](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/067-utf8-constant-values.md)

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

An exact binding version fixes the dependency context for resolving an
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
`2.5.8.1.1`. The [MCP constants fixture](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/server/tests/constants_target.py)
authors named references, checks exact hash pins, reloads the published
packages, and runs unoptimized and optimized native builds.

Standard library 0.9.0 uses the constants table for `FileAccess`,
`FileCreation`, `IoError`, `ReadOutcome`, and `SeekFrom`. `OpenOptions` and
`TransferError` are record declarations referencing the exact enum types. Historical
stdlib 0.8.0 retains its original structure-backed enum declarations.
Recursive enums, non-scalar payloads, and general proof reasoning about
enum matches remain open.

## UTF-8 string constants

### Decision

#### Permitted characters

An adopting edition admits only printable ASCII characters
(`U+0020` through `U+007E`) in LLMLang text, except in the `value` of a
`Utf8` constant. This applies to names, identifiers, comments, source
and signature syntax, contract expressions, and quoted name or hash operands.
A decoded textual language field outside a `Utf8` constant value is
subject to the same restriction. An escape spelling cannot introduce a
non-ASCII character into such a field.

A physical line feed (`U+000A`) may delimit source lines outside tokens.
It is a source framing character and does not add a permitted character
to language text values. Raw tabs, carriage returns and other control
characters are rejected outside the permitted constant value.
Documentation, user request records, and other tool metadata outside
LLMLang text have their own format rules.

#### String declarations and references

In an edition adopting this decision, every UTF-8 string value originates
from a named `Utf8` literal in the package's `CONSTANTS` table. Author the
text in `put_constant`. An ordinary expression can reference the constant
and pass a read-only `Utf8` view through supported interfaces. It can select
among existing views at runtime. Reject an inline UTF-8 string literal
in value position. Runtime text construction, mutation, and decoding as
`Utf8` require separate language rules.

The authoring and canonical reference forms follow the package constant
rules. For example, the following Change Set operation declares the value
used by an expression `constant::example::Greeting`. Canonicalize that
expression to `Constant_<constant_hash>` and retain the constant edge in
the exact build graph.

```json
{
  "op": "put_constant",
  "id": "greeting",
  "name": "example.Greeting",
  "type": "Utf8",
  "value": "Привет"
}
```

Byte sequences keep their existing rules. A byte literal such as
`b"\xff"` remains a byte value. C-string operands retain their ABI-specific
byte and termination rules. A read-only view of a UTF-8 constant may
expose its bytes through an explicit conversion or byte-view operation.
An existing byte sequence cannot acquire a `Utf8` type through implicit
conversion. A byte or C-string literal must use printable ASCII source
spelling. ASCII escape sequences may encode arbitrary data bytes
subject to the literal's existing type and ABI rules.

#### Logical row and identity

Extend the literal arm of `CONSTANTS.canonical_declaration` with
`{"kind":"literal","type":"Utf8","value":<JSON string>}`. The table
continues to have the following columns.

| Column | Type and constraints |
| --- | --- |
| `constant_hash` | Required SHA-256 digest and primary key, encoded as 64 lowercase hexadecimal digits. |
| `name` | Required qualified string identifier in the owning package namespace. The name is unique within its package snapshot. |
| `canonical_declaration` | Required tagged logical value. The new `Utf8` literal has exactly `kind`, `type`, and `value` as shown above. The existing integer, Boolean, and enum declaration forms retain their schemas. |

Only this `value` field admits non-ASCII text. The string value is the exact
sequence of Unicode scalar values encoded
as UTF-8. Reject invalid UTF-8 and unpaired surrogate escapes. Empty
text and embedded U+0000 are valid. Decode input escapes before forming
the canonical value. Preserve the scalar sequence without normalization.
For example, `"é"` and `"\u00e9"` decode to the same value.
`"e\u0301"` is a different value. Text equality, where exposed, compares
the exact text bytes.

A constant's identity is `hash(name, value)`. The name is fully qualified
and the value is its canonical typed logical declaration. Compute SHA-256
over the ASCII domain `llmlang-constant/v1`, one zero byte, and compact
canonical UTF-8 JSON for `[name, canonical_declaration]`. Canonical JSON
sorts object keys and preserves array order and string values. Different
names give distinct constant identities even when their text is equal.
Changing a name or its typed value changes the exact reference. Existing
constants retain their hash preimages, and load recomputes the identity
from the decoded declaration.

#### Version-gated repository encoding

In a future repository profile, extend the typed constant record with
`ConstantScalar.UTF8 = 10` and the literal value oneof arm
`5 utf8_value: string` in `ConstantLiteral`. A UTF-8 literal uses type
`UTF8` and a present `utf8_value`, including for empty text. The UTF-8
identifier is valid for this literal arm. Enum payload types retain
their existing scalar set. All existing field numbers, hash encodings,
and framing rules carry forward. The logical row and its hashes stay
independent of the wire representation.

Assign the new repository profile before enabling the writer. Existing profiles, including v14 and
v15, retain their current meanings and accepted scalar sets. A reader selects the schema from the
repository profile and validates text and literal-arm agreement before
admitting the logical row. This decision does not register an adopting profile. Current writers
continue to use their existing profiles.

#### Edition compatibility and migration

The consuming package's edition governs the source rule. Historical
packages retain the text semantics selected by their manifests. A
cross-edition boundary that introduces a `Utf8` value into an adopting
edition must preserve its provenance from a named constant. A boundary
for independently produced data can expose bytes.

To migrate a function with inline text, declare the value under an
explicit name and replace the expression with a constant reference.
Convert source framing to LF and replace non-ASCII syntax, comments and
other language text outside constant values with their permitted ASCII forms.
Store the migrated function as a new revision with its new exact
dependency. Existing binding versions and snapshots retain their original
bodies and identities. The restriction adds a named declaration for each
text value that a package introduces.

### Validation before claiming support

- Round-trip empty, ASCII, multibyte, and embedded-NUL values through
  authoring and the new repository profile. Reject invalid UTF-8, an
  unpaired surrogate, and mismatched type and wire arms.
- Compare hashes for escaped and unescaped spellings of the same text,
  composed and decomposed text, different names for identical text, and
  different values for one name in successive snapshots.
- Verify that named references carry exact graph edges and retain a
  read-only lifetime. Reject inline text values in the adopting edition,
  including attempted introduction through an older-edition boundary.
- Reject non-ASCII characters in names, comments, syntax, and decoded
  textual language fields outside a `Utf8` constant value. Reject raw
  tab and carriage return. Accept LF source framing and ASCII escape
  spellings for byte values.
- Verify compatibility with byte literals, ABI byte operands, external
  tool metadata, and historic v13, v14, and v15 packages. The old constant hashes
  and package identities should agree before and after the reader update.
