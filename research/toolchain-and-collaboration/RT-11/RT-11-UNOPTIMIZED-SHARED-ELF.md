# RT-11 — Location-dependent unoptimized C shared ELF

- **Registry study** `build-action-authority/c2`
- **Experiment** `UNOPTIMIZED-SHARED-ELF-01`
- **Baseline** `ad8b3581c1f4bf499921d878af320ab6bb0d26ca`, with delivery evidence from `8b162e7541b5c85ab3c05909d80cb536e8c660c5`
- **Evidence** Ordinary Toolchain output, controlled compiler replay, independent ELF readback and synthetic ABI observations
- **Status** The fixture-level variance has a reproduced cause. General action-result authority remains open.

## Question and boundary

The [ordinary delivery experiment](RT-11-NORMAL-DELIVERY-BOUNDARY.md) found that two clean unoptimized C shared library builds had equal sizes, generated-source hashes and exported observations but different ELF digests. Does the difference depend on compiler paths or another unrecorded input, and do the differing bytes appear in a loadable region? This matters for LLMLang build-action identity because a remotely reused byte-exact artifact has a stronger contract than an artifact that returns the same value on one input.

The [Rust archive experiment](../../formal-verification/RT-33/RT-33-EXACT-RUST-METADATA-PATH.md) separated source, compiler working directory and output paths for an O3 `rlib`. Its changes were in the Rust metadata member. The C shared library is a different artifact and the relevant distinction is between the linked file, its named sections and the ranges the ELF program headers map. A section or program header match does not establish behavior.

The [protocol](UNOPTIMIZED-SHARED-ELF-01/protocol.json) appears with the measurements at `51c6cc70`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the earlier `d5aba719`. It compares both ordinary optimization profiles without changing their command. A newly authored pilot produced different snapshot IDs across seeds, so the final runs imported one exact frozen provider and consumer pair into all four clean catalogs. The [exported SPG archive](UNOPTIMIZED-SHARED-ELF-01/subject.tar.gz) retains both packages and their file manifest. The observed consumer snapshot is `ac9c859cde006e6059de7372aa0437f62c4c56a30ce3e359e456069b36c58f79`.

~~~mermaid
flowchart LR
    S["Exact exported consumer and provider"] --> O["Ordinary builds in independent catalogs"]
    O --> C["Archive actual compiler argv and generated source"]
    C --> D["Replay source, working-directory and output paths separately"]
    C --> R["Replay two roots under one logical source path"]
    O --> E["Compare complete ELF, sections and PT_LOAD ranges"]
    D --> E
    R --> E
    E --> A["Check changed byte spans and native ABI"]
~~~

The detached controls use one fixed generated Rust input. The compiler wrapper records the normal source and arguments before forwarding them verbatim. The intervention that maps two distinct roots to `/llmlang-fixture` applies only in detached controls.

## Outcomes

Each seed measured four ordinary and 16 detached builds. All 40 linked libraries returned 41 through the named C ABI entry in fresh Python processes. Both ordinary headers per profile and seed match the same 162-byte header. The same 26,282-byte generated Rust source and matched logical arguments were captured in all ordinary comparisons.

| Comparison | Optimization off | Optimization on |
| --- | --- | --- |
| Separate ordinary catalogs | 25 changed bytes in seed 37 and 26 in seed 91 | Equal across both catalogs and seeds |
| Repeat the same direct invocation | Equal | Equal |
| Change only the absolute source path | 21 changed bytes in each seed | Equal |
| Change only the compiler working directory | Equal | Equal |
| Change only the output path | Equal | Equal |
| Change source and working directory roots together | 21 changed bytes in each seed | Equal |
| Map the two moved source roots to one logical path | Equal | Equal |

The ordinary unoptimized files each had 3,551,256 bytes. Only `.rodata` and `.note.gnu.build-id` differ. In each ordinary pair the changed spans consist exactly of five or six differing source-path bytes beginning in the literal stored at file offset 8,192, and all 20 bytes of the GNU build ID. In the direct source-only pair, the differing source-root letter and 20 build-ID bytes account for all 21 changes. The independently decoded `PT_LOAD` file extents are identical and cover every changed byte in both changed sections. No executable section changed in these pairs. The optimized files measured 3,550,272 bytes, contained none of the exact source path literals, and agreed byte for byte in the reported comparisons.

The independent visitor checks the archived offset and byte spans against the literal paths and build IDs and recomputes which loaded ranges contain the differences. GNU `readelf` independently agrees with the direct ELF parser on section and load extents. This establishes path sensitivity and byte placement for this fixture. The single ABI observation, fixed layout and unchanged executable sections do not prove equivalence under all inputs or runtime conditions. Mapped file extents do not give direct process memory readback. The compiler and linker versions, sysroot, host and synthetic package remain part of the scope.

## Criterion and next test

| Criterion | Evidence and observation | Remaining test |
| --- | --- | --- |
| c2 · Compare action inputs and native results with a clean build | Ordinary fresh-catalog pairs and the detached one-input controls independently establish that absolute source path can affect exact unoptimized shared bytes for this package. Both remapped controls agree. | Test additional package and runtime profiles. A maintained remote result admission route must also check the exact source and path context, tool and resolved dependencies, action encoding and authorization before retaining any result. |

This result qualifies build-action identity. It establishes neither a remapping default nor the validity of remote artifact admission. The criterion and the existing verification and publication gates stay open for their separately named requirements.

## Reproduction

Use CPython 3.12.14, Rust 1.85.1, GNU `readelf` and `ld` 2.44, GCC 14.2.0, and the pinned server, Boogie and Z3 binaries from the ordinary delivery experiment. The [runner](UNOPTIMIZED-SHARED-ELF-01/run.py) checks upstream source and tool hashes from the recorded inputs. The [raw seed 37](UNOPTIMIZED-SHARED-ELF-01/seed-37.json) and [raw seed 91](UNOPTIMIZED-SHARED-ELF-01/seed-91.json) retain generated source, ELF, header and snapshot identities, full compiler argument vectors, and every changed byte span. The archived [generated Rust](UNOPTIMIZED-SHARED-ELF-01/generated.rs) is the exact common compiler input. The [audit receipt](UNOPTIMIZED-SHARED-ELF-01/evidence.json) reproduced byte for byte under both Python hash seeds against the same raw records. New temporary paths can change the exact unoptimized hashes and the count of changed bytes in ordinary pairs. The table reports the archived observations. Direct replay is independent of package publication once the generated source and compiler invocation are captured.

~~~sh
study=research/toolchain-and-collaboration/RT-11/UNOPTIMIZED-SHARED-ELF-01
out=$(mktemp -d)
tar -xzf "$study/subject.tar.gz" -C "$out"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --checkout "$PWD" \
    --subject "$out/subject" --source-out "$out/seed-$seed.rs" \
    --server "$LLMLANG_SERVER_RESEARCH" --boogie "$BOOGIE" --z3 "$Z3" \
    --rustc "$(command -v rustc)" --cc "$(command -v cc)" --ld "$(command -v ld)" \
    --readelf "$(command -v readelf)" > "$out/seed-$seed.json"
  cmp "$study/generated.rs" "$out/seed-$seed.rs"
done
python3 -B "$study/audit.py" "$out/seed-37.json" "$out/seed-91.json" "$study/generated.rs"
python3 -B "$study/audit.py" "$study/seed-37.json" "$study/seed-91.json" "$study/generated.rs" | cmp - "$study/evidence.json"
~~~

The diagram describes the measurement flow. The paired table and machine-readable byte spans retain the scope and exact counts without a supplemental chart. Hosted Mermaid rendering was not tested.
