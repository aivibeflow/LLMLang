# Independent ESP32 application image claim audit

**Study** `corpus-claim-evidence/c3,c4`. **Experiment** `ESP32-APP-IMAGE-CLAIM-01`. **Baseline** `8f7706cee61229491b278cf917d22e83fbd6c400`. **Cohort** All three archived original ESP32 builds in the RT-37 SDK link report. The [scope](ESP32-APP-IMAGE-CLAIM-01/scope.md) documents the three-image comparison published at `f26265f0`. The [revision audit](RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the reported advance registration at `d6892185`.

## Claim and independent method

The original report checks the application ELF, internal DRAM placement and archived image member hashes. This audit tests the remaining link between the ELF and the application binary named by the flash manifest. It asks whether the binary carries the exact linked initialization bytes, where packaging changes any of them, and whether the DMA buffer alone identifies a matched build. These distinctions affect the scope of the closed `firmware-target-replay/c3` build criterion and the input identity for later physical calibration and transfer observation. [RT-37 SDK link report](../../runtime-and-systems/RT-37/RT-37-ESP32-DMA-SDK-LINK.md)

The checker reads the original tar and receipt bytes directly from exact Git objects and checks all seven artifact identities per archive. It parses the ELF section and symbol tables and the application image's 24-byte header and segment records through separate decoders. It joins bytes by virtual address and retains offsets in each file. The partition-table comparison independently reads the factory application entry and joins it to the application file and offset declared in the archived flash manifest. GNU readelf 2.44 separately confirmed Xtensa, the entry address, and the enclosing section and extent of the buffer in every ELF. [Replay](ESP32-APP-IMAGE-CLAIM-01/check.py) · [Raw identities and observations](ESP32-APP-IMAGE-CLAIM-01/evidence.json)

```mermaid
flowchart LR
    E["ELF symbol and initialized sections"] --> J["Address and byte correspondence"]
    B["ESP32 app segment records"] --> J
    J --> D["Check linked buffer, descriptor field and padding"]
    M["Archived flash manifest"] --> F["Check factory entry and app image fit"]
    P["Archived partition table"] --> F
```

The upper path checks the contents of the application image. The lower path checks the stated storage location and size. The graph and table convey categorical and exact finite results.

## Recomputed claims

| Claim | Evidence class and reproduced outcome | Limit and falsifier |
| --- | --- | --- |
| Every archived app corresponds to its named ELF | Offline artifact comparison. All 7 nonempty file-backed allocatable sections, totaling 192,397 bytes per build, are covered across 6 image segments. The entry is `0x40081320` in both formats. The 192,365 initialized bytes outside the descriptor field match exactly. | Different entry addresses, missing intervals or an unexplained byte disparity would falsify this coverage. `.iram0.text` spans two image segments. Uninitialized ELF regions and image trailer behavior have separate representations. |
| The app descriptor binds each archived image to the full ELF used to generate it | Offline provenance comparison. The linked 32-byte field at `[0x3f4000b0, 0x3f4000d0)` is zero. The image field at file offset `0xb0` contains the exact SHA-256 of its corresponding whole ELF. All 32 bytes differ for seeds 37 and 91. The locked build has 31 changed bytes because one inserted byte is zero. | A wrong embedded digest or a difference outside this field would falsify the exact-pair claim. The digest comparison establishes artifact correspondence for this audit. |
| The full DMA buffer initialization survives image packaging | Offline layout and byte comparison. All 72 bytes in `[0x3ffb176c, 0x3ffb17b4)` are zero in both forms. They occupy image segment 1 using zero-based numbering, beginning at file offset `0xc66c`. Every cross-archive pair also agrees on the buffer. | A missing or unequal buffer byte would falsify preservation. Buffer equality alone cannot distinguish these builds. The case's runtime transfer data and observations remain separately scoped. |
| The image fits the stated factory application partition | Offline manifest and partition decode. Each configuration names `mcu_dma_replay.bin` at `0x10000`, the factory entry starts there with size 1,048,576 bytes, and each application is 192,512 bytes. The remaining extent is 856,064 bytes. | Disagreement among file name, entry type, offset or complete extent would falsify the package placement. Loader and board behavior require separate evidence. |

The segment payloads include three zero bytes outside the initialized ELF section extents per image. Two follow `.flash.text`. The third maps to the one-byte ELF `.iram0.text_end` NOBITS section. Its ELF representation names an address without storing a file byte. None of these three image bytes overlaps the DMA symbol.

All six directed wrong-image controls reject exact pairing. Each retains the 72 buffer bytes but has an incorrect whole-ELF digest in the app descriptor and three additional initialized-data differences. The raw ledger preserves the exact differing addresses. This provides a concrete artifact check for later use of the archived image and leaves the existing criterion's link and placement disposition intact. [Stage 5 criterion](../registry/stage-5.json)

## Reproduction and limits

Run with CPython 3.12.14 from a repository containing the pinned Git objects. The checker does not require the SDK or board. It reads the exact application bytes in memory, uses ordinary digest computation for provenance, and leaves the archive records unchanged. Both hash seeds yielded byte-identical evidence. The table inventories the selected offline claims and strengthens the source-to-image correspondence. The full claim corpus and physical calibration, SPI completion, readback and premature-reuse checks remain open.

```sh
study=research/research-management/RT-00/ESP32-APP-IMAGE-CLAIM-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

The relevant architectural decisions retain their existing scope. Accepted [ADR-036](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md) supplies stable target naming. [ADR-076](../../../draft/adr/076-target-profile-capability-bitset.md) supplies target capability identifiers. This audit checks what the archived original ESP32 build artifacts carry. DMA capability on other variants and new target decisions remain separate.
