# Checked reservation for the maintained Linux echo caller

This U150 checkpoint follows `3c2cc351f81e1f0650757da5bf631866b6f2d6c9`.
The maintained [Linux output bodies](../src/library/canonical_ast/byte_output/templates.json)
already define both sides of a fallible allocation boundary.
The [ordinary MCP recipe](../../tools/bootstrap/check_linux_echo.py) selects
the Linux x86-64 `stdlib.join` provider for `0002-echo`.

## Selection

| Candidate | Existing behavior and compatibility |
| --- | --- |
| `stdlib.append_bytes` at `b2328050` | Bounded copy into an existing allocation. Its Bool reports available room. It owns no reservation. |
| `stdlib.join` at `f27ec019` in the older 0.9.42 package | Two arguments and an unconditional ByteVec result under `joins_byte_sequences(values, separator)`. An allocation error would require a different signature and caller contract. |
| `stdlib.cstring_from_bytes` at `b4199476` | Its failure variant identifies an interior NUL. Allocation denial cannot supply a truthful NUL position. |
| Unified reserved `stdlib.join` at `e2af93e4` | An immutable sequence of ByteVec values, a separator and a spare count. Success transfers an Allocation of bytes. Error 1 means size overflow, 2 means reservation refusal and 3 guards the bounded push. |
| Unified `0002-echo` | Requests one spare byte, appends a newline and writes only the initialized prefix. The existing caller chooses exit status 1 on join failure, before acquiring stdout. |

No catalog row, public signature or contract was replaced. In particular the
reserved join has fixed errors. The caller controls handling, without adding
a parameter to select a different provider error byte.

## Verification and limits

The existing exact provider, target, binding and stored caller obligations
are prerequisites. The [additional check](../src/server/stdio_entry/reserved_echo.rs)
runs on workspace and native replay. It binds the source and native queries,
caller body and contract, required interface and contract, selected stdlib
version and binding, and both solver inputs. The existing prefix induction
checks the separator and segment step. A second condition checks completion
with one spare byte for arbitrary payload length, allocator grant and I/O
outcomes. A successful newline push preserves every joined byte. A refusal
leaves no output owner or write. A moved owner has one cleanup obligation
on both successful and failed I/O exits. The assembled provider must appear
once with the checked lowering and parameter order.

These obligations rely on the closed source and runtime ownership semantics.
They do not prove OS behavior or allocator availability. Process cases and
the allocation observer measure concrete executions. Hosted stdio remains
`CHECKED_CONDITIONAL`. The broader stdlib graph retains its partial status.
Foreign loans, Linux File read_exact, general growth, non-byte owners and
partial initialization retain their existing gates.

## Reproduction

Build the server with `--features unified-conformance`. Use a fresh work
directory and the open Linux first-block catalog selected by
`unified_record_program_e2e.linux_providers`. In an isolated MCP session
restore that graph and run the first four stages of
[the extended recipe](../../tools/bootstrap/active_size_closure.py) through
`check_linux_checked_integer.author(client, True)`. Export that publication
with `regenerate_linux_io.clean_git_package` as `EXTENDED`. Its exact
VersionHash must be `f96461741c526807ab4eed20ccc1bde2ffbaa566769be0078d93f5aa0713db39`.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
SERVER=draft/build/server/target/debug/llmlang-server
for store in file sqlite
do
  python3 -B tools/bootstrap/check_linux_byte_output.py "$SERVER" "$WORK/join-$store" --join-only --store "$store"
  python3 -B tools/bootstrap/check_linux_echo.py "$SERVER" "$CATALOG" "$EXTENDED" "$WORK/echo-$store" --store "$store"
done
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- stdio_entry:: byte_output:: fallible_copy:: sequence_proof::join_needs --include-ignored
```

The isolated join witness uses five input sets, 256 separators and three
spare counts per build. It observes allocation and release counts, two
overflow paths, impossible and injected reservation refusal and an in-process
retry. The full caller recipe uses the maintained nine process cases. Each
cold executable also runs with non-UTF-8 arguments, exact-size denial, a
fresh-process retry, a failing stdout on `/dev/full` and four empty or mixed
argument cases. The existing test allocator hook traces the selected
reservation only when compiled with `trace_echo`. Both the successful retry
and the write failure must produce one reservation and one release marker
without a resize.

## Exact selected graph

File and SQLite replay agreed on the following identities. Each caller
verification first required the process cases, then passed all nine with
the exact join binding and both reservation checks. A diagnostic run with
the same caller and a smaller stdlib produced a different reservation query,
so the caller pin alone does not specify this proof.

| Item | Identity |
| --- | --- |
| builtin | `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc` |
| syscalls | `e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d` |
| stdlib | `dabed8955d13840a7f6db0cbdd4929b6554ca43ad03da80134588afb1f946944` |
| Join implementation | `e2af93e4b2559c61ff7f959174427179a8333d53bc9da6f03710cea4288d9b64` |
| Join interface | `70c28c7e8923192dfad94b4928fc9f47c9f1eac89d295c57e5866e50f1831908` |
| Join contract | `c8d4672d8c5786e2d87cb1b8828d99ea7b0ce0a416ab53b67f41874e3ddc4dae` |
| Echo implementation | `9fa81e123f985371de779b22cbad6603a2e9487a3f063e1966f9b0ed1ef4ef26` |
| Reservation query | `b4f55ed5bf228dce760ad44099ef84947539cfc4fdae243d2ee56743db7a7e3b` |
| Echo publication | `1bb6826585e3dce78a42b49d2ba9d5bbabc618916cdedce6709c85fa79ebf2c0` |
| Generated Linux executable source, both levels | `9916058c4c061a4caf08abc195e6e5b73c59da6298f0d3c92e64699ffb9dc865` |

For each publication 35 of 37 exported files matched byte-for-byte across
stores. Only the verification run dump and index differed. Their observed
histories were preserved. Both opposite-store imports reopened unchecked,
rejected stale build imports and passed O0 and O3. All 32 additional process
runs and 15,360 isolated join success combinations passed, alongside the
error and retry controls. The five focused server tests include ten solver
countermodels. Another 28 source, catalog and ownership regressions passed.
