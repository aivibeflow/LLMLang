# RT-13 three LLVM modes on an AArch64 guest

- **Study** `backend-mode-alternatives`, criterion c3
- **Experiment** RT13-MODE-AARCH64-PORTABILITY-01
- **Applicability revision** `f26265f06552d5b84cd64d3db69ffda442ce066d`

The [native comparison](RT-13-MODE-WARM-LOOP.md) measures three LLVM
routes on x86-64. The [AArch64 protocol](MODE-AARCH64-PORTABILITY-01/protocol.json)
reuses its checked-add source, 4,596-case oracle and callback driver on
QEMU 10.0.13. It tests portability of the shared Debug, Release and JIT
workload across the two ABIs.

The [runner](MODE-AARCH64-PORTABILITY-01/run.py) checks each executable's
AArch64 machine field and obtains dependency identities from the loaded
guest interpreter. The guest LLVM 19.1.7 target machine generates the
AArch64 JIT entry in the guest. All modes validate complete status, output
and ordered callback traces before timing.

```mermaid
flowchart LR
    I["Pinned source and independent oracle"] --> A["AArch64 AOT O0 and O3"]
    I --> J["Guest LLVM ORC materialization"]
    A --> C["Shared guest callback driver"]
    J --> C
    C --> R["Full reference check and reversed-order control"]
    R --> T["Separate emulated warm-loop measurement"]
```

All four builds, two original and two path-mapped, agree on all 4,596
reference observations per mode. Every reversed-effect control rejects on
3,661 cases. Each original seed times 4,596,000 calls per mode, totaling
27,576,000 timed calls.

| Emulated mode | Warm milliseconds, seed 37 / 91 | Runtime dependencies including interpreter | Distinct ELF digests before / after maps |
| --- | ---: | ---: | ---: |
| LLVM AOT O0 | 474.64 / 503.12 | 2 | 1 / 1 |
| LLVM AOT O3 | 448.57 / 490.87 | 2 | 1 / 1 |
| LLVM ORC O3 | 472.90 / 551.62 | 16 | 2 / 1 |

![Observed AArch64 emulated warm durations](MODE-AARCH64-PORTABILITY-01/emulated-warm.svg)

ORC materialization took 769.41 and 812.49 ms in the original runs.
Each row has two emulated observations under Linux-user QEMU.
These measurements do not rank physical AArch64 performance.

AOT digests and dependencies match across the two original roots. The
original ORC launcher digests differ. The
[path-map follow-up](MODE-AARCH64-PORTABILITY-01/orc-identity-protocol.json)
maps the generated and guest prefixes during compilation. Both mapped
ORC launchers have the same digest and reproduce the same dependencies
and observations.

## Reproduction and remaining scope

The [lock](MODE-AARCH64-PORTABILITY-01/packages.json) identifies 19
public Debian packages in the arm64 index bound by the
[archived signed release](MODE-AARCH64-PORTABILITY-01/debian-trixie.InRelease).
The [acquisition runner](MODE-AARCH64-PORTABILITY-01/acquire.py) checks
each package digest, size and architecture. The setup diagnostics
identified C++ include ordering, missing pinned Linux UAPI headers,
and the need to link the locked GCC support archive for outline atomics.
The resulting guest setup uses no host package installation.

Use the cached LLVM 19.1.7 tools and QEMU as in the
[guest runtime replay](RT-13-FENV-SCOPE-PORTABILITY.md#reproduction).
Run `acquire.py GUEST CACHE` in a private scratch filesystem, then
`taskset -c 4 python3 -B run.py --checkout REPOSITORY --tools TOOL_CACHE --guest GUEST`.
Repeat from a second extracted guest root and pass `--normalize` to
both roots for the mapped pair. The
[checker](MODE-AARCH64-PORTABILITY-01/compare.py) takes the archived
original pair followed by the mapped pair and recomputes the
[summary](MODE-AARCH64-PORTABILITY-01/summary.json) and chart using
`--chart`. The SVG parses locally.

Physical AArch64 performance, separate mode-specific alternatives and
maintained JIT source-debugger behavior remain open. The shared-mode
portability and cross-root maintenance comparison advance c3 without
an adoption decision. Hosted Mermaid rendering was outside verification.
