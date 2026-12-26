# Ordinary Linux I/O wrapper correspondence

The current linux-framing syscall selection
`e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d`
has nine individually reviewed conditional calls. The combined
[descriptor selection](implementation-080-scalar-emission.md) retains those
nine implementations and adds five scalar wrappers.

An emitted body can remain unchanged when same-typed declarations are
exchanged. Examples include the directory descriptor and flags of openat,
the fd and command of fcntl, and fd and whence on either side of libc.lseek.
The existing checks for individual File paths did not provide one common
post-lowering comparison for standalone public syscall builds. No incorrect
emission was observed in the current catalog.

The server now validates the assembled Rust unit before replacing transient
call obligations. For each selected ordinary scoped call it re-resolves the
primitive from the canonical caller, exact interface, required and provided
contracts, target and reviewed provider inputs. The resolved edge must equal
the complete recorded outgoing set. The comparison uses the validated
seven-word projection and the source signature independently of the Rust
emitter. It checks the unique function declaration, parameter names in slot
order, widths, result, guard, raw symbol and all words including padding.

| Wrappers | Specific checks |
|---|---|
| read, write | Exclusive or shared slice, count bound, address and extent positions |
| open, openat | C string, signed flags and directory fd where present, 16-bit mode |
| close, fcntl | Descriptor, command and full argument where present |
| lseek | Full signed offset and distinct unsigned fd and whence slots |
| stat, fstat | Path or fd and exclusive 18-word output representation |

The errno path also compares the resolved call set with the replayed plan,
and checks the close and lseek declarations alongside the existing block
comparison. The checks concern Rust correspondence. They add no Linux result,
memory, ownership, fcntl command, replacement, durability or restart premise.
The checks do not authorize pipe2 or poll.

## Identity control

An initial placement inside native.rs changed the primitive runtime digest,
which includes that entire file. This caused an exact stored errno obligation
refusal and mismatches in the freshly authored libc obligation table and
managed receipt. That placement was discarded. The final build runs the
comparison at the server boundary after lowering, preserving the original
runtime inputs. No runtime digest component, published receipt, contract or
catalog entry was edited or exempted.

## Focused replay

Run from the repository root with the pinned Linux toolchain, strace and
fresh work paths.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- scoped_emission:: errno_adapter::scalar_emission:: dependent_syscall::
server=draft/build/server/target/debug/llmlang-server
python -B tools/bootstrap/check_io_emission.py "$server" /tmp/linux-io-emission
python -B tools/bootstrap/check_scalar_emission.py "$server" /tmp/linux-errno-emission
```

* Four focused Rust tests passed, including altered declarations, raw symbols,
  buffer positions, guard strictness, layout, padding, missing selections and
  changed required contracts on actual emitted functions.
* Both stores authored, verified and committed the nine wrappers, exchanged
  clean Git checkouts, reopened and verified twice. Each matched the exact
  nine conditional query, contract and obligation IDs, refused nine changed
  operands without advancing the workspace and reproduced generated source
  `59981061627c4a916a5890fddd5b36873075309062dd4a733a137f998294df05`.
* The combined publication reproduced all 52 libc obligation IDs and outcomes
  on both stores, 40 PROVED_UNDER_ASSUMPTION and 12 VERIFIED. Both fresh runs
  used toolchain `d10ee08b64b10286285e3e4fd29a79866ad118a1b898d94c7fe6753cfb0c88f7`.
  The archived toolchain differs. No archived verdict was promoted. Six
  caller changes per store were refused. O0 and O3 witnesses passed unchecked.
* The strict historical `check_linux_descriptor_transfer.py ... managed`
  comparison still fails on the three implementation query hashes. The
  [archived fixture](implementation-080-descriptor-transfer.json) matches
  version, imports, bindings, implementation roster and obligation digest.
  Its nested query inputs are not serialized there, so the individual
  changed premise cannot be attributed from this comparison. The separate
  fresh replay checks the complete conditional queries and six paths per
  stream, including the exact fcntl duplication, cleanup and seek pins.
  Both stores refused the seven managed mutations and passed the unchecked
  traced native control. Current generated stdio source digest was
  `1a8d1f61dc29f6e151cff1b789ee810e253c43529f550df5a3d231d926aa96ed`.

| Managed implementation prefix | Fresh conditional query on both stores |
|---|---|
| a1566fb6a00d | `841a7bb43510440f286462176cfd27ea1b677a64327d95e5a04904f6c3018865` |
| a881d7c90ac5 | `ccbd0a3f896a31b2a5ee0e05493f4652b57530831656c3f53b1a40834a9e054a` |
| e0e19cbed570 | `c824b03e0bea3cccb92457e59427dea7dc27d583608e1e9b9fbd0165e2705f4a` |
