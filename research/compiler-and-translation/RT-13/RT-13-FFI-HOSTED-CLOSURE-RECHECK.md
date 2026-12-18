# Hosted FFI replay and SDK dependency boundaries

[PLAN §6.6](../../../PLAN.md#66-cross-platform-native-interoperability-and-bidirectional-ffi-cross-cutting) separates cross-target artifacts, system SDK closure and execution. The [hosted matrix](RT-13-FFI-HOSTED-PROFILE-MATRIX-2026-11-25.md) identifies all 16 OS/CPU pairs. The [bidirectional study](RT-13-FFI-BIDIRECTIONAL-HOSTED-CONFORMANCE-2026-11-25.md) links separate C and LLVM IR consumers for both directions and both linkage modes. This recheck extends the evidence for the eight BSD and Android profiles with a by-value record and callback, compiler defaults, and a same-name provider replacement. A selected artifact with unknown compile defaults, an unresolved dependency or a different exact provider cannot establish the intended ABI and runtime claim.

## What is measured

The new fixture compiles an independent C consumer with a callback and a provider with a by-value return. Their interface and provider logic are the same as the [executed Linux triple fixture](RT-13-FFI-LINUX-TRIPLE-REPLAY-2026-11-25.md). The query uses a distinct input and keeps both callback events observable in the compiled consumer. The BSD and Android routes use Clang/LLD 19.1.7 in freestanding mode with no platform SDK or startup objects. Each CPU/profile cell links an archive route and a shared-provider route, inspects exact ELF machine, symbols and dependencies, and then attempts both a missing-provider link and one with an object built for the other CPU. Linking a position-independent shared consumer tests symbol resolution and dynamic dependency recording. It performs no hosted SDK boot or native loader call for these eight pairs.

```mermaid
flowchart LR
  C["Exact target triple and compile options"] --> P["Compile provider and callback consumer"]
  P --> A["Static archive provider closure"]
  P --> D["Shared provider with named dependency"]
  D --> W["Replace with same-name provider"]
  A --> K["Inspect ELF and exact symbols"]
  W --> K
  K --> E["Require SDK and execution evidence for deployment"]
```

All eight scoped archive routes close the provider without a dynamic dependency. All eight shared routes keep `transition` unresolved in the consumer and record `libtransition.so` as the dynamic dependency. All 16 missing- or wrong-provider controls refuse at link. Building a provider with the callback omitted changes the provider digest in every profile. The eight shared consumers linked against these changed providers are byte-identical to their respective originals, and report the same dependency name and imported symbol. Comparing consumers or a library name alone cannot distinguish the provider change. The callback omission's runtime effect remains established on the pinned Linux fixture, outside these unexecuted SDK profiles.

The SDK-free comparison explicitly omits compiler-generated stack-protector code. The separate compiler-default control links in six profiles. OpenBSD x86-64 instead requires `__stack_smash_handler`, and the OpenBSD AArch64 compilation fails in the frontend before producing the consumer object. Both yield the bounded closure results under the explicit fixture options. This records a tool and dependency limitation. A production OpenBSD check needs its actual compiler and runtime support, including its selected hardening profile. FreeBSD and OpenBSD retain their ELF OS/ABI tags in the linked probe. NetBSD and Android both emit the generic System V tag at this boundary. That tag alone provides insufficient platform or API-level evidence. [Probe sources and exact outcomes](FFI-BSD-ANDROID-LINK-01/evidence.json)

## How to interpret the full matrix

| Candidate cells | Strongest execution or link evidence retained | Missing mode and smallest applicable follow-up |
| --- | --- | --- |
| Linux x86-64 | Native glibc 2.41 CLI and callbacks, static and load-time shared providers, native runtime-loader tests | For another libc or release, rebuild the same header and provider in that sysroot, run exact callback traces and check resolved provider identity under its loader. |
| Linux AArch64 and RV64 | Architecture-specific Debian glibc 2.41 and QEMU Linux-user execution, static and shared provider routes | Run the same executable and exact loader/libc on the specified hardware. Exercise runtime symbol lookup and unload under the declared loader policy. |
| macOS AArch64 and x86-64 | Cross-linked Mach-O archives, dylibs, consumer dependency and deployment records | Compile independently with the actual macOS SDK for each architecture, run on matching hosts, and confirm the exact install name, load and signing policy before calling the fixture. |
| Windows AArch64 and x86-64 | Cross-linked static libraries, DLLs and import-library consumers with exact PE/COFF machine and declarations | Build against named Windows SDK/UCRT, check matching exports at runtime with `LoadLibrary` and `GetProcAddress`, and run native callbacks on each architecture. |
| FreeBSD AArch64 and x86-64 | BSD ELF static and shared provider closure, exact layout and negative link controls | Build against FreeBSD 14.4 sysroots and execute both linked routes plus an explicit `dlopen` route on the pinned OS/CPU. |
| Android AArch64 and x86-64 | API 29 target cross-links with no Bionic or Android startup objects | Rebuild against NDK API 29 with the Bionic sysroot, load each ABI-specific library in an app or native test harness and verify callbacks and errors in the device or emulator. |
| iOS AArch64 | Mach-O compile, static/archive and dynamic link inspection, minimum OS metadata | Package the static and framework routes with the selected SDK and signing identity and run in an approved app test target. Evaluate loader restrictions before adding runtime lookup requirements. |
| OpenBSD AArch64 and x86-64 | SDK-free ELF links under explicit compile options and two distinct default-toolchain barriers | Rebuild with an OpenBSD 7.7 sysroot and enabled default protections. Record compiler success, runtime support references and exact loader/execution results before admitting either profile. |
| NetBSD AArch64 and x86-64 | SDK-free ELF archive and shared dependency closure, including missing- and foreign-provider controls | Use matched NetBSD 10.1 toolchain and target runtime, then check static, shared and explicit lookup traces and exact provider closure. |

The freestanding Cortex-M3/M4, RV32/RV64 and ESP32 Xtensa profiles remain separate from these hosted cells. Their baseline [archive study](RT-13-FFI-FREESTANDING-ARCHIVE-2026-11-25.md) checks typed call records, startup and explicit support objects. The [vendor MCU replay](../../runtime-and-systems/RT-37/RT-37-CROSS-MCU-GPIO-TIMER-UART-2026-11-25.md#hosted-replay-of-the-generic-and-stm32-pilots) validates static firmware on named emulators separately from ISA-only checks. Dynamic-loader and desktop SDK criteria do not apply to these standalone images.

Availability in this Linux environment supports prioritizing independent Linux exact-provider execution and keeping the BSD, Android, Apple and Windows fixtures as artifact evidence until the named runtime checks become available. Any observed call lowering, loader or provider mismatch invalidates transfer of a receipt to that platform. [ADR-019](../../../draft/adr/019-bidirectional-native-library-abi.md) defines the compatibility boundary for supported LLMLang imports and exports. These experiments use shared C and LLVM fixtures where production C ABI lowering or approved target SDKs remain unavailable. No platform support is authorized by the comparison.

## Reproduce

The supplemental ELF check records exact tool binary hashes, the pinned matrix and source bodies. It uses CPython 3.12.14, Debian Clang and LLD 19.1.7, LLVM ar 19.1.7 and GNU readelf 2.44. All six archived hosted matrix, bidirectional, Linux triple, COFF, Mach-O and freestanding ledgers reproduced byte for byte on Linux 6.18.64 x86-64. The freestanding replay includes four ARM/RISC-V emulator execution scopes and the two pinned ESP32 Xtensa object routes. The new ELF ledger also matches across hash seeds 1 and 37. [Replay digests](FFI-BSD-ANDROID-LINK-01/replays.json) The default compiler failure is reported as incomplete at the compiler boundary, independently of the narrower cross-link result.

```sh
fixture=research/compiler-and-translation/RT-13/FFI-BSD-ANDROID-LINK-01
LC_ALL=C PYTHONHASHSEED=37 python3 -B "$fixture/run.py" \
  --clang "$CLANG19" --linker "$LLD19" --ar "$LLVM_AR19" --readelf "$READELF" \
  > /tmp/llmlang-bsd-android-link.json
cmp "$fixture/evidence.json" /tmp/llmlang-bsd-android-link.json
```
