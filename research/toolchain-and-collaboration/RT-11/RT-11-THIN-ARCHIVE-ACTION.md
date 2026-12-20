# RT-11 thin archive closure and ordinary native admission

- **Registry study** `build-action-authority/c2`
- **Experiment** [THIN-ARCHIVE-ACTION-01](THIN-ARCHIVE-ACTION-01/protocol.json)
- **Baseline** `af25f0f7136a99a19400e43dcc5e7dd8769111d4`
- **Evidence** Fresh GNU archive and linker observations, native ABI probes, official REAPI decoding and ordinary Toolchain admission observations.
- **Decision status** Research only.

## Question and scope

The [regular static archive comparison](RT-11-STATIC-ARCHIVE-ACTION-IDENTITY.md) shows how a changed embedded archive changes the ordinary native artifact. A GNU thin archive instead stores indexed references to member files. The container can stay byte-identical when a member body changes without changing the member's path or indexed symbols. This study asks which inputs must appear in a deterministic action description, whether an independent clean link agrees and whether the ordinary Toolchain supports this archive kind. It complements the [prior authorized Bazel cache study](RT-11-ACTION-BAZEL-CONSUMER.md), whose Action and Command were observed through an actual cache client but whose input-root bytes were absent from that service.

The [exact fixtures](THIN-ARCHIVE-ACTION-01) build an entry object with one unresolved symbol, a selected member defining that symbol and a second member with an unreferenced symbol. GNU ar reports both member paths. The fixed action runs `ld -r` with two trace flags, and a separate C executable links the resulting object and calls it across negative and nonnegative values. The runner observes scoped member opens through strace. It compares a preserved thin-archive build root with an independently compiled, newly indexed tree. For the three complete input directories it also rebuilds and links a regular archive from the same objects.

The candidate wire comparison serializes three versions of the same Command and Action using the [existing pinned official REAPI descriptor closure](../../research-management/RT-00/RT-00-REAPI-IMPORT-CLOSURE.md). The first Directory includes the entry object, container and tool profile. The full version also includes every named member found in the archive. The selected-member version keeps only the member the linker opened in this exact fixture and is treated as a comparison projection. An [independent decoder](THIN-ARCHIVE-ACTION-01/audit.py) checks every saved digest, directory node, file name and Command argument. No candidate is sent to a cache. The path to the tool and its executable digest identify the tested tool scope without claiming discovery of its complete runtime closure.

~~~mermaid
flowchart LR
    A["Exact entry and thin-archive container"] --> L["GNU ld follows selected external member"]
    M["Selected member bytes"] --> L
    U["Unused member changes"] --> D["Declared member set changes"]
    L --> O["Exact linked object and native probe"]
    A --> P["Container-only encoding"]
    M --> K["Expanded candidate encoding"]
    D --> K
    O --> C["Independent clean link comparison"]
~~~

The diagram separates physical reads from the declared input directory. Changing either declared member changes the full candidate request. Only the selected member changes this fixture's linked bytes.

## Results

The 324-byte thin container and the canonical Command are identical across the five cases. The warm and clean paths agree in every case. Their exact output is 1,504 bytes whenever the link succeeds.

| Member state | GNU thin output and behavior | Actual member open | Candidate input consequence |
| --- | --- | --- | --- |
| Both baseline members present | Baseline object and returns 17, 17, 11, 11, 11 | Selected succeeds | All encodings can be constructed |
| Selected member returns 29 on nonnegative inputs | Different exact object and returns 17, 17, 29, 29, 29 | Selected succeeds | Container-only key equals baseline. Both member-aware keys change |
| Unused member changes | Baseline object and baseline returns | Selected succeeds. No unused open observed | Full declared-member key changes. Selected projection stays equal |
| Selected member absent | Link refuses and produces no output | Selected fails to open | Full and selected input encodings unavailable |
| Unused member absent | Baseline object and baseline returns | Selected succeeds. No unused open observed | Declared full inventory unavailable. Selected projection stays equal |

The three regular archive alternatives link to byte-identical objects on the matched inputs. The regular linker trace opens the archive rather than opening a member path as a separate file. This identifies an observed physical dependency difference between the formats. An Action key computed over container bytes alone is identical in all five cases, despite one changed result and one refusal. The full candidate produces three distinct keys across complete inputs. The selected-member projection groups the baseline, changed unused object and missing unused object together. Its success here depends on holding linker selection, member table, entry object and tool scope fixed. A broader closure policy cannot assume an initially unused member stays unselected without checking the current link.

## Maintained Toolchain boundary

The [ordinary archive fixture](RT-11-STATIC-ARCHIVE-ACTION-IDENTITY.md) authors and publishes the same exact C foreign declaration and LLMLang consumer with both member files present next to the provisioned thin archive. The unchanged Toolchain returns `BuildFailed` with `C import requires a regular static archive`. [The maintained staging check](../../../draft/src/server/c_abi.rs) validates archive format before it accepts the staged C import. Replacing the thin archive with each independently built regular archive produces successful ordinary builds and the exact native returns [17, 11, 11] and [17, 29, 29]. Their delivered library digests differ. The Toolchain preview records `ASSUMPTIONS_RECORDED` for the foreign behavior and each result remains marked `unchecked`.

The experiment makes the dependency scope required by a hypothetical thin-archive action concrete and records why normal LLMLang cannot currently publish that action. The [Stage 3 criterion](../../research-management/registry/stage-3.json) stays open for complete ordinary executable closure and maintained remote admission with independently authorized builders. No product support for thin archives, general link determinism or remote trust policy follows.

## Reproduction

Run the [fixture](THIN-ARCHIVE-ACTION-01/run.py) on Linux x86-64 with CPython 3.12.14, GCC 14.2.0, GNU binutils 2.44 and strace. Use the exact server and Rust/Z3/Boogie/.NET setup from the regular archive replay. The locally available archive set and Protobuf 6.33.4 must match the existing descriptor runner. The [complete receipt](THIN-ARCHIVE-ACTION-01/receipt.json) contains actual linker observations and exact candidate wire bytes. Hash seeds 37 and 91 give identical complete receipts and [independently decoded summaries](THIN-ARCHIVE-ACTION-01/summary.json). The separate `*-snapshots.json` files retain the concrete local publications. No new timing, network acquisition or hosted diagram rendering was performed.

~~~sh
study=research/toolchain-and-collaboration/RT-11/THIN-ARCHIVE-ACTION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --checkout "$PWD" --server "$LLMLANG_SERVER_RESEARCH"     --archives "$REAPI_ARCHIVES" --identities "$out/$seed-snapshots.json" > "$out/$seed.json" || exit 1
  cmp "$study/receipt.json" "$out/$seed.json" || exit 1
  python3 -B "$study/audit.py" "$out/$seed.json" --checkout "$PWD" --archives "$REAPI_ARCHIVES" > "$out/$seed-summary.json" || exit 1
  cmp "$study/summary.json" "$out/$seed-summary.json" || exit 1
done
~~~
