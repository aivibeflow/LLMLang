# Linux example consumers of the combined descriptor graph

The [combined publication](implementation-080-linux-descriptors.md) can now
serve a 43-function stdlib and five programs through the same syscalls
import. The [receipt](implementation-080-descriptor-consumers.json) records
each root's VersionHash, imports, binding selection, verification obligations,
conditional evidence and O0 and O3 build input digests. Hashes of structured
records use compact, sorted-key JSON and SHA-256.

## Exact selection

For a fresh Linux x86-64 store, import these directories in order under
`draft/`. There is one active version per package in this selection.

| Path | Selection |
| --- | --- |
| packages/profiles/linux-framing/builtin | Existing four primitives with explicit assumptions |
| packages/profiles/linux-descriptors/syscalls | 14 raw wrappers at `d314db903912958e9b19e98dc370d886a0fa6dab5123d2788029ccd971e772e1` |
| packages/profiles/linux-descriptors/libc | 11 bound callers and three private decisions |
| packages/profiles/linux-examples/{balance_ops,calculator_ops} | Three balance bindings plus private positive and four calculator bindings |
| packages/profiles/linux-descriptors/stdlib | 41 selected implementations and two portable alternatives |
| examples/profiles/linux-descriptors/* | Five independent single-main publications |

The stdlib build reaches builtin.trap, builtin.syscall and eight syscall
wrappers. These are stat, fstat, read, write, close, lseek, openat and fcntl.
The original fcntl acquisitions still duplicate standard descriptors using
command 1030 and minimum descriptor 3. The two portable rows for push_value
and append_bytes stay available, with the Linux-specific bindings selected.
The three private functions in libc decide scalar pthread conditions.
The balance helper package retains a separate private positive predicate,
`53a4817e0c160596b30d0c7def850e1b8c2f230f45833bafaf6f73d8f7f77d24`.
Both helper archives are byte-identical to their original publications. None
of the five mains calls libc. Its presence in the store does not make its
bindings, the five raw scalar wrappers or any private function a premise of
these programs.

The [numeric consumer check](../src/server/numeric_entry.rs) accepts a
second exact builtin and syscalls import pair. The stdlib VersionHash,
helper pins and contracts stay fixed. The checker still resolves each
binding and checks its operation, storage and File evidence.

## Why the consumers needed new receipts

The selected functions, signatures, public contracts, target scopes and
VersionHash values are identical to the comparison packages at
`9c53d03f44c62172c3ccfed6a4a03c7352359ea4`. Ordinary MCP replaced the
syscalls import on stdlib and 0009. Their previous packages fail with
MissingDependency against the 14-wrapper provider. The four stdlib callers
retain their direct import versions. Their old call obligations disagree
with the new transitive selection. Re-authoring the original entries
regenerated those obligations and the process case evidence. The runner
compares every archive file with the prior selection, allowing changes only
to direct syscall imports where applicable, obligations and run history.

| Consumer | Reached bindings | Process cases |
| --- | ---: | ---: |
| stdlib | 51 | Separate descriptor witness |
| 0001 hello | 8 | 5 |
| 0002 echo | 9 | 9 |
| 0003 calculator | 29 | 27 |
| 0009 raw hello | 3 | Separate write witness |
| 0010 balance | 20 | 14 |

Each store checks a stale syscall version in the resolved dependency list
and a wrong implementation for the write interface on every consumer.
The descriptor witness checks ordinary shared seek position and cleanup,
EMFILE, flag failure, incompatible access and an interrupted close. Raw hello
checks exact output, /dev/full, EINTR, short write, zero and over-report.
Native status remains unchecked. Process observations supply no new syscall,
loan or descriptor semantics. The stdlib report remains partially verified.
The reviewed descriptor transfers and the entry proofs remain conditional.
File.read_exact and the five complete entries 0004 through 0008 stay outside
this graph. No historical packages, existing framing import or labeled
selection changed.

## Reproduce

Use the Linux test toolchain for the combined publication. Supply a new
work directory. The checked-in publications suffice for both cold stores.

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server
server=$PWD/draft/build/server/target/debug/llmlang-server
python3 -B tools/bootstrap/check_descriptor_consumers.py "$server" "$work"
```

For independent publication and the additional six stale archive controls
per store, use the original example checkpoint in the local Git object
database. Choose a separate fresh output path. The comparison checkout
stays outside the active store.

```sh
previous=$(mktemp -d)
git archive 9c53d03f44c62172c3ccfed6a4a03c7352359ea4 \
  draft/packages/profiles/linux-examples draft/examples/profiles/linux-x86_64 |
  tar -x -C "$previous"
python3 -B tools/bootstrap/check_descriptor_consumers.py "$server" "$fresh" \
  --regenerate --previous-draft "$previous/draft"
```
