# RT-00 verification archive routes and receipt boundaries

- **Research item:** [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus), RT-00.
- **Status:** Completed for the selected package references and receipt links.
- **Outcome:** All 32 declared archive routes responded to HTTP HEAD. The X64 receipt chain and shared tool digests match within the checked paths. Runtime package closure remains open.
- **Baseline:** `d2b334e129dc8646e2e41bbe5727c3366ee2e4cd`.
- **Evidence type:** Executable repository accounting and bounded public transport observation.
- **Decision status:** No decision requested.
- **Updated:** 2026-12-19.

## Problem and hypotheses

An experiment can identify its exact executable without retaining the package that supplied it. A URL can also respond without delivering the bytes declared in the experiment's manifest. This audit asks whether the public archive routes used by the recent X64 and VCG work were reachable, which tool identities carry across the related receipts, and where the archive record still depends on the original host. A missing route, absent receipt input or mismatching recorded digest falsifies the corresponding bounded claim.

## Existing evidence and alternatives

The [earlier verification citation delta](RT-00-VERIFICATION-CITATION-DELTA.md) catalogs rendered Markdown links and selected pinned upstream documentation. The RT-38 build, boot media and Bochs studies record most downloadable prerequisites in JSON manifests. These structured references are outside the rendered citation inventory. The Why3 differential study reuses a package setup documented in an older experiment, so its archive sources and the regression tools need separate identity checks.

A full independent replay would establish stronger acquisition evidence by inspecting each downloaded archive, verifying its digest, resolving its runtime dependencies and running the tools. The narrower replay here costs no package downloads and enumerates the exact artifact requests. It also checks internal receipt links offline. A URL-only inventory would miss scope changes between studies, such as the Boogie version difference described below.

## Scope and method

The cohort includes every declared archive in the three X64 JSON package manifests and every checksum-tagged archive in the RT-33 Why3 package setup table. Each route records the exact containing Git blob and source line, the declared hash algorithm, and the declared digest. The transport observation used HTTPS HEAD, disabled redirect following and recorded the effective status, curl exit, and download size. HEAD tests response headers on the observed client path. It supplies no archive payload or checksum verification.

The offline replay checks the byte digests of the X64 files explicitly named in the boot and later receipts. It also compares exact executable or firmware digest fields only when selected receipts give the tool the same role. The comparison establishes that the receipts record a shared identity. The selected hosts' executable bytes and the complete loader environment are outside this check.

```mermaid
flowchart LR
    A["Pinned package manifests and setup table"] --> B["Declared URLs and archive digests"]
    B --> H["Header-only observations"]
    R["Pinned experimental receipts"] --> C["Check named repository inputs"]
    R --> D["Compare shared tool digests"]
    H --> E["Archive availability and replay boundary"]
    C --> E
    D --> E
```

The two branches preserve a route observation and repository provenance separately. Neither branch supplies the missing archive-to-executable or full runtime dependency evidence.

## Results

| Cited package group | Declared URLs | HTTP 200 |
| --- | ---: | ---: |
| [seL4 X64 build tools](../../runtime-and-systems/RT-38/SEL4-X64-BUILD-SCOPE-01/packages.json) | 7 | 7 |
| [GRUB and media, QEMU and firmware, QEMU support](../../runtime-and-systems/RT-38/SEL4-X64-BOOT-QUALIFICATION-01/packages.json) | 16 | 16 |
| [Bochs, terminal display and firmware](../../runtime-and-systems/RT-38/SEL4-X64-BOCHS-BOOT-01/packages.json) | 4 | 4 |
| [Why3, PRoot and libtalloc](../../formal-verification/RT-33/RT-33-WHY3-BOOGIE-ADAPTER-2026-11-25.md#reproduce) | 3 | 3 |
| [Boogie 3.5.8 and .NET 8.0.34 from the older named-goal experiment](../../formal-verification/RT-33/RT-33-WHY3-BOOGIE-ADAPTER-2026-11-25.md#reproduce) | 2 | 2 |
| **Total** | **32** | **32** |

The counts enumerate the cohort on one client at 21:28:49 UTC on 2026-12-19. Curl reported zero downloaded body bytes, no redirects and exit status zero for every route. There is no sampling interval or claim about later mirror retention.

| Claim | Primary evidence and scope |
| --- | --- |
| C-01. All 32 archive routes returned HTTP 200. | Bounded transport observation. The receipt binds the response roster to the four exact source artifacts. It preserves the expected SHA-256 and SHA-512 strings as declarations. |
| C-02. The X64 receipt chain names 28 input references across 10 distinct repository paths, with exact current bytes for every reference. | Offline Git observation. The [qualification](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BOOT-QUALIFICATION.md), [Bochs boot](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BOCHS-BOOT.md), [Yield](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BOCHS-YIELD.md) and [page-walk](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-PC99-PAGE-WALK.md) records bind these inputs. Five media/tool hashes agree across qualification and Bochs boot. All nine tool hashes in the Yield receipt agree with the corresponding Bochs boot entries. |
| C-03. The native and Why3 comparisons record identical Boogie and Z3 digests. The migration receipt also records that Z3 digest. | Offline receipt comparison. The [Why3 differential](../../formal-verification/RT-33/RT-33-VCG-WHY3-DIFFERENTIAL.md) specifies Boogie 3.5.5. The older named-goal archive's Boogie 3.5.8 is a different tool version. The package setup link supplies the Why3 bundle only for this reuse. The [migration study](../../formal-verification/RT-33/RT-33-VCG-MIGRATION-GATE.md) records the exact selected Z3 executable. |

The [subsequent Boogie 3.5.5 package replay](../../formal-verification/RT-33/RT-33-BOOGIE-355-NUGET-REPLAY.md) binds the archived shim and all 48 installed payload files to the public NuGet archive and verifies the six paired named goals. The repository signature check reports unresolved revocation status for its chains.

## Limitations and decision boundary

The [X64 build study](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction) uses system tools and libraries beyond its extracted package manifest, including GCC, Debian system Python and Python modules. Bochs uses the host's util-linux `script`, whose executable digest is in both emulator receipts and whose archive is outside this manifest cohort. The three confirmed Why3 bundle routes do not establish acquisition of the full differential toolset, including the precise Boogie, Z3 and cvc5 executables. The recorded runtime hashes are useful comparison identities. A complete snapshot would additionally need verified package-to-executable bindings and any unbundled host inputs for each route.

## Draft impact and traceability

The replay covers only the stated references and receipt fields. It does not run the verifiers, execute kernel images, establish historic causal provenance, or test the claims those executions address. No upstream content was copied and no optional dependency or specification rule is introduced. Broader corpus citation and snapshot criteria in §0.1 remain open.

## Reproduction and quality-gate review

**Fixture:** [archive route and provenance receipt](VERIFICATION-ARCHIVE-ROUTES-01/evidence.json), including each exact repository source and archived response metadata.

**Tool versions:** CPython 3.12.14, Git 2.56.1 and curl 8.14.1 on Linux.

**Expected output:** the [runner](VERIFICATION-ARCHIVE-ROUTES-01/check.py) exits with code 0 when pinned references, receipt inputs and tool comparisons match the archived JSON. The optional `--observe` mode writes to a new path and takes a fresh HEAD sample. Mirror responses can change.

```sh
study=research/research-management/RT-00/VERIFICATION-ARCHIVE-ROUTES-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --verify "$study/evidence.json" || exit 1
done
```

Q1 traceability, Q2 inspectable method, Q3 evidence classification, Q4 negative controls and Q5 decision boundary pass for this scope. Offline replay refuses a missing or duplicated observation, an unexpected transferred body, and a mismatching recorded tool identity. The runner independently reads pinned Git bytes and shares the original receipts as evidence. No separate human approval was performed. The flow diagram was checked against the method. Hosted visual rendering was outside local validation.
