# RT-13 inherited pipe EOF and descriptor release across Linux and WASI

Study `backend-effect-portability/c2`, experiment
`RT13-PIPE-EOF-PORTABILITY-01`, baseline `0bbb18f085bb698f70aa097c48a192b5d7f0ee54`.
The package at `8b162e75` identifies the prior raw tool receipt and exact
emulated profiles. The [revision audit](../../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not establish their selection
before execution from `8088b993fc11322eb3023d26b358d114ee1f71b6`.
Updated 2026-12-20. The bounded experiment supports a shared ordered effect
trace and actual descriptor release for the exercised profiles. The
wider target matrix criterion remains open.

## Question and mechanism

The [positioned-file comparison](../POSITIONED-DESCRIPTOR-PORTABILITY-01/REPORT.md)
tested independent file cursors, access modes and final file content.
A pipe has no file cursor and its end-of-file result depends on the
producer closing its write end. This experiment asks whether an inherited
real pipe produces the same byte and resource observations on an identical
C workload compiled to Linux ELF and to a loaded WASI Preview 1 module.

The harness creates a real anonymous pipe, makes one write within
`PIPE_BUF`, closes its sole producer write end and starts the executable
with the reader installed at standard input. It uses five bytes
`41 42 43 00 7a` or an empty payload. The zero-length read and invalid
descriptor read precede ordinary reads. The subsequent exact bytes and
buffer sentinels distinguish no effect from consumption or buffer mutation.
Two requests for three bytes show the five-byte case's short second read.
Two more reads sample EOF after the data drains. The workload closes
descriptor zero, probes it, reads it and attempts a second close. No open
intervenes between close and that probe, so descriptor reuse is outside
the scope.

```mermaid
flowchart LR
  P["Harness writes five bytes or none and closes producer"] --> I["Inherited pipe reader at fd 0"]
  I --> Z["Zero-length and invalid reads"]
  Z --> R["Read data, then observe EOF twice"]
  R --> C["Close reader once"]
  C --> V["Probe and refuse stale read and repeated close"]
  V --> H["Same-process OS descriptor check"]
```

The diagram shows the order shared by Linux and WASI. In WASI the imported
`fd_close` could theoretically retire only a guest descriptor-table entry.
A separate Node `fs.fstatSync(0)` tests the actual host descriptor while
the host process is alive. The Linux runner likewise checks that standard
input is a FIFO and separately probes the descriptor after the workload.
In QEMU user mode that probe and the guest syscalls use QEMU's Linux syscall
translation to the shared kernel. The host owns pipe creation. The WASI
module declares only `fd_read`, `fd_fdstat_get` and `fd_close` and
requires neither guest pipe creation nor a filesystem preopen.

## Executed observations

| Profile | Five-byte reads, bytes returned | Empty reads, bytes returned | Descriptor after release |
| --- | --- | --- | --- |
| Native Linux x86-64 GCC | 3, 2, 0, 0 | 0, 0, 0, 0 | Same-process `fcntl` gives EBADF |
| Linux AArch64 Clang in QEMU user mode | 3, 2, 0, 0 | 0, 0, 0, 0 | Guest `fcntl` gives EBADF, confirmed in syscall trace |
| Linux RV64GC Clang in QEMU user mode | 3, 2, 0, 0 | 0, 0, 0, 0 | Guest `fcntl` gives EBADF, confirmed in syscall trace |
| Clang wasm32 in Node WASI | 3, 2, 0, 0 | 0, 0, 0, 0 | Guest fd probe and independent Node host `fstat` give EBADF |

Each profile returned all original bytes in order. The zero-length input
read returned zero bytes and left sentinel bytes unchanged. The invalid
descriptor read, stale read and double close returned normalized BADF.
The raw error values differ, Linux `9` and WASI `8`. The rejected
reads preserved both the guarded buffer and the prefilled count
`0x7fff`. Removing the WASI read import caused a WebAssembly link error
before any WASI call. The host descriptor remained open in this control.

Both replays build and execute all four O2 profile artifacts with the two
input cases per profile and an additional missing-import control on WASI.
The [same C body](case.c) runs on every target. Linux [adapter](linux.c)
and WASI [adapter](wasi.c) invoke actual descriptor APIs. The QEMU
`-strace` and [Node forwarding log](host.mjs) independently confirm
effects and errors. Exact compiler, runtime, interpreter and libc identities
match the [prior pin](../POSITIONED-DESCRIPTOR-PORTABILITY-01/raw-observation.json).
The [raw observation](raw-observation.json) records the loaded module and
binary digests and executable results. Inspection additionally checks target
machine types, Linux emulated interpreter and loaded libc and the exact
WASI import set. Both replays produced identical raw SHA-256
`b3799cb82cdd6a19b59a5658ffe9abf1521fa043c7306d1934cd5c1b7023af0e`.

## Review and limits

The [auditor](audit.py) reconstructs each count and guard buffer from the
declared payload, checks each raw errno and the independent release probe,
then compares normalized traces across executed lanes. It rejects five
offline mutations per profile covering invalid-read buffer pollution,
incorrect short count, lost EOF, an open host descriptor and falsely
successful repeated close. The table shows discrete state observations.
A performance chart would not contribute here. [Derived evidence](evidence.json)

This predicts compatibility for programs restricted to an inherited
pipe and this ownership boundary. Stand-alone WASI guest pipe creation
is unavailable through this fixture's imports. Async waiting,
cancellation, producer lifetimes with multiple writers, concurrent close
and resource handoff remain open. All four profiles share one Linux kernel.
The ARM and RISC-V observations are user-mode emulation, while WASI uses
Node on the same host. Exact LLMLang lowering and the full target matrix
need independent evidence.

To reproduce, use the exact unpacked tools and sysroots of the previous
[tool setup](../POSITIONED-DESCRIPTOR-PORTABILITY-01/REPORT.md#reproduction-and-next-scope)
from this study directory. The flags are the same as that runner.

```sh
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B check.py --gcc /usr/bin/gcc \
    --clang "$bundle/bin/clang-19" --clang-libraries "$bundle/lib/x86_64-linux-gnu" \
    --linker "$bundle/bin/ld.lld-19" --wasm-ld "$bundle/lib/llvm-19/bin/wasm-ld" \
    --node "$(command -v node)" --readelf /usr/bin/readelf \
    --qemu-aarch64 "$bundle/bin/qemu-aarch64" --qemu-riscv64 "$bundle/bin/qemu-riscv64" \
    --sysroots "$sysroots" > "seed-$seed.json" || exit 1
done
python3 -B audit.py seed-37.json --compare seed-91.json
```
