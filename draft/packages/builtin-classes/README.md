# builtin — structure edition (version 0.4.0)

This package is the `builtin` compiler-primitive subset on the structure
edition (`1.5.8.0.0`). The scalar builtin
([`draft/packages/builtin`](../builtin/README.md)) stays at version `0.3.0`
on edition `1.5.7.0.0`; a package pins exactly one of them, because
[dependencies must share the consumer's language
edition](../../docs/server.md). Structure-edition executables therefore pin
`builtin` version `0.4.0` from this directory.

The package holds the fourteen source primitive wrappers that structure
programs use for parsing and reporting: `write`, `to_owned`, `to_string`,
`push`, `push_str`, `len`, `is_empty`, `iter`, `iter_mut`, `zip`,
`is_ascii_digit`, `and_then`, `checked_mul`, and `checked_add`. The wrapper
sources and signatures are byte-identical to the scalar builtin's; the
edition-scoped identity domains give them fresh implementation identities, so
the [primitive registry](../../src/server/primitive_contracts.json) carries
one entry per edition under the same reviewable assumptions.

Version `0.4.0` deliberately ships a subset, not a full copy of the 128
scalar wrappers: new wrappers land here when a structure-edition program
needs them. Generic functions remain limited to source primitive wrappers in
a package named `builtin`, exactly as on the scalar edition.
