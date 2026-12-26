# Linux descriptor graph with bootstrap stdio

In a fresh Linux x86-64 unified-conformance state, use ordinary MCP
`import_package` with these directories in order.

| Package | Source | Functions | Bindings | Stored calls |
| --- | --- | ---: | ---: | ---: |
| builtin | [framing builtin](../linux-framing/builtin) | 4 | 4 | 0 |
| syscalls | [combined wrappers](../linux-descriptors/syscalls) | 14 | 14 | 14 |
| libc | [descriptor libc](../linux-descriptors/libc) | 14 | 11 | 27 |
| stdlib | [bootstrap provider](stdlib) | 25 | 25 | 22 |
| bootstrap_scalar_stdio | [four forwards](bootstrap_scalar_stdio) | 4 | 4 | 4 |

The 61 functions include three private libc helpers. Libc can coexist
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

## Why the other two roots stay separate

The original [framing](../../bootstrap_spg_framing) and
[compiler](../../bootstrap_rust_compiller) require the [original
graph](../linux-framing). Their canonical bodies depend on
`fd789f91b7e8f37ce589cd3778f971edbdef96ae3c48d2f1ab46bb10ab125889`.

* The scoped File read and write helpers (current framing pins `1fad`
  and `0f72`) embed this digest. The dispatch checks the same I/O
  selection. MCP reports `incorrect File buffer selection`.
* The compiler's `run_frame` embeds the publication pair. The launcher
  pins the frame implementation. MCP reports
  `ordinary frame selected different I/O requirement`.

Moving either executable would require new canonical identities and
rechecking their callers, including the renderer and startup proofs.
Rekeying stored obligations alone cannot satisfy those source guards.
Import the selected graph into a clean state. Replacing the live syscall
slot first can strand existing consumers of the old pin.

## Reproduction

Use a locked server build with the `unified-conformance` feature, the
repository proof tools and Rust toolchain on Linux x86-64.

```sh
python3 -B tools/bootstrap/check_descriptor_bootstrap.py \
  draft/build/server/target/release/llmlang-server /tmp/descriptor-bootstrap-new
```

Use a fresh output path. The [receipt](../../../reports/implementation-080-descriptor-bootstrap.json)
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
