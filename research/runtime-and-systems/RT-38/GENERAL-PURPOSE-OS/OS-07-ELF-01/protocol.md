# OS-07-ELF-01 — Identical static client on Linux and an emulated file service

Preregistration for [OS-07](../README.md#os-07-compatibility-environments),
`os-linux-abi/c2`, baseline `11ce81792ee439e27b6d19843e2e7fee3589e879`.
Publish this file, [fixture](fixture.json), [assembly](client.s),
[binding](pin.py), [driver](run.py), [candidate](service.py) and
[oracle](audit.py) in one reachable commit before any client execution.

> Compare a fixed unmodified ELF on Linux and the candidate using direct
> calls, errors, shared offsets and positioned reads. Independently check
> the result bytes and report unsupported operations and separate
> follow-up profiles.

## Route and scope

Can one userspace service implement the registered calls for an unchanged
static Linux client? Unlike the [libc plan](../../../../../plan-libc.md),
the test program has no source adapter, dynamic interpreter or library.
The native control runs the fixed image in a private directory. The
candidate executes those same machine instructions on Unicorn's x86-64
CPU with a Python file service and a private byte store. This is a
functional candidate for the stated c2 comparison. It establishes no
LLMLang implementation, native seL4 interception or performance claim.

Decide the route before comparing behavior. Restrict both arms to the
single pinned image. In the candidate the guest has only four mapped
segments and no native syscall forwarding. The only entry instruction
in this client's call sequence is SYSCALL. Pair each emulated instruction
site with exactly one service dispatch and independently check the
23 ordered sites and inputs. An unmatched site, unknown number,
unrecognized layout or incomplete exit prevents acceptance. This route
requires emulation. It leaves c1's native entry and collision analysis,
kernel changes and [ADR-084](../../../../../draft/adr/084-sel4-x64-end-to-end-verification.md)
proof obligations open.

```mermaid
flowchart LR
  A[Fixed assembly] --> B[Hash-checked static ELF]
  B --> C[Linux in private directory]
  B --> D[Unicorn and userspace file service]
  C --> E[Captured bytes and exit]
  D --> F[Captured bytes, exit and dispatch trace]
  E --> G[Independent byte and offset ledger]
  F --> G
```

## Input freeze and environment

Static preparation with GNU binutils 2.44 produced a 9,208-byte
ET_EXEC image twice with identical SHA-256
`200c4218ef3188d5c7cb93bc8b31a9509f0a8b852a86e0e1bde656c89aa69897`.
The entry is 0x401000. The four LOAD segments have R, RX, R and RW
permissions. Static inspection counted 23 call sites. No image was
executed, no instruction emulated and no candidate result obtained
during preparation. The driver rebuilds in each checkout, records
commands and diagnostics and requires this exact hash before loading.
It rechecks identity across arms. No patch, relink between arms,
preload, translation of guest source or dependency fallback is allowed.

Metadata checks found Linux 6.18.64 x86_64, effective UID 1000,
system CPython 3.13.5 and the tool digests in fixture.json.
A private wheel import confirmed Unicorn 2.1.4 with x86 support.
The driver checks the wheel, extracts it under its private working
directory and verifies the bundled library digest and mapped path.
The wheel is an external prerequisite. To prepare a fresh directory
before the offline commands, use

```sh
python3 -m pip download --only-binary=:all: --no-deps --no-cache-dir --dest "$WHEEL_DIR" unicorn==2.1.4
WHEEL="$WHEEL_DIR/unicorn-2.1.4-cp37-abi3-manylinux_2_17_x86_64.manylinux2014_x86_64.whl"
sha256sum "$WHEEL"
```

Use absolute paths. Require digest
`9d6e6dea140560de4ebd8446661f7ef84a357d428c14a3ef09dacd306ec8c239`.
Do not modify the system interpreter or permissions.

## Ordered comparisons

Use two clean detached checkouts at the same published revision.
Each builds the one client once. Use report bytes 41 42 43 and then
51 00 5a. Each pair has one native and one emulated invocation.
Run native first in the first checkout, service first in the second.
Begin each invocation with standard descriptors only and no open report.
The only named fixture file in the native client directory is report.
The candidate uses the corresponding bytes without guest path access
to the host. Each arm must leave the original input intact.

The client makes 20 measured direct calls then two stdout writes and
exit. The first write carries 20 signed little-endian 64-bit results
and eight bytes initialized to 7e. The second carries the first write's
return value. The exit signals whether the second wrote exactly eight.
Require 176 bytes of stdout, empty stderr and exit zero in each arm.
The native arm exposes recorded returns and explicit SEEK_CUR queries.
It provides no independent native register or instruction trace.

| Calls | Expected behavior |
|---|---|
| 1–3 | Missing openat gives -ENOENT. Read-only openat returns 3. dup gives 4 sharing position zero. |
| 4–7 | Read first byte on 3. Position on 4 is 1. pread64 on 4 at 2 returns the last byte. Position on 3 stays 1. |
| 8–11 | Read the middle byte on 4. Position on 3 is 2. Null destination read on 4 gives -EFAULT. Position stays 2. |
| 12–15 | Positioned EOF returns zero. Write to the read-only file gives -EBADF. Close 3 successfully and require -EBADF on its next read. |
| 16–20 | Read the last byte on 4, then EOF. Position is 3. Close 4 successfully. Repeated close gives -EBADF. |
| 21–23 | Write 168 bytes, then 8, exit 0. Require no surviving report slot. |

The independent oracle imports only the common source binding.
It specifies literal wire results, two payloads including untouched
sentinels, the complete dispatch ledger, register inputs and descriptor
states. Validate the file offsets after each emulated operation. Reject
any discrepancy even if both arms agree with each other. Record the
first mismatch and preserve original streams. No post-hoc exclusions.

## Controls and decision

After both original streams pass, mutate only the first stream.
Require 22 receipts with these exact reasons. Only the explicit
rejection type counts. An unexpected exception fails qualification.

| Mutation | Reason |
|---|---|
| omit | coverage |
| duplicate, swap-content | order |
| stale | source |
| tool | build |
| changed-elf | image |
| altered-input | store |
| wrong-exit | exit |
| short | length |
| errno | wire |
| read | payload |
| write | write |
| text | layout |
| missing-call | calls |
| instruction | pc |
| position | register |
| verdict | return |
| separate, advancing, leak | offset |
| time | clock |
| cleanup | cleanup |

Require four complete pairs, both builds, all byte and state checks,
all controls, zero command exits and successful cleanup for a positive
finding. A wrong byte, raw error, offset, grant or unhandled site
falsifies agreement. Missing prerequisites, timeouts, broken controls
and incomplete evidence preclude a positive decision. Compare outcomes
at the paired file and checkout level. Report per-arm elapsed costs,
pair differences and all failures. These two content cases and repeated
builds provide no statistical or speed inference. Keep c2 open for
independent review after publication.

## One series after publication

Verify R as the full published SHA reachable from PR #1098 before
running. Use two clean worktrees on /workspace/scratch with the same
pinned host and a new absolute OUT directory. Run from this experiment
directory. Use no network during the commands, no retries and no paid
runners. Stop on the first nonzero command exit. Preserve exact arguments,
elapsed times, exits, both streams and SHA-256 hashes including partial
attempts. Allow 5 seconds per build step, 3 seconds per native invocation,
2 seconds and 1,000 instructions per emulation, and 2 MiB of evidence.

```sh
timeout -k 2s 30s /usr/bin/python3 -B run.py "$R" first "$WHEEL" > "$OUT/first.jsonl" 2> "$OUT/first.stderr"
# Switch to the second clean checkout.
timeout -k 2s 30s /usr/bin/python3 -B run.py "$R" clean "$WHEEL" > "$OUT/clean.jsonl" 2> "$OUT/clean.stderr"
timeout -k 2s 15s /usr/bin/python3 -B audit.py "$R" "$OUT/first.jsonl" "$OUT/clean.jsonl" > "$OUT/checks.jsonl" 2> "$OUT/check.stderr"
```

## Support boundary for the report

Publish a matrix for the exact x86-64 static client, AT_FDCWD read-only
openat, dup, one-byte read and pread64, position-only lseek, close,
the two write roles and exit. Distinguish unsupported calls and flags
from observed errors. The candidate supplies no general ABI stack,
asynchronous signals, syscall restart or general pointer validation.
Separate later profiles must cover dynamic loading and libraries,
process creation, mappings, signals, futex, sockets and epoll, namespaces
and procfs, devices and ioctl, kernel modules and other architectures.
A native seL4 candidate needs the preceding c1 safety decision before
any such execution. Do not generalize success on the emulated route.
