# ADR-067 — Declare UTF-8 string values as named constants

- **Status** — Accepted on 2026-12-08
- **Date** — 2026-12-02
- **Scope** — UTF-8 language values, constant identity, and compatibility for source and repository packages
- **Related decisions** — [Package constants and closed enums](066-closed-enums.md) · [Package dumps](030-per-table-package-dumps.md) · [Language editions](038-composite-language-version.md) · [Synchronous I/O](060-stdlib-io-sync-files.md)
- **Design sources** — [Unicode and indexing comparison](../../research/language-design/RT-03/RESEARCH-SCENARIO-46-STRINGS-UNICODE-AND-INDEXING.md) · [Portable identity bytes](../../research/semantic-representation/RT-05/RT-05-PORTABLE-IDENTITY-BYTES.md)

## Context

An exact SPG reference lets several functions use the same named text
while retaining a dependency on its value. This requires a place to
declare the text and a rule for deciding whether two declarations
identify the same object. Source and wire formats may use UTF-8 as their transport encoding. The
language needs a separate rule for where non-ASCII text is admitted.

## Decision

### Permitted characters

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

### String declarations and references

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

### Logical row and identity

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

### Version-gated repository encoding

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

### Edition compatibility and migration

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

## Validation before claiming support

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
