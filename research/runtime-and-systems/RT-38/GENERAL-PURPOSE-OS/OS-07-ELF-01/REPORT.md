# OS-07-ELF-01 — Four Linux and Unicorn pairs agree on the static read client

**All four pairs produced byte-identical 176-byte records and zero exits.**
The [registered comparison](protocol.md) passed for one static x86-64
ELF, two three-byte inputs and two clean checkouts. Keep
[os-linux-abi/c2](../README.md#os-07-compatibility-environments) open
pending independent review. The candidate is a Python file service
running behind an emulated CPU. The native seL4 entry question c1
remains open.

## Provenance and commands

Both detached worktrees were clean at the published registration
`129eb1e810244126a747f33eb811eaa15c80a6ac`, experiment tree
`36f8e01027e17007e158c92f4d78828d6f791c9b`. The registration was
reachable from the local integration copy's shared remote-tracking
branch. The [binding](pin.py) verified the frozen source bytes,
Linux 6.18.64 x86_64, UID 1000, CPython 3.13.5 and tool digests.
The [driver](run.py) checked the local Unicorn 2.1.4 wheel and loaded
library against the [fixture](fixture.json). No network or permission
changes were needed for execution.

The [first stream](raw/first.jsonl) ran Linux before the service for
each input. The [clean stream](raw/clean.jsonl) reversed the order.
Each stream preserves the two successful build commands, ELF identity,
four invocations and cleanup. The two builds of [client.s](client.s)
produced the same 9,208-byte ET_EXEC with SHA-256
`200c4218ef3188d5c7cb93bc8b31a9509f0a8b852a86e0e1bde656c89aa69897`.
The image hash matched before and after each invocation. There were
no exclusions, retries or missing records.

| Command | Exit | Elapsed ns | Stderr |
|---|---:|---:|---|
| First series | 0 | 910,834,457 | [Empty](raw/first.stderr) |
| Clean series | 0 | 821,722,864 | [Empty](raw/clean.stderr) |
| Registered audit | 0 | 169,222,740 | [Empty](raw/check.stderr) |

The [command record](raw/run.json) preserves exact arguments, working
directories and stream hashes. Total command time was 1,901,780,061 ns.

## Evidence against c2

| Requirement | Evidence |
|---|---|
| One unchanged ELF and direct calls | Linux executed the static client directly. The [service](service.py) loaded the same four segments and handled every guest call in memory. Each of four service invocations recorded all 23 instruction sites with no pending site at exit. No guest syscall was forwarded to Linux. |
| Errors | Both arms returned -2 for the missing file, -14 for a null read destination and -9 for a write to the read-only handle, a read through a closed handle and a repeated close. Neither input changed. |
| Shared offsets and positioned reads | Opening returned 3 and duplication returned 4. A read through 3 advanced both to 1. A positioned read at 2 through 4 returned the last byte and left the position at 1. Reading through 4 advanced both to 2. The failed read and positioned EOF left that position unchanged. Descriptor 4 survived closing 3, read the last byte again and reached EOF at 3. |
| Independent byte check | The [oracle](audit.py) checked the two literal expected packets field by field, plus register inputs, call sites and descriptor states on the emulated side. The [receipts](raw/checks.jsonl) show both original streams passed and all 22 mutations failed for the specified reasons. |
| Unsupported operations | The support boundary and separate follow-up profiles below apply to this client only. |

```mermaid
sequenceDiagram
    participant F as Descriptor 3
    participant O as Shared open file
    participant D as Descriptor 4
    F->>O: Read byte 0, advance to 1
    D->>O: Positioned read at 2, stay at 1
    D->>O: Read byte 1, advance to 2
    F->>O: Close first reference
    D->>O: Read byte 2, advance to 3
    D->>O: EOF then close last reference
```

Each stdout begins with these 20 signed little-endian 64-bit values
in call order.

```text
-2 3 4 1 1 1 1 1 2 -14 2 0 -9 0 -9 1 0 3 0 -9
```

The next eight bytes were `41 43 42 7e 7e 43 7e 7e` for `41 42 43`
and `51 5a 00 7e 7e 5a 7e 7e` for `51 00 5a`. The embedded zero
survived as data. Slots left untouched retained the 7e sentinel.
The last eight bytes encoded 168, the first stdout write count.
The client encoded success of the eight-byte trailer write in its exit.

## Paired costs and controls

Elapsed times are per invocation in nanoseconds. Each difference is
service minus Linux on the same checkout and content.

| Run | Input hex | Linux | Service | Difference |
|---|---|---:|---:|---:|
| first | 414243 | 515134 | 10775556 | 10260422 |
| first | 51005a | 1033994 | 4288613 | 3254619 |
| clean | 414243 | 1913067 | 12232571 | 10319504 |
| clean | 51005a | 551024 | 2970468 | 2419444 |

The Linux intervals total 4,013,219 ns including subprocess startup.
The service intervals total 30,267,208 ns including CPU setup, loading
and tracing. The different costs and small fixed roster preclude a
performance conclusion. The controls mutated evidence only. They
covered missing, duplicate and stale records, content swaps, changed
images and outputs, errors, layout, register and position changes,
missed dispatches and cleanup. An archive-only [recount](recount.py)
checked digests, recomputed bytes from the input and read offsets,
checked signed errors and summed all intervals without invoking either
arm. Both checks depend on the captured data and the same host.

## Support boundary and follow-up profiles

| x86-64 static profile | Observed | Outside this comparison |
|---|---|---|
| openat and dup | AT_FDCWD, fixed local names, read-only and one duplicate | Other directories, paths, flags and descriptor allocation patterns |
| read, pread64 and lseek | One-byte reads, offsets 2 and 3, EOF, null destination, SEEK_CUR with zero delta | General pointer checks, large or partial I/O, arbitrary seeks |
| close, write and exit | Report close, denied file write, two stdout writes and exit 0 | Mutable files, other streams, process teardown semantics |
| Loader and dispatch | Four fixed segments and the registered SYSCALL sequence | Other images, general ABI stack, restart, signal delivery and native register tracing |

Separate profiles are needed for dynamic loading and libraries, process
creation, mappings, signals, futex, sockets and epoll, namespaces and
procfs, devices and ioctl, kernel modules and other architectures.
No cross-program compatibility, hardware isolation, LLMLang execution,
seL4 interception or [ADR-084](../../../../../draft/adr/084-sel4-x64-end-to-end-verification.md)
proof follows. A native seL4 route requires its own c1 decision.

## Reproduction

Run `/usr/bin/python3 -B recount.py` here for archive arithmetic only.
For a fresh paired study follow the [frozen commands](protocol.md#one-series-after-publication)
at the registration SHA with two clean trees, the pinned wheel and
an empty external output directory. For a checker-only replay use
the registered audit command at that SHA with the absolute paths of
the two archived JSONL streams. Fresh elapsed times need not match.
