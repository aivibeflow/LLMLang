# Native invalidation after a consumed Rust crate changes

**Study** `compiler-invalidation/c2` · **Experiment** `CROSS-CRATE-CONSUMED-EDIT-01` · **Baseline** `8b162e75` · **Status** Partial.

## Question and result

Can stock Rust reuse backend work when the executable's source is identical and its actual compiled dependency changes? The [ordinary Toolchain study](RT-11-ORDINARY-RUSTC-INCREMENTAL.md) observed compiler reuse during regeneration of the package archive. The [earlier downstream check](RT-11-ORDINARY-RUSTC-METADATA-CONSUMER.md) compared uses of two v2 libraries with different metadata. This study changes the actual consumed crate between v1 and v2 at a stable path. The first v2 builds reuse three of four objects and three of four pre-LTO files. Warm and empty-cache v2 execute the same exported behavior, return the v2 revision marker and refuse the removed API. Their exact machine-code section agrees, while their original complete executable bytes differ. [Preregistration](CROSS-CRATE-CONSUMED-EDIT-01/scope.md)

## Exact dependency inputs and oracle

Reproduce the prior ordinary Toolchain v1 and v2 archives with exact matching digests and source correspondence before building any consumers. The stable Rust `bridge::run` adapter uses the actual version-specific exports of each ordinary archive. The research bridge intentionally adds a v1-only Rust function and a revision constant that changes from 1 to 2. Those are observed Rust interface changes to the adapter. They are separate from the actual earlier LLMLang state-contract edit.

The consuming executable has identical Rust source, flags and physical input/output paths on all selected routes. Prime its stock incremental cache with the v1 bridge and library, repeat it, copy both actual v2 archives to the same paths, and request first edited and exact repeated compilation. Then delete the incremental cache and make the empty-cache comparison under the same selected inputs. The consuming source prints the crate revision marker and exact native values. A separate consumer names the v1-only function and must succeed on v1 but refuse on both warm and clean v2 inputs.

~~~mermaid
flowchart LR
    V["Ordinary v1 then v2 Toolchain packages"] --> B["Stable bridge name<br/>revision marker and v1-only API"]
    B --> D["Unchanged stock Rust consumer source"]
    D --> W["Prime and edit with retained cache"]
    D --> C["Build v2 with empty cache"]
    W --> O["Compare physical reuse, native behavior and ELF"]
    C --> O
~~~

The independent comparator derives physical reuse from opened file handles and matching device, inode, modification time, size and digest. Prior handles stay open while stock Rust compiles. Equal digests alone cannot create a reuse observation. Neither a passing native probe nor an equal code section upgrades the original binary to an exact byte match.

| Primary route | Reused objects / 4 | Reused pre-LTO / 4 | rustc elapsed, ms, seed 37 and 91 |
| --- | ---: | ---: | ---: |
| Prime v1 | 0 | 0 | 217.34 / 271.38 |
| Repeat v1 | 4 | 4 | 170.90 / 165.08 |
| First v2 | 3 | 3 | 164.83 / 165.01 |
| Repeat v2 | 4 | 4 | 166.95 / 164.65 |
| Empty-cache v2 | 0 | 0 | 215.99 / 164.64 |

![Observed compiler time for exact known consumer source across both primary runs](CROSS-CRATE-CONSUMED-EDIT-01/latency.svg)

V1 runs report revision 1 and v2 runs report revision 2. Both produce the exact expected state sequence from five observations on two independent owners. The direct v1-only API consumer runs on v1 and fails with `E0425` on both v2 phases. The first edited executable and the exact repeated edited executable agree with each other in each run. The empty-cache executable has the same `.text` bytes and native output as its edited counterpart. The elapsed clock includes stock rustc compilation and linking, while cache inventory, ELF inspection and consumer execution are outside it. These two ordered host observations do not establish an elapsed speedup. [Seed 37](CROSS-CRATE-CONSUMED-EDIT-01/replay-37.json) · [seed 91](CROSS-CRATE-CONSUMED-EDIT-01/replay-91.json) · [independent summary](CROSS-CRATE-CONSUMED-EDIT-01/summary.json)

## Whole executable discrepancy

The separately preregistered third replay localizes different file-backed sections to `.note.gnu.build-id`, `.strtab` and `.symtab`. Stripping symbols alone still leaves unequal projections. Applying both stock symbol stripping and removal of the GNU build-ID note to copies results in exact matching projected files in this diagnostic. The earlier r7 library-level metadata diagnosis involved a different artifact boundary. The original unmodified downstream ELF files remain unequal. The projection is a comparison instrument and does not establish equivalence for debuggers, all metadata consumers or the full original artifact. [Diagnostic seed 113](CROSS-CRATE-CONSUMED-EDIT-01/replay-113.json)

This advances the registered requirement to exercise compiler reuse after a consumed edit. It shows actual downstream dependency invalidation with matching runtime values and matching code bytes for the selected case. Exact original artifact equality remains false, and ordinary Toolchain still supplies the upstream builds without offering this downstream cache configuration as a normal result-admission mechanism. The profile needs an exact reproducible output strategy or an independently justified equivalence policy before closing the remaining scope. [PLAN §3.2](../../../PLAN.md#32-incremental-analysis-and-invalidation)

## Reproduce

Use Rust 1.85.1, GNU binutils on Linux x86-64 and the exact previously prepared ordinary Toolchain binary. `BASELINE_CHECKOUT` is a checkout of `489f4f227125481d5ae194185a82c8ef04a6b109` with the earlier input files. The run uses actual hashes from the earlier ordinary archives. Each fresh run has new transient publication identities and times. The archived comparator re-derives reuse counts, refusal status and ELF projections with no change to files used by the ordinary compiler. Hosted SVG rendering was outside validation.

```sh
study=research/toolchain-and-collaboration/RT-11/CROSS-CRATE-CONSUMED-EDIT-01
out=$(mktemp -d)
for seed in 37 91 113; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --checkout "$BASELINE_CHECKOUT" \
    --server "$LLMLANG_SERVER_RESEARCH" --rustc "$RUSTC_RESEARCH" > "$out/replay-$seed.json"
done
python3 -B "$study/compare.py" --svg "$out/latency.svg" > "$out/summary.json"
```

The last command recomputes the committed observations and figure from the archived runs. The diagnostic ELF inspection was added after the first two primary runs under its own preregistration.
