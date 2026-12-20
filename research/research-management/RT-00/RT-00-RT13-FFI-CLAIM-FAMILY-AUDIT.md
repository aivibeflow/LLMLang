# RT-00 — Direct RT-13 FFI family: exact claims and independent archive checks

**Study:** `corpus-claim-evidence/c3,c4` · **Outcome:** bounded corpus advancement; both global criteria remain open

**Baseline:** `b31944dfe221f85eefe18a6ce8dd61af2c418c2f` · **Research tree:** `3bb48096f92b959baf0c836b2cec00229b405648`

**Prospective registration:** [RT13-FFI-CLAIM-FAMILY-01](RT13-FFI-CLAIM-FAMILY-01/preregister.json) was published and verified at `c389ba0231cbe91fc3f50780e48850d9d2ab7951` before reviewing the claims or outcomes.

**Decision:** No ABI policy, production toolchain, research registry or shared PR changed.

## Population and coverage

This is the whole natural `RT-13-FFI-*.md` family of direct reports, not all RT-13. The **24 documents** match by exact path and blob with originally uncredited rows in the pinned 2,036-path census. Adjacent RT-13 non-FFI-prefixed reports and other prior audited families were not included. All **878 physical lines** have a scope in the ledger: **114 claim groups** cover 352 span lines (including table separators inside ranges); 526 other lines are assigned to formatting, headings, or procedural scaffolding. The repeat checker rejects any non-scaffold prose without an explicit disposition, duplicate/missing reports or overlapping scopes. Three groups on the separate signing/integrity comparison are metadata/scoped exclusions, not checked observations. Library algorithm behavior was not audited. No protected material, offensive or cryptanalytic experiments, new native providers, seL4, or Sail work.

[Machine-readable evidence and claim spans](RT13-FFI-CLAIM-FAMILY-01/evidence.json) preserve exact coordinates and slice digests, original evidence path where applicable, scope/remaining limitation, the family falsifier and affected decision. The 114 groups comprise 5 independent reconstructions, 8 checks of retained concrete observations, 24 checks of archived aggregate/metadata and identity, 5 historically reported-only claims, 32 reproduction-recipe statements, 17 scope statements, 19 open transfer boundaries, 1 method and 3 exclusions. Names and coordinates permit subsequent independent review; this does not make every claims class an empirical observation.

```mermaid
flowchart LR
    A["Exact direct FFI report and claim span"] --> R["Bound original artifact and target"]
    R --> C["Retained concrete values or metadata"]
    R --> H["Archived counts/digests; actual run is historical"]
    R --> U["Missing, excluded or unmatched scope"]
    C --> O["Independent value/identity/coverage check"]
    H --> D["Reconstruct expected result or separately recount"]
    O --> L["Scoped claim; do not transfer to production"]
    D --> L
    U --> L
```

## Main evidence

| Question | Checked in this audit | Boundary retained |
| --- | --- | --- |
| Aggregate and variadic calling conventions | Recompute all 24 typed aggregate output vectors from retained inputs, preserve the whole-stream digest for **288** positive original observation slots, and recompute mismatching mixed-pair coordinates on **144** retained negative mixed-pair rows. For default promotions, independently round the input double to binary32 then widen; verify **960 concrete retained binary64 values**, of which 480 are preserving-route values. The bypass differs on nine indices per profile. | Positive aggregate native rows are represented by original stream digests, not a complete second raw stream. The variadic ledger retains the binary64 field and mismatch indices, not every raw native field. Microsoft convention tested on Linux is not Windows execution. |
| Callback, interpreter and affine lifetime | Recompute **1,176 concrete returned values** across 294 archived cases from exact payload, offset, thread class and generation. Separate C/CPython/Rust 504 returns from Go/Java 672; each preserves its typed-error boundary. Recount 96 loaded callback cases, including 24 still before invocation; 36 embedded CPython lifecycle events and 48 ordered allocator events retain separate lifecycle labels. | Historical executed outputs, no current native runtime or arbitrary concurrency claim. Callback generation and error containment belong to exact exercised routes. |
| Header-derived declarations and ordinary loaded-provider receipts | Recompute eight complete Linux mock Win32 outcomes and retain three independent PE import names. Record the ordinary SQLite/POSIX declaration-vs-behavior discrepancy (12 archived differences). Rejoin preserved loader records without running loader fixtures: among 126 later bindings, 70 match observed semantics, 42 match exact artifact identity, and 28 behavior matches use a different recorded identity. | Mock Windows API is not Windows execution; a matching observed result or dependency name is not proof the requested provider ran. No provider mismatch scenario regenerated, no cryptographic computation replay. |
| Hosted, freestanding, Mach-O/COFF and target package | Recheck all 16 stored object data-model/geometry records, 64 archived C↔LLVM cross-link cells, 96 **historical** native Linux host slots sharing one 24-row expected table, and eight SDK-free BSD/Android link cells. Separate 2 COFF and 3 Mach-O cross-only profiles, 4 emulated freestanding profile ledgers, Xtensa object-only and 4 logical package target records. | Reading stored geometry/metadata is not parsing new object bytes; cross-link/SDK/target and observation remain separate. No emulator or new native launch. |
| Scoped Linux/provider preservation and receipt policy | Recount 1,344 historical preserving Linux x86-64/AArch64/RV64 slots and 276 same-scalar/different-effect controls from retained route counts; recount 1,008 preserving and 432 contrast exports (198 divergences), 15 conditional archival control dispositions and six exact cache action scopes. | Linux on target hardware where archive only says user-mode remains unverified. No fresh theorem/CI, signature evaluation, or proof reuse authority; digests and recorded counters are not concrete archived values. |

An output-only oracle misses source, call scope, or ordered effects in several already archived samples; an artifact-only oracle misses SDK/runtime qualification. Use this tranche as exact coordinate evidence for the pinned corpus, not a replacement for broader ABI acceptance or runtime tests. The remaining material claims outside this 24-file prefix are unaccounted by this study. Within the family, current maintained ABI correspondence, independent target execution, whole-language support, separately unavailable raw receipts, and deferred/out-of-scope artifact integrity work are preserved as boundaries.

## Reproduction

From the pinned source checkout with these four audit artifacts available:

```sh
audit=research/research-management/RT-00/RT13-FFI-CLAIM-FAMILY-01
PYTHONHASHSEED=37 python3 -B "$audit/check.py" | cmp "$audit/evidence.json" -
PYTHONHASHSEED=91 python3 -B "$audit/check.py" | cmp "$audit/evidence.json" -
```

The two seed runs returned identical output. Omitted whole documents, material prose and callback rows, overlapping ranges, a mutated aggregate word with identical subject and cross-link promoted to native were exercised and rejected. These controls validate the new bounded audit; the conclusions of earlier producers are not re-labeled as fresh observations.
