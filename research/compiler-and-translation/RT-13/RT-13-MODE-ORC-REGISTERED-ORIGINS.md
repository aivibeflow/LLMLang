# RT-13 registered ORC source origins after a source edit

**Study** `backend-mode-alternatives/c3`. **Experiment** `MODE-ORC-REGISTERED-ORIGINS-01`. **Baseline** `3db116db5686e213c15240465a4b10269ee97a28`. **Disposition** Partial. The [scope](MODE-ORC-REGISTERED-ORIGINS-01/scope.md) documents the ORC comparisons published at `dcfbc668`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the reported advance registration at `71f4a241`.

## Question and method

The earlier maintenance replay changed one LLVM source location while preserving the full checked-add workload. Its AOT artifacts supplied linked callback positions, and its JIT engines supplied execution traces. This follow-up asks what actually goes into LLVM ORC's registered debugger symbol image when the same source edit is installed, and whether the old live registration is removed. It uses the exact archived base and edited inputs. The change inserts a comment and blank line, moving the second callback from line 7 to line 9. The first stays at line 2. [Source-origin comparison](RT-13-MODE-ORIGIN-REFRESH.md)

The [observer](MODE-ORC-REGISTERED-ORIGINS-01/observe.cpp) uses LLVM 19.1.7 on x86-64. The experimental ORC configuration explicitly selects RTDyld and the ordinary LLVM GDB JIT registration listener. It adds the base and edited modules to one native session with separate resource trackers. The driver records the actual registration list and copies exactly its registered ELF symbol image while that registration is live. An independently recorded callback return address connects observed execution to each indirect call instruction in the registered image. LLVM disassembly identifies the instruction, and LLVM address lookup resolves its relocated DWARF. Removal of each resource tracker must unregister its sole symbol file. An external debugger need not attach for these checks.

```mermaid
flowchart LR
    B["Materialize base IR and register its ELF"] --> C["Execute the exact corpus and record return PCs"]
    C --> D["Resolve registered indirect calls to lines 2 and 7"]
    D --> U["Remove tracker and observe empty registration list"]
    U --> E["Materialize edited IR and register its ELF"]
    E --> F["Check the same call offsets and lines 2 and 9"]
    F --> X["Remove edited tracker and observe empty list"]
```

The return PC marks the instruction after a call. The comparison checks that it matches the registered disassembly's fall-through address before resolving the actual call instruction. Raw loaded addresses remain in each ledger. The stable comparison uses offsets from `probe_0`.

## Evidence

| Observation | Base | Edit |
| --- | --- | --- |
| Ordinary registration version and action | Version 1, register action 1 | Version 1, register action 1 |
| Actual return offsets from `probe_0` | 28, 48 bytes | 28, 48 bytes |
| Registered indirect-call offsets | 26, 45 bytes | 26, 45 bytes |
| Resolved checked source lines | 2, 7 | 2, 9 |
| Registered executable section `.ltext` | 61 bytes | Same exact 61 bytes |
| Registered `.debug_line` section | 83 bytes | 85 bytes, different digest |
| Complete registered ELF symbol image | 2,344 bytes | 2,344 bytes, different digest |
| Resource tracker removal | Unregister action 2, empty list | Unregister action 2, empty list |

Each of two sessions matches all 4,596 reference outcomes for each revision, including status, exact output slot and ordered callback payloads. The combined denominator is 9,192 outcomes and four registration events per session. Both revisions reuse the same entry address within each session. Across sessions address-space layout differs and the complete registered ELF digests differ. Callback offsets, lookups, line table bytes and executable section bytes agree for the same revision. The cost observed here is replacement of one registered artifact for one metadata edit. No time measurement or chart is needed to compare those byte counts and lifecycle events. [Seed 37](MODE-ORC-REGISTERED-ORIGINS-01/replay-37.json) · [Seed 91](MODE-ORC-REGISTERED-ORIGINS-01/replay-91.json) · [Independent summary](MODE-ORC-REGISTERED-ORIGINS-01/evidence.json)

## Criterion audit at the named baseline

| Required comparison | Evidence at the checkpoint | Remaining discriminator |
| --- | --- | --- |
| Correctness and matched timing | The six native routes share all 4,596 checked-add cases. Their fresh-process clocks include different driver and materialization work. The common native warm driver compares all three shared LLVM modes under one timed loop. | Mode-specific alternatives need comparable warm and materialization boundaries, particularly the alternative JIT. |
| Portability | The original x86-64 runs and the pinned AArch64 guest cover shared LLVM AOT O0, AOT O3 and ORC O3 using the same case and callback driver. | The separately generated Debug, Release and alternative JIT routes lack matching cross-target evidence at this revision. Emulated timings describe guest execution. |
| Maintenance | Native origin refresh already measures AOT object and debug changes. The AArch64 guest study observes ORC launcher pathname sensitivity. This replay adds real published ORC symbol-image replacement and removal under the same origin-only source edit. | A maintained JIT debugger stepping or source-navigation route, comparable maintenance observations for the separate JIT, and a semantic source-change workload remain open. |

This preserves the original question of shared and mode-specific alternatives. `c3` stays open because an exact result for shared modes and one local edit supplies only part of the cross-mode claim. [Six native modes](RT-13-MATCHED-BACKEND-MODES.md) · [Common warm loop](RT-13-MODE-WARM-LOOP.md) · [AArch64 guest](RT-13-MODE-AARCH64-PORTABILITY.md) · [Registry](../../research-management/registry/stage-6.json)

## Reproduction

Use Linux x86-64, CPython 3.12.14, G++ 14.2.0, LLVM 19.1.7 tools and the matching system library SHA-256 `3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a`. For a fresh run, keep commit `3db116db5686e213c15240465a4b10269ee97a28` available locally. The [runner](MODE-ORC-REGISTERED-ORIGINS-01/check.py) reads the stage 6 criterion from that commit and records its original blob and digest. The live registry can evolve independently. The runner still requires exact local copies of all four comparison reports, the executable inputs and prior records. It validates each generated IR digest before execution. The [comparator](MODE-ORC-REGISTERED-ORIGINS-01/compare.py) reads the exact symbol files retained as Base64 in both ledgers and checks the asserted section, address and lifecycle relation. Build and run space is limited to the small probe and its disposable outputs. A GDB user session, source-level interactive stepping, live variable inspection and deployment on additional targets remain separate tests.

```sh
study=research/compiler-and-translation/RT-13/MODE-ORC-REGISTERED-ORIGINS-01
# Archived observations can be checked without the historical checkout or LLVM.
python3 -B "$study/compare.py" "$study/replay-37.json" "$study/replay-91.json" | cmp "$study/evidence.json" -

# Fresh execution needs the pinned environment and Git history.
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --llvm "$LLVM19_BIN" \
    --library "$LLVM19_LIBRARY" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" | cmp "$study/evidence.json" -
```

No change to the accepted [ADR-016](../../../draft/adr/016-compiler-bootstrap.md) bootstrap choice or the independent [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) verification boundary follows from this comparison.
