# RT-38 pinned PC99 build configuration and ELF scope

[X64-M0 and M1](../../../PLAN.md#651-sel4-x86-64-end-to-end-verification-rt-38-extension) require exact build configuration and machine-artifact inputs. The [upstream proof scope](RT-38-SEL4-X64-UPSTREAM-BASELINE.md) excludes the verified claim for the fast path. This follow-up asks whether an ordinary build from the pinned kernel source includes that path, and what changes in the generated configuration and image when it is explicitly disabled. It builds two Linux x86-64-hosted, freestanding kernel artifacts from the exact release source. It performs no boot or proof replay.

## Method

The runner verifies all 1,010 regular source files from the upstream kernel archive at `62e345c240a15671484530b4e6e069ce266c28d7` against public Git blob identities. It builds the upstream `configs/X64_verified.cmake` cache preset in a fresh Ninja directory. A second build passes the single explicit cache override `KernelFastpath=OFF`. Both builds create `kernel.elf` and the preprocessed C wrapper. The audit compares exact generated configuration, ELF program headers and the second view from GNU `readelf`. It normalizes only temporary paths in preprocessor line directives before comparing C artifacts across scratch directories.

```mermaid
flowchart LR
  Archive[Exact upstream kernel source archive] --> Verify[Verify 1010 Git blobs]
  Verify --> Stock[Unmodified X64 cache preset]
  Verify --> Scoped[Preset with fast path explicitly disabled]
  Stock --> Bind[Compare exact generated configuration and images]
  Scoped --> Bind
  Bind --> View[Cross-check ELF program headers]
```

The configuration and image are separate inputs to a future proof. Inferring proof coverage from the preset filename would miss an enabled feature. Inspecting the actual generated values allows a future wrapper to reject a mismatched profile. Building with a second configuration supplies a concrete discriminator while leaving the upstream release and workflow intact.

## Observations

| Setting or artifact | Upstream cache preset | Explicit fast-path override |
| --- | --- | --- |
| Architecture and platform | X86-64, PC99 | X86-64, PC99 |
| Build configuration | Verification build, non-MCS, one core, 16 domains | Same selected settings |
| Floating-point context | FPU enabled with `XSAVE` | Same selected settings |
| VT-x and IOMMU | Both disabled | Both disabled |
| `FASTPATH` | Enabled | Disabled |
| Linked image | 145,080 bytes, three load segments | 145,048 bytes, three load segments |

Each exact image independently agrees with the binutils header view. Both images have read, write and execute bits on the three recorded ELF load segments, which also produces the linker warning in the receipt. Those flags describe the file's loading metadata. They establish no result about permissions installed by startup or later page-table code. The earlier [higher-half ELF pilot](RT-38-X64-HIGHER-HALF-ELF.md) uses a deliberately different two-segment layout with separated flags. Its restricted loader profile cannot be assigned to these upstream images. The two upstream binary identities and normalized preprocessed digests differ across configurations and agree across both seed runs.

The prepared executor initially lacked `xmllint` and a compatible `typing_extensions` module for the system Python, causing two observed build refusals. Both were resolved by unpacking exact Debian packages in a temporary workspace. The [setup record](SEL4-X64-BUILD-SCOPE-01/build-setup.json) preserves those outcomes. This is an upstream C build and load-header check, independent of the [official CI status audit](RT-38-SEL4-X64-UPSTREAM-CI.md). Exact proof flags and checked theorems, startup, ring and page-table transitions, runtime behavior, and LLMLang implementation correspondence remain open. Neither artifact was executed.

## Reproduction

The [runner](SEL4-X64-BUILD-SCOPE-01/check.py) uses CPython 3.12.14 for the audit, Debian system Python 3.13.5 for upstream generators, GCC 14.2.0, GNU binutils 2.44, CMake 3.31.6 and Ninja 1.12.1. The [package list](SEL4-X64-BUILD-SCOPE-01/packages.json) records exact URLs and package digests for the extracted build tools. Unpack those archives into a common `TOOLS` directory with `dpkg-deb -x`. The measured system provides Debian `libxml2`, `libarchive`, `libcurl`, `libjsoncpp`, `python3-ply` and `python3-yaml`, with the versions used in the setup record. The [receipt](SEL4-X64-BUILD-SCOPE-01/evidence.json) records exact executable and artifact digests, selected flags, program headers and source metadata hashes. The diagram was checked against the two configured build paths. Hosted rendering was outside local validation.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-BUILD-SCOPE-01
revision=62e345c240a15671484530b4e6e069ce266c28d7
out=$(mktemp -d)
curl -fL "https://codeload.github.com/seL4/seL4/tar.gz/$revision" -o "$out/source.tar.gz"
gh api "repos/seL4/seL4/git/trees/$revision?recursive=1" > "$out/tree.json"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/source.tar.gz" "$out/tree.json" "$TOOLS" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
