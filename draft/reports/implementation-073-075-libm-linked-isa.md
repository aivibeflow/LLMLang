# Linked instruction evidence for the Linux x86-64 libm providers

**All 21 external premises remain pending.** The [sample receipts](implementation-073-075-libm-linked-isa.json)
bind two Rust consumers to the exact recovered [builtin and libm publications](implementation-073-075-libm-builtin-routing.json)
from 269f1313a0a533250a2a2009f7ae8af94f896cdd. All thirteen implementation
routes matched. No outcome was selected. The publication remains
PARTIALLY_VERIFIED and the Rust build remains unchecked. These are test
images, with no authorization for a downstream executable.

## Independent ISA comparison

The reference is the QEMU 10.0.13 x86 TCG implementation from the
[Debian source archive](https://deb.debian.org/debian/pool/main/q/qemu/qemu_10.0.13+ds.orig.tar.xz),
SHA-256 `6a0888e806c2ffc0c5f0733e974f9aea55491950d3c47c98669c8b236dde59ae`,
checked against the [source descriptor](https://deb.debian.org/debian/pool/main/q/qemu/qemu_10.0.13+ds-0+deb13u1.dsc).
The vendor PDF endpoints returned HTTP 403. This comparison uses an executable
ISA model independent of the compiler. The emulation tests use the same
model family and do not independently establish vendor conformance.

All references below are relative to `target/i386` in that archive.
D denotes `tcg/decode-new.c.inc`, E denotes `tcg/emit.c.inc` and S denotes
`ops_sse.h`. The [audit](../build/server/tests/libm_linked_isa.py) fixes
the complete instruction bytes and checks the linked operands with iced-x86.
The comparison to TCG source is manual. For legacy packed instructions
the operands are XMM0 destination and XMM1 source. The mandatory 66 prefix
selects the 128-bit form. Lane zero is least significant. No memory form
of the arithmetic instructions is admitted here.

| Linked form | Required capability | Compared normal result and model location |
|---|---|---|
| PADDB, PADDW, PADDD | SSE2 | 16 byte, 8 word or 4 dword sums modulo lane width. D1441–43, E834–36 |
| PADDUSB, PADDSW | SSE2 | Clamp byte sums to 0…255 or signed word sums to −32768…32767. D1423,1433, E839–40 |
| PSHUFB | SSSE3 | Each control byte with bit 7 set produces zero, otherwise its low nibble selects a source byte. D591, E946, S1450–68 |
| PMULLD | SSE4.1 | Low 32 bits of each dword product. D629, E863 |
| CRC32 EAX, ECX | SSE4.2 | F2 0F 38 F1, dword source, reflected Castagnoli update over 32 low-first bits, polynomial 0x82f63b78, no complements. D765–80, E1900–06, S2117–27 |
| EXTRQ XMM0, XMM1 | SSE4a | Register control, byte 1 low six bits give start, byte 0 low six bits give width with zero decoding as 64. Only low U64 observed. Require the provider's clipped width so start plus width ≤64. D500–10,1361, E2014, S894–909 |
| HADDPD | SSE3 | Sum adjacent binary64 lanes of the first operand into low and second into high. D1362, S962–79 |
| UNPCKLPD, UNPCKHPD, ADDPD | SSE2 | Interleave low and high pairs separately, then sum corresponding binary64 lanes. D1173–74,1343. This fallback still uses the ISA |
| VMOVD XMM0, EAX then VCVTPH2PS XMM0, XMM0 | AVX and F16C | Zero-extended half bits, low result exact for non-NaN, non-subnormal half inputs. D1358,601, E1034, S592–600 |
| VCVTPS2PH XMM0, XMM0, 0 then VMOVD EAX, XMM0 | AVX and F16C | Low non-NaN binary32 rounded to half, including overflow. Immediate bit 2 clear selects low two bits, zero means nearest even. D515–16,864, E4246, S602–16 |
| VCVTPH2PS, SQRTSS XMM0, XMM0, VCVTPS2PH immediate 0, VMOVD out | AVX and F16C plus baseline SSE | Ordered nonnegative half including −0, exact widening, binary32 nearest-even square root, then half nearest-even. D1103,1205, S552,592–616 |

The [conditional source proofs](implementation-073-075-libm-instruction-review.md)
cover the proposed data routing. In particular EXTRQ clipping happens before
the instruction. The horizontal source canonicalizes NaN to 0x7ff8000000000000.
The [half observability limits](implementation-073-075-libm-guarded-float.md)
remain in force. No computed NaN payload or unobserved upper lane is promised.

The profile assumes Linux x86-64 with OS-preserved XMM state and SSE2
(leaf 1 EDX bit 26). Per `cpu.h` 702–736,786, leaf 1 ECX bits 0,9,19,20
correspond to SSE3, SSSE3, SSE4.1, SSE4.2. Extended leaf 0x80000001 ECX
bit 6 is SSE4a. F16C dispatch requires all of leaf 1 ECX bits 26–29
(XSAVE, OSXSAVE, AVX, F16C) and XCR0 bits 1 and 2. D2445,2481–88 and
`helper.c` 36–45 check AVX state including CR4.OSXSAVE and XMM/YMM state.
This source comparison does not establish that a physical CPU reports
features accurately or keeps them stable across migration.

## What was checked

* The ordinary cold MCP build used only package files and state. Runtime,
  component registry, version pins, provider interfaces and the complete
  build review matched the prior packet. Each receipt records the compiler,
  server, generated source, archive, test source, executable, individual
  function hashes, image-relative addresses and proposal IDs. Temporary
  paths may change executable hashes on replay. Bind a new receipt per link.
* For each forwarder, provider and four detector functions plus XGETBV
  helper, the audit compares ELF function bytes against the rlib object.
  It masks four-byte PC32, PLT32 and GOTPCREL relocations and permits the
  specific GOTPCREL 48 8B 05 to 48 8D 05 relaxation. It checks the direct
  provider and capability call targets separately. Other relocated targets,
  indirect callees and the entire linker transition remain outside the check.
* The intraprocedural graph uses decoded branch targets and fallthroughs,
  treats calls as returning normally, and ends paths at RET, UD2 or terminal
  unwind/panic calls. Each direct provider call dominates normal return.
  Each optional query loads the exact mask, calls cpu_supports and tests
  AL bit 0 before JNE. No jump can enter the middle of this sequence.
  Removing the positive edge disconnects every optional site, including
  AVX moves. Removing the negative edge disconnects the horizontal fallback.
  Each arm retains a return. The audit checks the mask-test helper bytes,
  initialization call links, the 0x3c000000 comparison dominating XGETBV(0)
  and the XCR0 mask comparison. Cache correctness and detector dataflow
  remain conditional.
* For the four arithmetic regions the audit checks private stack operand
  displacement, 0x1f80 initialization, STMXCSR, LDMXCSR, arithmetic and
  restoration from the saved location without interior entry (D358–59).
  Separate emulated probes start with invalid sticky set and inexact clear
  in each rounding mode. Half conversion at a tie, sqrt(2), exact widening
  and both horizontal paths returned expected values and restored MXCSR.
  Software half fallbacks were tested under the ordinary environment only.
* The native host exposed all six optional features except SSE4a. Under
  QEMU max all six were present. Under the masked profile all six were absent.
  Both consumers passed on each profile, including 65,536 half inputs and
  65,536 EXTRQ controls. Guest translation logs identify sites by symbol
  and PC. A second run with execution logging and chaining disabled checks
  that the corresponding blocks ran. All thirteen providers ran on both
  profiles. Masked traces contained the five baseline packed adds and three
  horizontal fallback instructions, with no optional sites. Block entry
  evidence does not establish every instruction's architectural effects.
* Fifty-two offline mutations were rejected before image digest checking.
  They change each arithmetic operand, both narrowing immediates, masks,
  guard polarity, prologue jumps bypassing queries, rounding constants and
  restoration addresses. Both images also rejected an appended byte.
  Mutated code was never executed.

The normal-return premise excludes traps, asynchronous observation and timing.
It requires valid Rust ABI arguments and result storage, correct scratch and
register allocation, no caller writes beyond result storage, preservation of
flags by the nominated arithmetic forms and no observable private cache or
scratch effects. Neither whole-function flags nor a stable C vector layout
are promised. The machine frame, CPUID/cache publication and progress, full
compiler dataflow, ISA and hardware transition still require independent
review. No production registry, assumption, publication or identity changed.

## Replay

From `draft/build/server` use rustc 1.85.1, iced-x86 1.21.0, pyelftools 0.32,
GNU ar and objdump and the existing MCP test dependencies. The executable
is from Debian qemu-user 1:10.0.13+ds-0+deb13u1 amd64, separately pinned by
its SHA-256 in the receipt. No binary-to-source equivalence is inferred.

```sh
python tests/libm_linked_isa.py target/debug/llmlang-server /path/to/qemu-x86_64 /tmp/linked.json
```

The recorded replay used `--state /tmp/saved-dual` for the earlier exact
publication. Omitting it authors the focused fixture before cold recovery.
