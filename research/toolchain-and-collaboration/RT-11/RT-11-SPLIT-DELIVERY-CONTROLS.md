# RT-11 — Split debug delivery after a consumed Rust edit

**Study:** `compiler-invalidation/c2`. **Experiment:** SPLIT-DELIVERY-CONTROLS-01.
**Status:** Partial evidence for the original criterion; bounded native control completed.
**Outcome:** Matching original executables and packed debug files do not establish the required source-line observation.
**Baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9`. **Decision status:** No architecture change.

## Question and scope

The [LLMLang-backed linked-edit study](RT-11-REPRODUCIBLE-LINKED-EDIT.md) found exact warm/clean linked bytes under a delivery profile that drops symbols, and exact packed DWARF under a separate profile whose default linked images still differed. It did not exercise address-to-line behavior. This follow-up isolates a candidate delivery/debug tradeoff using the same rustc, ld and readelf executable identities, but a **synthetic Rust fixture**. It does not rerun the historical LLMLang server, test a production cache hit, or replace the earlier result.

Change the consumed bridge function's result and remove a separately observed v1-only API. Keep consumer source, compiler options and input/output names fixed within each study cell. Two toolchain flags separate candidate approaches: suppress the linker build ID, or additionally discard local symbols at link time. The reference uses stock packed split DWARF. Every configuration compiles both warm and fresh states before comparing original (not normalized) artifacts at the same path. An independent numerical oracle checks observable results and refuses the stale API; an independent GNU resolver checks the linked address of a stable global marker.

The [protocol](SPLIT-DELIVERY-CONTROLS-01/protocol.json) was published in `9dc1f5ea98e5a775fbfd4b04e231f78d0f7a1492`. An initial attempt stopped before any build because the runner did not strip the key-name suffix before looking up the pinned tool identity; correction `c64473ea3367fc7fefc65cafcae523cea149d843` was published before collection. After the observed plain resolver result, the [inline amendment](SPLIT-DELIVERY-CONTROLS-01/inline-amendment.json) was published in `66eba4bc46e9ac2d8d329e97323ebc84cb9dd66e`. Implementation `d7f7b200c9fe01a2bc19d927bb9b9d58b849c93d` reran every cell and retained both queries at the same linked address. The hypothesis was that inline-aware resolution might show the missing consumer frame. That expectation is not a replacement for the primary protocol's result.

```mermaid
flowchart LR
    A["Pinned synthetic bridge v1 or v2"] --> B["Compile same consumer with retained products"]
    A --> C["Compile consumer with empty cache"]
    B --> D["Compare original ELF, DWP and files"]
    C --> D
    B --> E["Independent runtime and stale API controls"]
    C --> E
    D --> F["Resolve the global marker address"]
    F --> G["Separate result, code identity and debug observation"]
```

The comparison at D is within a fixed physical case path. It is intentionally distinct from comparing executables produced in different temporary paths.

## Results

| Profile | Reused products, per first edited build | Exact ELF and DWP, edited vs fresh | ELF sizes, edited vs fresh matched | Consumer source line, same address |
| --- | ---: | ---: | --- | ---: |
| Stock packed split DWARF | 6/8 | 4/4 pairs | 3,978,656 bytes | 0/20 plain; 0/10 inline-aware |
| Suppress GNU build ID | 6/8 | 4/4 pairs | 3,978,568–3,978,576 bytes | 0/20 plain; 0/10 inline-aware |
| Suppress build ID and discard local symbols | 6/8 | 4/4 pairs | 3,935,840 bytes | 0/20 plain; 0/10 inline-aware |

All 60 consumer builds ran the same three independently predicted ordered triples, using the correct v1 or v2 result. The 24 v1-only control probes ran and printed 17; all 36 v2 probes failed at compile time with `E0425`. For each of the 12 first edited builds, six earlier work products were physically retained and two replaced or removed. The independent audit compares filename, device, inode, size, mtime and digest against held-open prior descriptors. This is product reuse, not a compiler query-level hit count.

The archived raw outputs support exact warm/fresh ELF equality in all 12 pairs, including stock split DWARF. DWP size is 14,688 bytes for the first-edited and fresh observations. In contrast, **per-profile ELF digests differ across the two independent temporary paths** in each cohort. Suppressing build ID and discarding local symbols did not establish reproducibility across paths. The two alternatives did preserve the tested runtime observation, but this example cannot attribute them the equality already seen in the stock profile at a stable path.

GNU `addr2line` reported the actual function symbol `debug_marker` and `bridge.rs:1` at its instruction address in 60/60 plain lookups. The inline-aware query also reported just that one location in 30/30 amended lookups. A source marker can resolve to the inlined callee location, rather than to the expected consumer frame; this observation does **not** show that debug information was discarded, that any debugger cannot step the code, or whether the external companion was consulted. Neither artifact equality nor runtime success meets the primary debug criterion.

![Paired elapsed times per profile and repetition](SPLIT-DELIVERY-CONTROLS-01/elapsed.svg)

The measurements cover the compiler driver, which includes linking and the packed debug step. Inspection and executed behavior are outside that interval. First edit was faster in 10/12 ordered host observations, slower in two. No population speedup or statistically stable advantage is inferred.

## Reproduction, review and remaining work

Use Linux x86-64, CPython 3.12.16, rustc 1.85.1 (LLVM 19.1.7), GNU ld/readelf/addr2line 2.44; the raw receipts carry the tool identities. Use a fresh writable directory and the named preregistration. Exact timestamps, work-product metadata, paths and output hash values can vary. The initial plain-only runner and audit can be read at `c64473ea3367fc7fefc65cafcae523cea149d843`; the live runner implements the separately registered inline query. The two original captures are [plain](SPLIT-DELIVERY-CONTROLS-01/initial-raw.json.gz.b64) and [inline-aware](SPLIT-DELIVERY-CONTROLS-01/inline-raw.json.gz.b64). Their decompressed SHA-256 values are `75c16f848b83db1f7cd82a08630fd7d18ab55f0ea7b5fd5a11d9114b385c5f2b` and `65d30d2032f4e56f8e49674db866672c74d22e4713dc260924cf91b835a2c80b`.

```sh
study=research/toolchain-and-collaboration/RT-11/SPLIT-DELIVERY-CONTROLS-01
tmp=$(mktemp -d)
base64 -d "$study/initial-raw.json.gz.b64" | gzip -dc > "$tmp/initial.json"
base64 -d "$study/inline-raw.json.gz.b64" | gzip -dc > "$tmp/inline.json"
git show "c64473ea3367fc7fefc65cafcae523cea149d843:$study/audit.py" > "$tmp/initial-audit.py"
python3 -B "$tmp/initial-audit.py" "$tmp/initial.json" | cmp "$study/initial-evidence.json" -
python3 -B "$study/audit.py" "$tmp/inline.json" | cmp "$study/inline-evidence.json" -
python3 -B "$study/chart.py" "$study/initial-evidence.json" "$study/inline-evidence.json" |
  cmp "$study/elapsed.svg" -
python3 -B "$study/run.py" --rustc "$RT11_RUSTC" --protocol-commit 9dc1f5ea98e5a775fbfd4b04e231f78d0f7a1492 > "$tmp/fresh.json"
python3 -B "$study/audit.py" "$tmp/fresh.json"
```

**Scope still open:** the original compiled-artifact discrepancy for the LLMLang-produced archive, attribution of reuse through the normal Toolchain path, and debugger address resolution, breakpoint/line stepping and changed-companion controls on the actual archived pair. The exact historical server was not found on the available executor and GDB was not present. The successor experiment should use the original exact historical inputs and a debugger with an explicitly controlled companion lookup; compare the source location and resolved inline stack against a frozen source oracle. The independent audit and native tests ran for this synthetic scope; an external review and GitHub-rendered review have not yet run. No full `c2` or production support claim.
