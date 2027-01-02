# RT-37 DMA replay cases for three MCU boards

- **Research item:** RT-37 / EMB-11 / PLAN §5
- **Registry criterion:** `firmware-target-replay/c3`
- **Experiment ID:** `RT-37-MCU-DMA-REPLAY-01`
- **Status:** Board case inputs, hosted checks and both STM32 target builds complete. ESP-IDF application build remains open.
- **Outcome:** Supported within the hosted scope.
- **Decision status:** No decision requested.
- **Baseline:** LLMLang `9048fc90632ccc58660bcb3f3eebf4dd26ed01c6`.
- **Evidence type:** Executable hosted checks, pinned vendor source inspection and exact target build artifacts.
- **Updated:** 2026-12-19
- **Normative boundary:** Exploratory fixtures for the existing board profiles.

## Problem and hypotheses

The [GPIO, timer and UART pilot](RT-37-CROSS-MCU-GPIO-TIMER-UART-2026-11-25.md) exercises the boot and peripheral paths without DMA. A DMA replay needs an identified controller, a transfer with known extent, an observable end condition and a boundary at which the CPU may retake ownership of the memory. This study prepares those cases for the three candidate boards in the [MCU manifest](RT-37-MCU-TARGET-MANIFESTS-2026-11-25.md). The hypothesis is that both a complete readback and a rejected early reuse are observable on each case. The held interval can be enforced in the fixture even when a fast device transfer has already finished physically.

## Completion criteria and evidence

The registry asks for a reproducible case on each applicable board with the channel, buffer contents, transfer count, cache policy, calibration inputs and expected completion and readback observations. It also asks for a premature-reuse control. The [preregistered protocol](MCU-DMA-REPLAY-01/protocol.json) defines the following checks.

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence link and independent check | Remaining work and next test |
| --- | --- | --- | --- | --- |
| board-parameters · Channel, bytes, transfer count, cache and calibration for every board | The board and SDK identities, controller and access width agree. Missing fields or contradictory vendor source falsify the case. | Three [board cases](MCU-DMA-REPLAY-01/cases.json) include those fields. Both STM32 applications compile and link with pinned startup, layout and device sources. The ESP32 API and alignment preconditions match pinned vendor source. | [Board profiles](MCU-TARGET-MANIFESTS-01/manifests.json) bind board and SDK independently. [Vendor pins](MCU-DMA-REPLAY-01/vendor-pins.json) bind exact checker inputs. [Target receipt](MCU-DMA-REPLAY-01/target-evidence.json) binds both ELF and map identities. | Build the ESP32 application with the exact SDK and check internal DMA-capable DRAM placement. |
| positive-readback · Expected completion and exact capture | All 32 bytes and both guards match. A short, corrupt or failed transfer cannot appear successful. | Six complete hosted traces pass. Short readback, changed source and overwritten guard each produce an error for all six profile and control combinations. Timeout and error deny capture. | [Raw hosted receipt](MCU-DMA-REPLAY-01/evidence.json). A Python oracle uses literal bytes and derives expected results independently of the C coordinator and adapter. | Run the ESP-IDF build qualification above. Physical capture then checks controller and adapter behavior on each fitted board. |
| premature-reuse · Request reuse while the outstanding lease is held | Once a transfer starts, every early request is refused. Timeout or error cannot permit readback or reuse. | All 18 requests during a successfully started hosted transfer are refused. Three request cases terminate at start failure before a request is issued. | [Shared coordinator](MCU-DMA-REPLAY-01/dma_case.c), [host adapter](MCU-DMA-REPLAY-01/host.c) and [raw receipt](MCU-DMA-REPLAY-01/evidence.json). The complete negative control still matches both bytes and guards after completion. | Target builds must preserve this path. Physical replays should retain refusal, completion and capture in the same run. |

The case elements are supplied in executable source and a replay procedure. Keep `c3` open until the remaining ESP-IDF target compile and link can qualify the third recipe. The exact F103 and F407 ELFs and link maps are independently checked. Electrical traces and timing measurements require the boards and are outside that build check. The [subsequent ESP32 SDK link](RT-37-ESP32-DMA-SDK-LINK.md) completes the target build and placement observation for the pinned fallback Python profile.

## Prior art and alternatives

The [DMA lease study](RT-37-DMA-LEASE-OWNERSHIP-2026-11-24.md) covers delayed completion, tag reuse and cancellation. The [composed device boundary](RT-37-COMPOSED-DEVICE-BOUNDARY-2026-11-25.md) combines IRQ, register and DMA authority obligations over a finite model. The current case uses one outstanding descriptor and no device interrupt handlers in the STM32 fixture. It tests the application-level handback before allowing reuse. A shared peripheral route on all three boards could make bus traces more uniform, at the cost of additional wiring and separate peripheral selection. The SRAM copy uses the simpler STM32 internal route. The LX6 case uses the vendor-supported SPI master DMA engine and a local wire loop.

## Formal model and assumptions

A lease is an application flag that excludes software reuse of the source, destination and descriptor while the adapter owns the transfer. In this fixture a single thread starts one operation at a time. The optional early reuse request takes place after start and before collecting completion. A transfer may have already finished on the bus when this check runs. The check targets the software handback boundary. After a timeout or device error, the program retains the buffers and stops further traffic until reset. It makes no general claim about racing DMA cancellation or channel reset.

```mermaid
flowchart LR
  Data["Fill TX, RX and two guards"] --> Start["Start once and hold buffer lease"]
  Start --> Control["Optional early request is refused"]
  Control --> Complete{"Reap exact completion"}
  Complete -->|Timeout or device error| Hold["Retain memory and stop further transfers"]
  Complete -->|Completed and synchronized| Read["Read back TX, RX and guards"]
  Read --> Reuse["Permit next software claim"]
```

The same application coordinator implements this sequence on the host and the boards. The host adapter supplies simulated outcomes. An STM32 adapter requires a full-transfer flag, zero outstanding words, a disabled channel or stream and a barrier. The ESP32 adapter requires the SPI driver to return the exact outstanding full-duplex transaction descriptor. The readback checks the guards outside the transferred region. These are narrow cases on dedicated boards with no other code using the selected channel or buffer.

## Experiments and method

- **Fixture:** [Three board cases and literal data](MCU-DMA-REPLAY-01/cases.json), [vendor pins](MCU-DMA-REPLAY-01/vendor-pins.json) and the [coordinator](MCU-DMA-REPLAY-01/dma_case.c).
- **Tool versions:** CPython 3.12.14, Debian GCC 14.2.0-19 and a POSIX shell on x86-64 Linux. The receipt preserves the exact compiler banner and tool version.
- **Expected output:** Exit 0 with 42 hosted traces, 25 checked vendor source identities and two STM32 source syntax checks.

The source checks use exact CMSIS headers, STM32 HAL register setup and the STM32F4 vendor DMA example. The ESP32 checks bind the SPI attributes, fixed DMA channel, manual alignment rule, full-duplex buffer constraints and descriptor return entry point. The C host test compares complete, short, guard-change, timeout, device-error, source-change and start-error outcomes with a literal byte oracle. For each profile the host respects its transfer unit. New cache files are checksum-verified before use. GCC checks the ARM adapter C source against the real headers using `-fsyntax-only`; it produces no ARM instructions.

```sh
study=research/runtime-and-systems/RT-37/MCU-DMA-REPLAY-01
scratch=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$scratch/vendor" > "$scratch/replay-$seed.json"
  cmp "$study/evidence.json" "$scratch/replay-$seed.json"
done
```

## Results and evidence classification

| Claim ID | Claim | Primary class | Scope and evidence | Falsifier or missing evidence |
| --- | --- | --- | --- | --- |
| DMA-01 | Three board recipes specify exact buffers, transfer units, calibration and ownership conditions. | Observation | Pinned board and vendor source plus the [case parameters](MCU-DMA-REPLAY-01/cases.json). | Incorrect channel, memory reachability, width, clock plan or vendor API. |
| DMA-02 | Every expected receipt field agrees with the independent oracle. | Experimental result | 42 inputs over three profiles, seven situations and two reuse settings. [Raw traces](MCU-DMA-REPLAY-01/evidence.json) | Any mismatch in completion, refusal, captured bytes or guards. |
| DMA-03 | The prepared physical case should produce the expected 32-byte readback and normal completion. | Hypothesis | Native board adapters under the stated wiring, clocks, toolchain and SDK. [Board replay](#board-replay-procedure) | Target build failure, capture mismatch, missing completion or early reuse accepted. |

### Negative results, rejected options and UNKNOWN

There are six accepted complete traces, 18 bad-readback traces, six timeouts and twelve device errors, including six start errors. The post-handback claim can succeed after a corrupt readback because a returned buffer and a correct result are separate conditions. All twelve device-error and six timeout traces leave captured bytes at zero and disallow reuse. The 18 refused reuse attempts cover all running scenarios across the three profiles. The three start-error controls are stopped before reaching that gate.

The cached Clang/LLD target route built both STM32 images. The original GNU ARM command remains a separate, unexecuted route. There are no measured board times. The calibration values are setup inputs, with nominal pulse widths for comparison.

## Board replay procedure

| Board | Channel and count | Source and destination | Completion and calibration |
| --- | --- | --- | --- |
| NUCLEO-F103RB | DMA1 Channel 1, 8 × 32-bit words, normal mode with both addresses incrementing | Aligned main SRAM `[0x20000000, 0x20005000)`. No data-cache maintenance in this Cortex-M3 SRAM path. | `TCIF1` set, `TEIF1` clear, `CNDTR=0`, channel disabled and DMB. Nominal 8 MHz reset HSI, PA5 high for 80,000 DWT core cycles. |
| STM32F407G-DISC1 | DMA2 Stream 0 Channel 0, 8 × 32-bit words, normal mode, one-quarter FIFO threshold and single beats | Aligned main SRAM `[0x20000000, 0x20020000)`, excluding CCM. The SRAM data path requires no data-cache maintenance. | `TCIF0` set, transfer/direct-mode/FIFO errors clear, `NDTR=0`, stream disabled and DMB. Nominal 16 MHz reset HSI, PD12 high for 160,000 DWT core cycles. |
| ESP32-DevKitC V4 | SPI2 host, DMA channel 1, 256 bits TX and 256 bits RX in the same full-duplex mode-0 transaction, 1 MHz requested | 32-bit-aligned `DMA_ATTR` internal DRAM buffers with direct manual alignment validation. No PSRAM. Connect GPIO23 MOSI to GPIO19 MISO. Observe GPIO18 SCLK and GPIO25 CS. | `spi_device_get_trans_result` returns the same descriptor with `ESP_OK`. GPIO21 high for a nominal 10,000 µs from `esp_timer`. Observe 256 clock pulses per captured transaction. |

Both STM32 targets use the earlier [reset-clock profiles](RT-37-CROSS-MCU-GPIO-TIMER-UART-2026-11-25.md), with the startup and linker identities from the vendor manifests. The [target-build protocol](MCU-DMA-REPLAY-01/target-build-protocol.json) fixes the criteria before the builds. The build runner uses Clang/LLD 19.1.7 and GNU readelf 2.44. It uses the existing F407 linker normalization for LLD by moving the stack assignment after the memory declarations and removing GNU `READONLY` section annotations. The vendor startup code remains byte-identical as input. Two [freestanding AEABI helpers](MCU-DMA-REPLAY-01/arm_eabi.c) satisfy Clang's emitted copy and clear dependencies.

| Target artifact | Thumb reset entry | ELF, map and negative result |
| --- | --- | --- |
| STM32F103 | `0x08000211` | Cortex-M3 AAPCS32 soft-float. Vector at `0x08000000`. |
| STM32F407 | `0x0800028d` | Cortex-M4 AAPCS32 hard-float with VFP register arguments. Vector at `0x08000000`. The separately linked control places the buffer at `0x10000000` in CCM and is rejected. |
| ESP32 | Pending SDK application link | The coordinator compiles to a 32-bit Xtensa LX6 windowed-ABI relocatable object with vendor GCC 14.2.0. No application ELF or linker map. |

On both STM32 targets, independently read the flash vector to recover the same reset entry as the ELF. GNU readelf and the link map agree on the 72-byte buffer at `0x200000dc`, the 216-byte exported result at `0x20000004` and all timing and status objects. The target ELF has no unresolved or dynamic dependencies. [Exact build receipt](MCU-DMA-REPLAY-01/target-evidence.json)

Prepare the pinned CMSIS source cache with the earlier [ARM setup](MCU-GPIO-TIMER-UART-01/fetch_arm.py). Use the exact tool binaries recorded in the receipt and an output directory that does not exist. Keep the vendor cache outside the current checkout for the exact raw digest comparison. The runner retains the generated ELFs and link maps. Both ELFs, both maps and the receipt reproduced byte-for-byte with Python hash seeds 37 and 91.

```sh
study=research/runtime-and-systems/RT-37/MCU-DMA-REPLAY-01
LC_ALL=C PYTHONHASHSEED=37 python3 -B "$study/build-targets.py" \
  "$MCU_SOURCE_CACHE" "$CLANG_19" "$LD_LLD_19" "$XTENSA_ESP32_GCC" \
  "$GNU_READELF" "$BUILD_OUT/stm32-targets" > "$BUILD_OUT/target-evidence.json"
cmp "$study/target-evidence.json" "$BUILD_OUT/target-evidence.json"
```

An additional replay reproduced the exact raw ELFs and maps in the
original isolated checkout. Running from the primary checkout, where
the vendor cache is nested under the repository, changed the full ELF
and map digests in both STM32 profiles. A separate ELF segment
comparison confirmed equal loadable bytes, addresses, sizes and flags.
The map differences only affected the `.debug_line_str` entries. The
[checkout comparison](MCU-DMA-REPLAY-01/checkout-layout-evidence.json)
records both raw identities and the segment digests. Use
[the comparison runner](MCU-DMA-REPLAY-01/compare-layouts.py) on the
two target directories when reproducing from different checkouts.

The workspace has the 176,948,400-byte cached Xtensa toolchain archive and the extracted compiler. The archive matches the [pinned ESP-IDF tool manifest](https://raw.githubusercontent.com/espressif/esp-idf/2c211b236707889e8400c4dc5644dd5c4ee071e0/tools/tools.json) checksum. The SDK was absent from the searched workspace and tool caches, `IDF_PATH` was unset, and no `idf.py` was on PATH. The [availability record](MCU-DMA-REPLAY-01/esp-sdk-availability.json) distinguishes this missing checkout and Python environment from the compiler that ran. Prepare the exact SDK revision `2c211b236707889e8400c4dc5644dd5c4ee071e0` with its submodules and activate its environment. For the remaining build qualification, run the following commands and retain `sdkconfig`, the generated map and flash files. Check that `buffers` lies wholly in internal DRAM using the generated map.

```sh
idf.py -C "$study/esp" -B "$BUILD_OUT/esp" set-target esp32
idf.py -C "$study/esp" -B "$BUILD_OUT/esp" build
```

1. Confirm the board, fitted part, approved debug or UART connection, nominal reset-clock profile and matching recorded image. Check the STM32 map for the entire `buffers` object in the stated SRAM range and the ESP32 map for internal DRAM. For ESP32 establish the short 3.3 V logic loop and common ground before reset.
2. Record the logic analyzer's reference clock identity, sampling rate, measured deviation against a reference pulse generator and tolerance. For the ESP32 SPI data trace use at least 20 MS/s. Record at least ten reset trials per board with an external 10 ms reference pulse. Log the calibration pin edges and the board-reported count for each trial. Use the calibrated clock period to compare measured pulse widths and, on ESP32, SCLK frequency and the captured MOSI/MISO bits. Exact completion or error is an acceptance field. The nominal duration is a clock calibration input and establishes no real-time guarantee.
3. For STM32, allow the initialization and both runs to complete without halting the core. Poll `dma_board_done` via SWD and read `dma_board_count`, both `dma_board_result` records, `dma_core_clock_hz` and `dma_calibration_ticks` using the ELF symbols with debug information. Expect two completed records, each with zero pending words and 32 captured bytes. Use the raw flag snapshot to check the values in the table.
4. For ESP32, retain the UART0 monitor trace from the board, the two completion lines and the two hex captures that follow. Keep simultaneous CS, SCLK, MOSI and MISO samples. Read TX, prefix guard, RX and suffix guard in that order in each hex capture. Both ESP32 and STM32 should report status 0, handback 1 and post-reuse allowed 1 on both runs, with the early-refused field equal to 0 for the first run and 1 for the second. The [literal case JSON](MCU-DMA-REPLAY-01/cases.json) gives the 32 expected TX and RX bytes and both unchanged guards. A timeout, lost signal, failed loopback, changed data, missing receipt or early reuse accepted is a failed trial. Preserve any partial trace and reset before another attempt if the adapter did not hand back ownership.

## Limitations and threats to validity

These probes exercise one outstanding transfer with fixed storage and no concurrent writers. The host driver is a deterministic stand-in; it supplies no observations about the three device engines, DMA bus visibility, IRQ latency, scheduler interference or the electrical effects of wiring. The STM32 builds check ABI, vector bytes and static layout. They provide no execution evidence from the boards. The ESP32 SDK application compile, link and map check are the next reproducibility gate. Physical board status remains unmeasured separately.

## Decision boundary and recommendation

The fixed cases supply the requested channel, bytes, count, cache, calibration, completion, readback and early-reuse input for each candidate board. The evidence supports using the hosted fixture as a regression test for the application-level handback protocol. It cannot establish that either MCU driver correctly implements the modeled adapter. A target build error or physical mismatch would narrow the case and should remain as an explicit result.

## Draft impact and traceability

The work extends EMB-11 in the [RT-37 brief](README.md) and the [firmware target replay research](../../../PLAN.md#54-freestanding-embedded-and-real-time-firmware-rt-37). It adds evidence for [the registry criterion](../../research-management/registry/stage-5.json) without adopting a language feature or changing the accepted [target binding ADR](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md).

## Reproduction and quality-gate review

Q1 pass for the trace from the criterion and preregistered scope to each case. Q2 pass for the inspectable input, hosted replay and STM32 build method, with the ESP-IDF application build explicitly open. Q3 pass for independent literal expectations and distinct source, host and target claims. Q4 pass for the six comparison situations beyond normal completion, two reuse settings and 42 trace-level comparisons. Q5 pass for keeping the physical and remaining ESP-IDF claims open. Fresh and cached vendor source runs produced byte-identical receipts. Hosted Mermaid rendering and separate reviewer sign-off remain pending.
