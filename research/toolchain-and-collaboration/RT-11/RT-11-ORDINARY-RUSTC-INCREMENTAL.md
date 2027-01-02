# Ordinary incremental rustc after a consumed state-contract edit

**Study** `compiler-invalidation/c2` · **Experiment** `ORDINARY-RUSTC-INCREMENTAL-01` · **Baseline** `489f4f227125481d5ae194185a82c8ef04a6b109` · **Status** Partial · **Decision** No compiler or artifact policy adopted.

## Question and result

[PLAN §3.2](../../../PLAN.md#32-incremental-analysis-and-invalidation) asks whether partial compiler recomputation preserves the outcome of a clean build after a consumed dependency changes. The prior [ordinary verification replay](RT-11-CONSUMED-STATE-BUILD-VERIFICATION.md) verified the correct edited premise but always ran the native compiler from a new physical source path. This follow-up runs the same case at the ordinary build entry point with a candidate local rustc incremental profile. Both preregistered runs reused three of four native codegen units on the first request after the consumed contract edit. The four native object members and a separately linked executable match the respective empty-cache build byte for byte. The complete delivered archive differs in its serialized Rust metadata. This fulfills the observed native reuse portion and triggers the preregistered complete-artifact falsifier. [Preregistration](ORDINARY-RUSTC-INCREMENTAL-01/scope.md)

| Registered criterion | Independent check and observation | Remaining obligation |
| --- | --- | --- |
| `c2` · Exercise compiler reuse after an edit to a consumed dependency contract. Compare artifacts, invalidated actions and cost with a fresh build and explain every false hit or avoidable miss. | Real verifier and rustc use the edited snapshot. Three unchanged object and bitcode pairs survive the first edit in two runs. The fourth pair is replaced or rewritten and matches the fresh products. All four native archive members and the linked native oracle are exact. Complete archive identity fails. [Raw seed 37](ORDINARY-RUSTC-INCREMENTAL-01/replay-37.json) · [raw seed 91](ORDINARY-RUSTC-INCREMENTAL-01/replay-91.json) · [comparator](ORDINARY-RUSTC-INCREMENTAL-01/summarize.py) | Explain the serialized metadata differences using an independently checked comparison of the metadata consumed by downstream compilation, or reproduce the entire archive with a candidate policy that retains actual partial work. Keep complete result admission separate from the supported local work observed here. |

## Method

Start from the r7 genuine published projected-state provider and caller. V2 weakens the consumed provider exit invariant from `lower >= 0` to `lower >= -1`. Provider writes stay `upper := 2` and `lower := 1`, with the same provider body and type. The selected provider contract, consumed IDs and ordinary caller snapshot change. The original rejected upper-bound relaxation still produces a transition witness with `upper` changing from 3 to 2. The authoring harness publishes the accepted cases and calls the same build RPC as r7.

The existing ordinary launcher supports choosing `RUSTC`. [Native implementation](../../../draft/src/server/native.rs#L4608) The experiment delegates to unmodified rustc with `-C incremental=cache`, `-C codegen-units=4` and a scratch-path remap. The adapter preserves the other ordinary options, places the exact generated Rust bytes at one logical filename and copies the exact completed archive back to the server's normal temporary output. Both primed and empty-cache requests use the same compiler input path, output path, working directory and settings. After the ordered primed requests, remove the private compiler cache and start a fresh ordinary Toolchain catalog. The same output path in this comparison keeps compiler path-bearing identity fixed. No output delivery shortcut is taken. [Launcher](ORDINARY-RUSTC-INCREMENTAL-01/compile.py) · [runner](ORDINARY-RUSTC-INCREMENTAL-01/check.py)

~~~mermaid
flowchart LR
    V["V1 and edited V2<br/>genuinely published snapshots"] --> B["Ordinary build_package<br/>proof and native build"]
    B --> R["Stock rustc via RUSTC<br/>fixed logical input and output"]
    R --> W["Prime V1, repeat V1,<br/>first V2, repeat V2"]
    R --> E["Clear increment cache<br/>fresh Toolchain catalog, V2"]
    W --> O["Compare cache objects, archive<br/>members and native execution"]
    E --> O
~~~

The left-to-right flow separates the ordinary verification boundary from the experiment's selected compiler configuration. The two rustc branches are successive on the same stable logical path. Elapsed rustc child process and complete ordinary request intervals exclude later archive inspection and probe compilation.

A codegen unit is one rustc backend partition. Retain the previous session's object and pre-LTO bitcode handles until the compiler exits so an inode number cannot be recycled while it is under observation. An observation counts as reuse only when device, inode, size, digest and modification time agree. An in-place pre-LTO rewrite keeps its inode and changes its bytes. Counting inode identity alone would overstate the reuse on this edit. Match each resulting object by size and SHA-256 to its corresponding shipped archive member. Independently list native definitions with GNU `nm` and compile, link and execute a fresh Rust consumer against each exact returned archive. It reports `(0,0,7)` before and `(1,2,7)` after the update.

## Work and elapsed cost

Each paired row reports two independent authoring/catalog runs in seed order 37 and 91. All ordinary builds start one stock compiler process. Codegen reuse is measured per run and by file role. Proof counts use the ordinary build-verification journal. The implementation's build receipt is `unchecked`, distinct from the verified publication and the observed state verification work.

| Request | Objects reused / 4 | Pre-LTO products reused / 4 | Proof verdict hits / misses | Direct Z3 checks | rustc elapsed, ms | Ordinary request elapsed, ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Prime v1 | 0 | 0 | 0 / 4 | 19 | 367.24 / 318.09 | 915.24 / 912.48 |
| Repeat v1 | 4 | 4 | 4 / 0 | 0 | 164.52 / 116.12 | 267.38 / 208.11 |
| First edited v2 | 3 | 3 | 0 / 4 | 19 | 219.10 / 164.77 | 422.40 / 358.81 |
| Repeat v2 | 4 | 4 | 4 / 0 | 0 | 114.77 / 114.87 | 218.16 / 276.59 |
| Empty-cache v2 | 0 | 0 | 0 / 4 | 19 | 265.80 / 315.27 | 746.89 / 838.11 |

![Observed compiler and complete request costs in both preregistered runs](ORDINARY-RUSTC-INCREMENTAL-01/latency.svg)

Compared with empty-cache v2, the first edited request took 46.70 and 150.50 ms less in the compiler, and 324.49 and 479.30 ms less across the complete request. Costs use monotonic host wall time. They reflect one workload, always in primed-before-empty order on a shared host with uncontrolled OS caches. Warm Toolchain process state and operating-system state can contribute to the complete request difference. These samples do not estimate general speedup, CPU work or the latency of default configuration. [Recomputed values](ORDINARY-RUSTC-INCREMENTAL-01/summary.json)

The first edited request has one generation hit and two misses, like empty-cache v2. The prior verdicts do not discharge the changed checks. All edited run variants yield the same eight backend cache product payloads as the empty-cache comparison. The changed unit holds the caller's generated functions with new pinned symbol identities. Both its code object and pre-LTO bytes differ from v1. The stable backend products are direct physical reuse and independently match clean content. No stale proof hit or native artifact mismatch occurs in this cohort.

## Archive discrepancy and relation to the registered record

The complete archive diverges consistently, including on exact unchanged repeats. In the targeted third run, GNU binutils localizes all differing ELF member sections to the rustc payload `.rmeta` inside `lib.rmeta`. The ELF symbol listing and other sections match. The first edited payload is 409,391 bytes and empty-cache v2 is 407,599 bytes, a difference of 1,792 bytes. Both expose the same set of 6,782 distinct printable strings of length eight or greater. Sizes and digests repeat for each route across the two primary runs and the diagnostic. Timing from the diagnostic is excluded. The fixed-path input and same-version controls localize the discrepancy to cache-history-associated Rust metadata. The experiment does not resolve which encoded records differ or whether every downstream Rust use reads them equivalently. The exact linked probe establishes one downstream use. [Diagnostic run](ORDINARY-RUSTC-INCREMENTAL-01/replay-113.json) · [ELF section ledger](ORDINARY-RUSTC-INCREMENTAL-01/metadata.json) · [diagnostic script](ORDINARY-RUSTC-INCREMENTAL-01/metadata.py)

| Registered report | Proven work boundary and interpretation |
| --- | --- |
| [r3 · Consumed contract native action](RT-11-CONSUMED-CONTRACT-NATIVE-ACTION.md) | The provider-only proposed key would alias a changed required contract. No stale runtime cache hit was delivered. Real builds produced path-bearing differing archives. |
| [r4 · Ordinary C shared build](RT-11-CONSUMED-CONTRACT-SHARED-LIBRARY.md) | C ELF and header bytes agree on repeat, yet the server invokes rustc and replaces both. This identifies a potential exact delivery reuse boundary. |
| [r5 · Verified consumed action cache](RT-11-VERIFIED-CONSUMED-ACTION-REUSE.md) | The private cache skips six exact whole-result repeats per replay and rebuilds on the changed premise or missing header. Those misses are warranted by the exact identity and required output inventory. |
| [r6 · Generated header invalidation](RT-11-GENERATED-HEADER-INVALIDATION.md) | A same-byte rewrite causes an extra Make/GCC action. Preserving the timestamp of that unchanged header avoids it under the tested rule. The ABI edit causes the expected different native C work. |
| [r7 · Consumed state build verification](RT-11-CONSUMED-STATE-BUILD-VERIFICATION.md) | Ordinary verification rechecks the edited premise and reuses same-version proof verdicts while rustc still starts. A direct remap control addresses the earlier physical source-path variation. |
| This follow-up | Backend object-level skips are observed after the edit at an ordinary build entry point under an explicit research compiler configuration. The replacement is required by the clean backend evidence. Whole-result reuse still has an unresolved metadata equality obligation. |

No discrepancy justifies skipping ordinary verification or accepting a complete prior delivery solely from equal machine instructions. The comparison narrows what an invalidation policy must preserve under [ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md) and [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md). The candidate needs an independently checked metadata comparison or an exact deterministic output strategy. Re-run the same ordered warm and empty-cache inputs under that strategy, with the same physical reuse controls and downstream Rust interface tests. Keep `c2` partial pending the complete comparison.

## Reproduction and evidence review

Run from the repository root with the full Git history. The
[runner](ORDINARY-RUSTC-INCREMENTAL-01/check.py) reads the plan and
Stage 3 registry from `489f4f22` because registering a new report changes
both live files. Their original blob IDs and SHA-256 digests remain in
the receipt. The earlier reports, measurements, harness and native
implementation must still match that revision in the checkout.

To compare all 16 input identities against the archived first sample
without invoking the compiler or server, run the following check.

```sh
python3 -B - <<'PYTHON'
import json, runpy
from pathlib import Path
study = Path("research/toolchain-and-collaboration/RT-11/ORDINARY-RUSTC-INCREMENTAL-01")
pins = runpy.run_path(str(study / "check.py"))["source_pins"](Path.cwd())
assert len(pins) == 16 and pins == json.loads((study / "replay-37.json").read_bytes())["pins"]
PYTHON
```

For new measurements use the pinned r7 server image and selected Rust toolchain. The runner validates the image SHA-256, Git blobs and maintained test inputs. The raw samples record Python 3.12.14, Rust 1.85.1 and GNU binutils 2.44 with binary digests. The ordinary negative-control receipt records Z3 4.13.3. Set the two variables below to the exact Toolchain launcher binary and rustc binary before running. Keep new observations in temporary storage and compare them with the committed raw samples.

```sh
study=research/toolchain-and-collaboration/RT-11/ORDINARY-RUSTC-INCREMENTAL-01
evidence=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    --server "$LLMLANG_SERVER_RESEARCH" --rustc "$RUSTC_RESEARCH" \
    > "$evidence/replay-$seed.json" || exit 1
done
RT11_METADATA_DIRECTORY="$evidence" PYTHONHASHSEED=113 python3 -B "$study/check.py" \
  --server "$LLMLANG_SERVER_RESEARCH" --rustc "$RUSTC_RESEARCH" \
  > "$evidence/replay-113.json" || exit 1
python3 -B "$study/metadata.py" "$evidence" > "$evidence/metadata.json" || exit 1
python3 -B "$study/summarize.py" --evidence "$evidence" > "$evidence/fresh-summary.json" || exit 1
python3 -B "$study/summarize.py" --svg "$evidence/latency.svg" > "$evidence/summary.json"
```

The last command recomputes the committed comparison and plot from archived observations. Fresh replay timings and inode numbers are expected to vary. The preceding `--evidence` command checks the new route-level invariants without applying the archived plot scale. The archived comparator independently rederives the proof counts, digest matches and work-product classifications. The primary and third seeded runs used the same source and oracle. External reproduction and interpretation of the serialized metadata remain pending. This report supplies experimental evidence, without proposing an architecture decision.
