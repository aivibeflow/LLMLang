# One Linux x86-64 selection for the reviewed descriptor callers

The wave 6 tree already ships all four U123 builtin implementations in
[linux-framing/builtin](../packages/profiles/linux-framing/builtin).
The portable trap and the Linux x86-64 syscall, task errno and thread errno
bindings are unchanged. This profile reuses that publication and adds two
[dependent packages](../packages/profiles/linux-descriptors). Import these
three directories in order into a fresh store.

| Directory under draft/packages/profiles | VersionHash | Bound | Private |
| --- | --- | ---: | ---: |
| linux-framing/builtin | `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc` | 4 | 0 |
| linux-descriptors/syscalls | `d314db903912958e9b19e98dc370d886a0fa6dab5123d2788029ccd971e772e1` | 14 | 0 |
| linux-descriptors/libc | `9b3af87aa29504033e921cf66cb08c9b63a2e7a3d8481d86dd3ac92852692f47` | 11 | 3 |

The original nine-wrapper publication remains selected by the framing
graph. This additional graph combines those nine rows with dup, dup3,
fsync, ftruncate and fchmod under the [existing five-operation review](implementation-080-scalar-publication.md).
The new libc selects those five callers alongside close, lseek, errno_location,
errno_get, errno_set and errno_message. The three private pthread decisions
remain unbound. No probe interfaces or intermediate diagnostic-only version
were retained. The existing 602 labeled rows, historical fixtures and previous
consumer pins are unchanged. This work covers development publication only.

## Verification boundary

The [receipt](implementation-080-linux-descriptors.json) records each
implementation, interface, target scope, contract, private implementation set,
import selection, semantic archive digest, proof identities and O0 Linux
build input digest. Run comparisons retain obligation, toolchain and status,
excluding run ID and timestamp. The three private functions require separate
checks because their absence would leave the selected version unchanged.

The [errno adapter](../src/server/errno_adapter.rs) previously required
different versions of the same syscalls import for close and dup. It accepts
one additional exact version for the combined graph. Every call still checks
the builtin dependency, selected binding, primitive, operation-specific
correspondence and stored obligation. Caller queries include the provider
inputs. The five prior implementation and interface pairs recur in both
packages with fresh queries.

* Four primitive boundaries remain assumed. The raw syscall and errno slot
  assumptions are explicit in the receipt. All 14 ordinary transfers remain
  conditional.
* The libc report is partially verified. It contains 20 conditional errno
  checks, 20 verified pointer-origin checks, two diagnostic checks and six
  verified scalar procedures. The current errno slot requires exclusive
  access and stable selection. All descriptor interfaces here use raw integers.
* Native builds remain unchecked. No managed duplication or replacement,
  descriptor ownership, loan release, filesystem durability, liveness,
  pthread lifecycle or additional syscall authority follows. The other
  historical syscall implementations and File.read_exact remain outside
  this profile.

## Replay

For the original wave 6 replay, use the repository at
`8bec668b1c4ed77294a7e14ff8de000ccdc958e4`, its Linux verifier
environment and Rust 1.85.1. Choose a fresh path for `work`.

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server
python3 -B tools/bootstrap/check_linux_descriptors.py \
  draft/build/server/target/debug/llmlang-server "$work"
```

The [runner](../../tools/bootstrap/check_linux_descriptors.py) imports the
current framing providers, extends the syscalls workspace and publishes
libc through ordinary MCP. It compares independent commits to the checked-in
packages. File and SQLite each import clean Git checkouts and verify all
three roots. Use `--store file` or `--store sqlite` for cold replay alone.

Nine negative controls per store cover the incomplete obligation table,
missing combined dependency, conflicting publication, both prior import
pins, a changed dependent implementation, stale libc version, missing errno
postcondition and an unapproved getpid wrapper. A subsequent exact build
rechecks the original inputs. The [native witness](../../tools/bootstrap/linux_descriptors_witness.rs)
uses all eleven libc bindings together at O0 and O3. It observes shared seek
offsets, replacement, truncation, permissions, sync, close, unchanged errno
on success, EINVAL and EBADF paths and the bounded diagnostic on a local file.

## Historical replay and fresh verification

The historical runner above still requires exact equality. Its diagnostic
digest covers the complete ordered sequence checks, including the Z3
executable path and mapped files. The run identity also covers the server
executable and scalar tools. Matching version strings alone cannot reproduce
these identities. See the [origin records](implementation-080-linux-descriptors-origin-8bec668b.md).

For the current OSABI candidate, build the server from the current checkout
with the Cargo command above. Use a fresh work directory, set `server` to
the resulting binary and retain both archive commits (8bec668b and
bf1efebb) in local Git history. Missing historical bytes fail the audit.

```sh
PYTHONPATH=draft/build/server/tests:tools/bootstrap python3 -Bu \
  tools/bootstrap/qualify_linux_descriptors.py "$server" "$work"
```

The [fresh runner](../../tools/bootstrap/qualify_linux_descriptors.py)
reads the original receipt and libc runs from the immutable archive
commit. It checks all 52 run IDs against the original toolchain. It then
checks the separate [U133 evidence](implementation-133-runtime-requalification.md)
against its own receipt, 52 run IDs, toolchain, ordered runtime sources
and changed obligations. Provider versions, statuses and source digests
must agree across these publications. Neither origin grants approval for
the other. The runner measures the server and scalar tools and inspects a live Z3 process.
It authors the descriptor graph from the framing providers separately in
File and SQLite. Neither author imports the archived libc attempts. Each
new run must bind the measured toolchain, its own timestamp, the current
obligation and the independently produced outcome. The same toolchain must
produce the same receipt. A different toolchain gets its own run digest and
complete diagnostic rows, with every other receipt field unchanged.

Each store restores its new publication from Git in a separate state
directory. The complete authored and restored verification reports must
agree, as must the reports across stores. The ordinary mapping, binding,
assumption, provider, native and stale-import checks remain active. The
runner also refuses changes to tool identities, query and runtime digests,
obligation contexts, run toolchains and timestamps. Only after both
replays succeed does it write `$work/qualified.json` with the current
receipt, full report, toolchain and original provenance. The two package
directories retain their own run IDs and timestamps. This output records
a fresh execution and does not authorize reuse across toolchains.
The package remains partially verified and the native builds unchecked.
