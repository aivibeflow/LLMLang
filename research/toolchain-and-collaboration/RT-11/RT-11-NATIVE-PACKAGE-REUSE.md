# RT-11 — Full native builds and exact local package reuse

[PLAN §3.4](../../../PLAN.md#34-quantify-compilation-speedup) compares cleaning and reusing artifacts under matched inputs. The existing [shipped edit study](RT-11-SHIPPED-EDIT-REPLAY.md) primed the real catalog but each unchanged or edited native action still recompiled. This experiment adds a local research cache around the existing build request. It tests matches and conservative misses for the complete package action, and measures how much native work remains when the edit changes that action.

The pinned application writes a greeting through the Linux syscall provider. The cases request an unchanged snapshot, a replacement greeting body, and a replacement syscalls snapshot with one unused constant. The cache entry's exact key includes application snapshot, resolved builtin and syscalls snapshots in their declared roles, native target, optimization and executable kind, plus the pinned server, compiler, wrapper and fixture execution profile. On a key match the adapter reads and checks the retained executable bytes. The native result is observable in both arms with a full output oracle. The cache is an isolated local prototype with no cross-process admission, proof verdict or mutable provider lookup.

```mermaid
flowchart LR
    A["Primed exact application and closure"] --> P["Retain executable and expected digest"]
    C["Requested application snapshot and resolved closure"] --> K["Match typed action fields"]
    P --> K
    K --> |"Exact hit and intact bytes"| H["Use local retained executable"]
    K --> |"Miss or corrupt bytes"| F["Run the normal Toolchain build"]
    C --> B["Matched full-build arm"]
    B --> F
    H --> O["Check completed write and full-device failure"]
    F --> O
```

Run order is randomized within each pair and case order is also seeded. Each case and repeat has a new catalog primed by one successful build. Editing, verifying, committing, priming, and running the process oracle are outside the elapsed build-route boundary. The full route always invokes the build. The incremental route verifies the local exact key and bytes before deciding whether to invoke it. Linux page cache stays active. The shared research host runs other processes, including an upstream proof build; CPU affinity is 0 and 1 for both arms. The waits and process work within the Toolchain route stay in the timings.

| Case | Full build median | Incremental route median | Median paired full/incremental and range | Native compiler events per pair |
| --- | ---: | ---: | ---: | ---: |
| Same exact snapshot | 1,038.99 ms | 0.044 ms | 21,478× [14,976, 36,369] | 3 / 0 |
| Greeting body edit | 1,086.00 ms | 1,061.88 ms | 1.05× [0.90, 1.20] | 3 / 3 |
| Unused provider constant | 1,102.56 ms | 1,136.41 ms | 0.97× [0.71, 1.64] | 3 / 3 |

![Repeated native build and local cache measurements](NATIVE-PACKAGE-REUSE-01/timings.svg)

Each line joins the full and incremental observations for one of seven shared-host pairs per case. The panels use independent logarithmic millisecond scales. The unchanged measurement is an in-process lookup and byte check of a warmed fixture against an MCP request and rebuild. Its ratio applies to these exact boundaries. It does not estimate a remote cache or the full authoring workflow. The measured direct compiler share of full elapsed time is 17.0–18.7% at the per-case median. Other wall time includes request, lowering, assembly/link and other work measured at different boundaries in the [native pipeline comparison](RT-11-NATIVE-REBUILD-REPLAY.md). Three recorded compiler events per full action independently corroborate the measured difference in work.

All 42 route artifacts agree with the applicable greeting, successful exit and `/dev/full` exit 1. The byte validity check refuses the deliberately altered retained executable in every pair. Target, optimization, provider role order and renderer-policy changes produce distinct keys. Only the unchanged action receives hits. The unused provider edit preserves the observed result and still causes a conservative miss. Safe projection past that miss would need evidence that the changed provider member cannot change the native action or its assumptions. A hash of just the application body would not explain either resolved provider change. The miss costs show no measured improvement for either edited case and their timing ranges cross one.

The result supports an exact package-level reuse perimeter where the entire declared closure and tool environment stay pinned. It does not establish complete general input discovery, byte-reproducible independent builds, dependency-sensitive compilation within one changed package, remote trust or distributed sharing. Keep reuse for changed actions deferred until equivalence is established for the relevant declared observations.

## Reproduce

Use the locked server at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, .NET 8.0.419, Boogie 3.5.5, Z3 4.13.3-1, CPython 3.12.14, Linux 6.18.64 x86-64 and Matplotlib 3.10.8. Use the pinned syscall and app archives from the runner's baseline. The [runner](NATIVE-PACKAGE-REUSE-01/run.py), [samples](NATIVE-PACKAGE-REUSE-01/evidence.json) and [plot](NATIVE-PACKAGE-REUSE-01/chart.py) retain exact identity, compiler events, measurements and outcomes. Fresh timing and artifact digests can differ. The SVG regenerated byte for byte and parsed as XML. Mermaid source was inspected against the two measured routes and cache policy. Hosted rendering remains unverified.

```sh
fixture=research/toolchain-and-collaboration/RT-11/NATIVE-PACKAGE-REUSE-01
PYTHONHASHSEED=37 taskset -c 0,1 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > reuse.json
python3 -B "$fixture/chart.py" "$fixture/evidence.json" reuse.svg
cmp "$fixture/timings.svg" reuse.svg
```
