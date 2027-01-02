# Exact ESP32 SDK link and DMA buffer placement

The [independent application image audit](../../research-management/RT-00/RT-00-ESP32-APP-IMAGE-CLAIM.md) binds the exact ELF and application archive, checks the initialized DMA buffer bytes and verifies the declared factory partition fit.

- **Registry study** `firmware-target-replay`, criterion c3.
- **Experiment** RT37-ESP32-DMA-SDK-LINK-01.
- **Baseline** `cb892961ffb18600f0ce3cfc7f08d733d96b3e1b`.
- **Evidence** Three clean SDK application builds, exact ELF and map archives, an independent layout comparison and a hash-locked environment replay.
- **Decision status** Exploratory under [ADR-036](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md) and [ADR-076](../../../draft/adr/076-target-profile-capability-bitset.md).

## Question and scope

The [three-board DMA report](RT-37-MCU-DMA-REPLAY.md) defines
the channel, transfer extent, data and checks for STM32F103,
STM32F407 and the original Xtensa LX6 ESP32. Its hosted oracle
checks completion, readback and premature buffer reuse. Both
STM32 images already had pinned link results. Only the ESP32
coordinator had compiled when the full ESP-IDF environment
was unavailable. The [preregistration](ESP32-DMA-SDK-LINK-01/protocol.json)
fixes the remaining build and placement question for the
unchanged ESP32 application.

This qualification uses the exact ESP-IDF v5.5.3 commit
`2c211b236707889e8400c4dc5644dd5c4ee071e0` and all 27
recursive gitlinks. It uses the previously qualified Xtensa
GCC 14.2.0 package, CMake 3.31.6 and Ninja 1.12.1. The stock
Python installer obtained no vendor constraints file because
the public endpoint returned HTTP 403 through the local proxy.
A [separate fallback protocol](ESP32-DMA-SDK-LINK-01/fallback-protocol.json)
records that result before an additional attempt. That attempt
uses the SDK's documented no-constraints Python installation.
The [tool and input receipt](ESP32-DMA-SDK-LINK-01/inputs.json)
pins the SDK submodules, exact Git blobs, compiler archive,
the 61 resolved Python versions and 59 actual download
identities. The [hashed Python lock](ESP32-DMA-SDK-LINK-01/requirements.lock)
covers all 61 distributions. Fifty-nine hashes match the
original installer receipts. The remaining two pin the
replay's pip and setuptools seeds. The esptool input is a
source distribution. A fresh private environment restored all
61 versions and passed `pip check`. An initial wheel-only
download did not cover the esptool sdist. The first lock
installation hit an overlay space limit while pip cached a
built wheel. Repeating with a temporary cache-free install
recovered without changing the lock.

All three archived application builds use standard
`idf.py set-target esp32` and `idf.py build` operations with
the original case and the normal linker and package
dependency checks for that environment.

```mermaid
flowchart LR
    S["Exact SDK and 27 gitlinks"] --> T["Ordinary ESP32 target configuration"]
    F["Unchanged three-board case source"] --> T
    E["Pinned Xtensa compiler and recorded Python profile"] --> T
    T --> L["Link the application and generate map and flash files"]
    L --> A["Compare ELF program headers and the link map"]
    A --> D["Check the complete buffer interval in internal DRAM"]
    L --> P["Retain exact artifacts for separate board replay"]
```

## Results

| Build check | Observation | Exact check |
| --- | --- | --- |
| Immutable source and board profile | All three clean builds use the same tracked application and coordinator bytes and select original ESP32. Each produces application, bootloader, partition and configuration outputs. | [Seed 37 receipt](ESP32-DMA-SDK-LINK-01/receipt-37.json) , [seed 91 receipt](ESP32-DMA-SDK-LINK-01/receipt-91.json), and [fresh locked environment](ESP32-DMA-SDK-LINK-01/receipt-fresh-locked.json). |
| Link map and full buffer region | The 72-byte buffer symbol is four-byte aligned at `[0x3ffb176c, 0x3ffb17b4)`. The map places it in `.dram0.data`, within the internal DRAM interval `[0x3ffb0000, 0x3ffdc200)`. | The map and symbol decoder agree with the independently read writable ELF segment. |
| Repeatability of the build relation | The two installer-environment builds have byte-identical configuration, map, flash argument manifest and partition image. The two linked ELFs, application binaries and bootloader binaries have distinct complete digests. | The [archive comparison](ESP32-DMA-SDK-LINK-01/archive-comparison.json) identifies 13,156 changed ELF bytes. Three are in loadable file bytes and correspond to the configured application time string. The checked buffer interval and its contents are unchanged. |

The preserved [seed 37](ESP32-DMA-SDK-LINK-01/sdk-artifacts-37.tar.gz)
[seed 91](ESP32-DMA-SDK-LINK-01/sdk-artifacts-91.tar.gz) and
[fresh locked environment](ESP32-DMA-SDK-LINK-01/sdk-artifacts-fresh-locked.tar.gz)
archives contain the exact outputs from the three builds.
The locked-environment build reproduces the entry point,
configuration, complete buffer interval and containing load
segment. Its whole map and ELF have separate exact digests.
The comparator independently checks every artifact against
its archived digest, decodes the ELF load ranges and locates
the varying mapped bytes. Other ELF differences lie outside
those file-backed load ranges. The archives flatten the
bootloader and partition files for comparison. The original
`flasher_args.json` names those files as
`bootloader/bootloader.bin` and
`partition_table/partition-table.bin`. Restore those relative
locations if using the original argument file, or use the
ordinary SDK build tree for the separately authorized board
replay. No board was flashed in this study.

## Criterion disposition and reproduction

The earlier study supplies the channel, transfers, literal
data, cache policy, calibration procedure, expected completion
and readback, and the premature-reuse control for each
board. The present build supplies the last target application
and independently checked link placement. The
[firmware criterion](../../research-management/registry/stage-5.json)
is met for the scoped reproducible cases. The independent review rechecked both original ELF archives, all six case input blobs, the fixed SDK and the 27 submodule pins. The vendor
default Python-constraints installation is still unmeasured
past its download error. Actual fitted-board calibration,
completion, byte capture and refusal of premature reuse
remain separate physical observations. The
[same-ELF Renode replay](RT-37-DMA-SAME-ELF-CALIBRATION.md)
continues to record a pre-start calibration refusal for the
two existing STM32 emulator models.

Archive verification needs CPython 3.12.14.

```sh
study=research/runtime-and-systems/RT-37/ESP32-DMA-SDK-LINK-01
python3 -B "$study/compare-archives.py" > /tmp/esp32-archive-comparison.json
cmp "$study/archive-comparison.json" /tmp/esp32-archive-comparison.json
```

Use a prepared private SDK work area and the exact tool
identities from the input receipt for another build.
The [build runner](ESP32-DMA-SDK-LINK-01/build.sh) checks
the SDK and extracts exact application blobs in its scratch
directory. [The link inspector](ESP32-DMA-SDK-LINK-01/inspect-application.py)
checks the result against the stock link map and binary ELF
headers. Recreate the fallback Python profile from the lock.
Use the [locked installer](ESP32-DMA-SDK-LINK-01/install-locked-python.sh) with the exact distributions from the lock. It installs pip and setuptools first and builds the esptool sdist under that pinned setuptools. The installer checks the resulting environment with `pip check`. Activate the SDK using
`IDF_PYTHON_CHECK_CONSTRAINTS=no` only for this fallback
profile, set `IDF_TOOLS_PATH` to the private SDK tool
environment, and put the pinned Xtensa toolchain on PATH.

```sh
study=research/runtime-and-systems/RT-37/ESP32-DMA-SDK-LINK-01
run="$BUILD_OUT/esp32-seed-37"
PYTHONHASHSEED=37 "$study/build.sh" "$PWD" "$IDF_CHECKOUT" "$IDF_PYTHON_ENV_PATH" "$CMAKE_BIN_DIR" "$run"
python3 -B "$study/inspect-application.py" "$run/build" \
  "$run/source/research/runtime-and-systems/RT-37/MCU-DMA-REPLAY-01/esp/sdkconfig" \
  "$XTENSA_ESP32_READELF" > "$run/receipt.json"
```

The diagram and table represent categorical build and layout
evidence without a performance chart. The next physical test
is the earlier calibrated replay procedure with fitted boards,
simultaneous ESP32 SPI signals, exact completion and readback,
and the ownership control.
