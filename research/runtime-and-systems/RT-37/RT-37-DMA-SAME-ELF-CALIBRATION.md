# RT-37 calibration applicability for the exact STM32 DMA images in Renode

**Registry study** `firmware-target-replay`, criterion c3.

**Experiment** `RT37-DMA-SAME-ELF-CALIBRATION-01`.

**Baseline** LLMLang `d398b421bec056fb77623fd530581dceac4bc60f`.

**Evidence** Exact archived ELF identity, linked instructions, two ordinary emulator boots per replay and independent result-word interpretation.

**Decision status** Exploratory under the existing [target identity rules](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md).

## Question and scope

The [DMA replay](RT-37-MCU-DMA-REPLAY.md) supplies the two STM32
board recipes, including their calibration inputs. It verifies
the linked target images and reserves the controller behavior
for a separate run. The earlier [GPIO, timer and UART replay](RT-37-CROSS-MCU-GPIO-TIMER-UART-2026-11-25.md#hosted-replay-of-the-generic-and-stm32-pilots)
qualifies two Renode model files for a different fixture.
This study asks whether those same emulator models can start
the exact DMA images by satisfying the firmware's calibration
precondition. The [protocol](DMA-SAME-ELF-CALIBRATION-01/protocol.json)
fixes the two ELF hashes, Renode and model identities,
observations, resource limits and expected dispositions.

The calibration uses the Cortex-M Data Watchpoint and Trace
unit. Its cycle counter, CYCCNT, must advance during a bounded
polling loop to qualify the selected clock configuration.
The exported clock comes from the firmware's clock-update path.
Its value is a software report. The pulse and the counter
would need independent calibration on the physical device.

```mermaid
flowchart TD
  E["Exact STM32 ELF and pinned Renode model"] --> D["Read firmware's clock and DWT calibration result"]
  D --> G{"Counter reaches the configured threshold?"}
  G -->|No| R["Return device error before enabling DMA"]
  G -->|Yes| S["Configure owned transfer and collect completion"]
  R --> O["Read board result words and verify buffer remains unchanged"]
  S --> P["Expected downstream receipt and reuse check"]
```

The refusal branch was observed on both profiles. The successful
branch is the separately prepared board case.

## Results and evidence

| Profile | Firmware-reported core clock | Required calibration | Observed calibration | Readout at 0.65 / 3.00 virtual seconds |
| --- | ---: | ---: | ---: | --- |
| STM32F103 | 8 MHz | 80,000 ticks | 0 ticks | Pre-start refusal / pre-start refusal |
| STM32F407 | 16 MHz | 160,000 ticks | 0 ticks | Incomplete / pre-start refusal |

Both models issue unmapped-peripheral diagnostics for the DWT
control and cycle-counter addresses during the first 0.01 virtual
seconds. Both final records set the done flag, publish exactly
one case and return status 2, the fixture's `DMA_DEVICE_ERROR`.
Both report zero captured bytes and leave the prepared source,
destination fill and guards intact. The early-reuse case is
unreached. No DMA completion or physical pulse observation was
obtained.

The [raw receipt](DMA-SAME-ELF-CALIBRATION-01/evidence.json)
preserves both snapshots per profile, including the 76 readout
words at each checkpoint. The [independent auditor](DMA-SAME-ELF-CALIBRATION-01/audit.py)
compares the raw result fields and reconstructs the fixture's
72-byte buffer expectation. It also checks the exact linked
`begin` functions with LLVM objdump. On F103 the unsigned
calibration comparison branches at `0x080003dc` to the device-error
return at `0x0800043e`. On F407 the corresponding addresses are
`0x08000464` and `0x080004cc`. Both branches precede the first
DMA clock-enable store in the linked path. The
[independent audit receipt](DMA-SAME-ELF-CALIBRATION-01/audit-evidence.json)
records those instruction halfwords and the recomputed thresholds.

The observed device-error result is thus a pre-start prerequisite
failure for these particular exact images and emulator models.
The result does not exercise either model's DMA controller during
a transfer. Replacing the exposed counter or patching the guard
would change this applicability test.

## Reproduction

Use Renode 1.16.1, LLVM objdump 19.1.7 and CPython 3.12.14.
Provide the tool build and original `f1/dma.elf` and
`f4/dma.elf` produced by the [exact target build procedure](RT-37-MCU-DMA-REPLAY.md#board-replay-procedure).
The SHA-256 guard rejects other builds before launching the
emulator. The runner omits the original model files' optional
remote SVD import as in the earlier hosted replay. It uses
the archived ELF symbol addresses for ordinary result reads,
without writing modeled registers. Logging of sysbus warnings
is lowered after the first 0.01 virtual seconds to bound output
from repeated counter polls. This logging setting leaves the
device model and firmware untouched.

```sh
study=research/runtime-and-systems/RT-37/DMA-SAME-ELF-CALIBRATION-01
out=$(mktemp -d)
for seed in 37 91; do
  TMPDIR="$RENODE_RUNTIME_TMP" PYTHONHASHSEED="$seed" \
    python3 -B "$study/check.py" "$RENODE" "$DMA_TARGET_ELFS" "$out" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$DMA_TARGET_ELFS" "$LLVM_OBJDUMP19" > "$out/audit.json"
cmp "$study/audit-evidence.json" "$out/audit.json"
```

Use a temporary directory with room for the portable Renode
runtime's extraction. The measured replays used a private tmpfs
directory for that extraction. An initial attempt exhausted
workspace storage during portable-runtime extraction. A separate
25-second host deadline interrupted the F407 run under full
sysbus logging. The successful rerun limited logging after the
first 0.01 virtual seconds and used a 55-second host deadline.
Both final replays are byte-identical. The output receipt reports
virtual inspection points and firmware counter values as
separate observations. The table and diagram give the
categorical results without a timing estimate. Hosted Mermaid
rendering remained untested.

## Decision boundary

Pre-start refusal is the expected observable outcome when the
required calibration counter cannot advance. The pinned Renode
models can replay that failure path with the same ELF artifacts
prepared for the boards. The existing local timing models and
target link checks support other claims. They supply no completed
DMA transfer for this fixture. The next independent checks remain
the pinned ESP-IDF application link and the board runs with the
specified fitted parts, exact firmware, calibrated external
timing and captured readback. [Criterion c3](../../research-management/registry/stage-5.json)
stays open.
