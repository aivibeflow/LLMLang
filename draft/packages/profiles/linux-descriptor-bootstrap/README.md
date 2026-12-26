# Linux descriptor graph with bootstrap stdio, framing and compiler

In a fresh Linux x86-64 unified-conformance state, use ordinary MCP
`import_package` with these directories in order.

| Package | Source | Functions | Bindings | Stored calls |
| --- | --- | ---: | ---: | ---: |
| builtin | [framing builtin](../linux-framing/builtin) | 4 | 4 | 0 |
| syscalls | [combined wrappers](../linux-descriptors/syscalls) | 14 | 14 | 14 |
| libc | [descriptor libc](../linux-descriptors/libc) | 14 | 11 | 27 |
| stdlib | [bootstrap provider](stdlib) | 25 | 25 | 22 |
| bootstrap_scalar_stdio | [four forwards](bootstrap_scalar_stdio) | 4 | 4 | 4 |
| bootstrap_spg_framing | [framing](bootstrap_spg_framing) | 55 | 55 | 147 |
| bootstrap_rust_compiller | [compiler](bootstrap_rust_compiller) | 35 | 35 | 62 |

The seven publications contain 151 functions, 148 bindings and 276 call
obligations. The first five include three private libc helpers. Libc can coexist
with the bootstrap consumer. The stdio build reaches four packages and
14 bindings (four forwards, five stdlib operations, four syscalls and one
builtin). Its linker omits the unreachable stdlib-to-builtin edge. The
provider receipt still commits to both declared stdlib imports.

## Exact selection

The 25-function stdlib keeps VersionHash
`8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`.
Its syscall import changes from
`e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d`
to `d314db903912958e9b19e98dc370d886a0fa6dab5123d2788029ccd971e772e1`.
The new provider input digest is
`4f059fa0b74ea4fc10211b95da9c1c2dd1026bfc79e1f9d1e96f7bb703224477`.

The stdio VersionHash remains
`f70491eabf661bb289473b93672cb784a29722c307249a2dd2dd72e713772ef7`.
Only stdlib import files and both packages' verification tables change.
The named source, signatures, contracts, implementations, manifests and
bindings match the original publications byte for byte. Reusing the old
stdio archive fails the call-obligation check. All four owner or transfer
queries and their assembly queries change. Keep the [43-function application
provider](../linux-descriptors/stdlib) in its separate state.

## Exact executable identities

The [original framing](../../bootstrap_spg_framing) and
[compiler](../../bootstrap_rust_compiller) remain selected by the
[original graph](../linux-framing). They require
`fd789f91b7e8f37ce589cd3778f971edbdef96ae3c48d2f1ab46bb10ab125889`.
The digest binds the stdlib version and all its declared imports.
Changing the syscall publication changes that input to the acquisition,
transfer, cleanup and renderer proofs, even when the selected I/O bodies
and the stdlib version stay identical. Comparing only VersionHash would
allow stale evidence.

Three canonical bodies in the original graph include the digest.
The descriptor selection records its exact pair using the existing
`// stdlib VERSION inputs DIGEST` named-source header. The header
identifies a candidate. Resolution checks its actual provider, required
interface and contract, callee and Linux target separately.

* `read_file` and `write_bytes` bind the new pair. `command` and
  `main` retain exact direct references to the replacement helpers.
  The dispatch checks that its scoped callees agree on one selection.
* `run_frame` binds the new pair. The compiler launcher pins that
  frame and records the pair for its own four I/O calls. The three
  projector subjects stay unchanged because their link guard uses
  the unchanged builtin and stdlib versions. The validator, renderer
  and project helper retain their implementations and replay their
  linked Rust proofs against the selected graph.

The [executable receipt](../../../reports/implementation-080-descriptor-executables.json)
records the six replaced bodies and their prior implementations, plus
the two new package versions, obligation tables, linked evidence and
build input hashes. The other 84 executable package functions retain their
named records. Use a clean state for each graph. Replacing only the
live syscall slot can strand consumers of the old pin.

## Reproduction

Use a locked server build with the `unified-conformance` feature, the
repository proof tools and Rust toolchain on Linux x86-64.

```sh
python3 -B tools/bootstrap/check_descriptor_bootstrap.py \
  draft/build/server/target/release/llmlang-server /tmp/descriptor-bootstrap-new
```

For the two executables run the following check. Include `--author` to
reconstruct them from the original named publications over MCP, check
wrong source digests and reject the reverse provider substitution.

```sh
python3 -B tools/bootstrap/check_descriptor_executables.py \
  draft/build/server/target/release/llmlang-server /tmp/descriptor-executables-new --author
```

Use fresh output paths. The [receipt](../../../reports/implementation-080-descriptor-bootstrap.json)
records the two selections separately. The primitive boundary stays
assumed and the File and stdio results remain conditional. Native process
observations do not establish kernel behavior, termination, errno
preservation, foreign loan release or File.read_exact.

The focused replay compares 36 transitive dependency checks, three
descriptor transfer proofs and four forward proofs. Both stores reject
three stale imports before installing the new stdio package, then reject
a wrong stdlib version, stale transitive receipt and swapped binding.
The original six-package state (builtin, nine syscalls, 25 stdlib
functions and all three consumers) replays 73 selected framing bindings
and 49 compiler bindings at O0, including the stock launcher receipt.
The combined stdio runs use O0 and O3. All native builds report
`unchecked`.

The seven-package replay builds both new executables at O0. Framing
selects 73 bindings and the compiler selects 49. File and SQLite
produce identical receipts. Each compiler build checks linked Rust for
the validator, reserved renderer, frame, project helper and launcher.
Native witnesses exercise the framing parser, compiler command and
projection paths, malformed inputs, I/O failures and reservation denial.
The two executable builds each reject the previous VersionHash.
