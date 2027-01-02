# Library packages

Each directory is one reusable SPG package. The [example programs](../examples/README.md)
keep their own entry points, application logic and native drivers.
The [catalog](../build/server/tests/fixtures/maintained_feature_profiles.json)
lists the full version hash of each publication and its import order.

## Language text in published packages

The [distribution test](../build/library/tests/distribution_text.rs) checks
the decoded language fields of every current package and example against
[ADR-067](../adr/066-closed-enums.md#utf-8-string-constants). Keep names, signatures, rules
and comments in printable ASCII. Use LF between source lines. In byte
literals, spell non-printable data with ASCII escapes such as `b"\xff"`.
Descriptions, user requests and external documentation retain their own
encoding rules.

Run the checks from the repository root with the reference provider
environment described below.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --test distribution_text --test utf8_constants
```

This check does not change the language edition of an archive or enable
the `Utf8` constant writer. Preserve the exact decoded scalar sequence of
a named `Utf8` value. Do not apply NFC or NFD. If a source spelling must
change, publish a new revision and update the affected bindings, import
pins and evidence. Never rewrite an old snapshot in place.

## Provider selections

Use the [conformance server](../docs/server.md#author-a-unified-profile-package)
built with `--features unified-conformance`. For this catalog, set the
[reference provider and review environment](../build/server/README.md#primitive-provider-policy)
before starting the server. Import dependencies before
their callers with `import_package`. For example, to build the Linux
compiler, import `builtin`, `syscalls`, `stdlib` and `bootstrap_rust_compiller`
in that order. The same three providers work for the other bootstrap packages
and [examples 0001–0003](../examples/README.md#linux-x86-64-example-selection).
Example 0009 needs only `builtin` and `syscalls`.

| Package | Direct LLMLang imports | Purpose |
| --- | --- | --- |
| [builtin](builtin/README.md) | None | Primitive operations and their assumptions |
| [syscalls](syscalls/README.md) | builtin | Linux x86-64 raw syscall wrappers and unbound declarations |
| [stdlib](stdlib/README.md) | builtin, syscalls | Arithmetic, sequences, text, buffers and owned Linux files |
| [libc](libc/README.md) | builtin, syscalls | Linux descriptor operations, errno and private pthread policy helpers |
| [libm](libm/README.md) | None | Floating-point operations and their verification scope |
| [linux_net](linux_net/README.md) | None | IPv4 socket address construction and inspection |
| [darwin_io](darwin_io/README.md) | None | macOS AArch64 declarations for the System library |
| [bootstrap_scalar_stdio](bootstrap_scalar_stdio/README.md) | stdlib | Owned standard streams and byte transfers |
| [bootstrap_spg_framing](bootstrap_spg_framing/README.md) | stdlib | SPG frame validation and LZ4 decoding |
| [bootstrap_rust_compiller](bootstrap_rust_compiller/README.md) | stdlib | Linux bootstrap compiler |

Use the version and imports returned by the server as build expectations.
A declaration alone does not make an operation callable. For example,
[syscalls](syscalls/README.md#stored-declarations) describes which operations
have an implementation and which prototypes have no binding.

## Catalog inventory

Install `liblz4` and run `python3 -B tools/check_unified_coverage.py` from
the repository root.
It checks publications, selected implementations and stored proof records
across the libraries and examples. `runs` counts every recorded attempt.
`latest_outcomes` counts each obligation with a recorded result once per
publication. Conflicting results at the latest timestamp fail the check.
`without_attempt` counts call relationships that have no separate run.
Do not infer a proof for those calls from a successful build or a provider's
own result. See each package's README for its guarantees and assumptions.

## Linux byte joins

The [standard library](stdlib/README.md#buffers-text-and-decimal-formatting)
provides two byte joins. Both insert the separator between positions,
including empty ones. `join_owned(values, separator)` returns a `ByteVec`
and traps on capacity overflow. `join(values, separator, spare)` returns
`Result<Allocation<U8>, U8>`. Errors 1, 2 and 3 indicate length overflow,
reservation failure and a failed push respectively.

Only the joined prefix of an allocation is initialized.
[Echo](../examples/0002-echo/README.md) reserves one spare byte, appends
the newline and writes the initialized prefix. A failed join exits with
status 1 before the program acquires standard output.
