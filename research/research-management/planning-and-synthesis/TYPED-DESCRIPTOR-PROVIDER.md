# Descriptor transfer through an ordinary LLMLang owner

- **Registry study** `synthesis-vector-compatibility/c2`
- **Experiment** TYPED-DESCRIPTOR-PROVIDER-01
- **Baseline** `4139b8bb9990b3cca1e070e4db15549f38045236`
- **Evidence** Ordinary local authoring and native builds, exact C ABI imports, fresh inherited descriptor observations and independent state interpretation.
- **Decision status** Research only. [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md) and [ADR-076](../../../draft/adr/076-target-profile-capability-bitset.md) retain their original scope.

## Question and experiment

The [descriptor replacement comparison](DESCRIPTOR-RENUMBER-INTERACTIONS.md) used C and WASI routes. This follow-up asks whether a maintained LLMLang authoring and native build route can preserve the same descriptor semantics while using a noncopyable owned record. It also tests whether different exact provider bindings can share complete evidence when their ordinary operations return different statuses.

The [preregistered protocol](TYPED-DESCRIPTOR-PROVIDER-01/protocol.json) uses the existing C event workload, all three source payloads, the original destination payload, the five transfer request shapes and the exact Linux process observation format. One normal authoring route binds an imported wrapper for POSIX `dup2`. The other binds a wrapper for Linux `dup3` with zero flags. The two published packages use the same [LLMLang caller bodies](TYPED-DESCRIPTOR-PROVIDER-01/bodies.json). The selected duplicate imports have different exact implementation identities. Both bind the same close and attribution-counter imports. The experiment asks what the actual Toolchain publishes and executes at O0 and O3 on one Linux x86-64 host.

The LLMLang transfer first calls the exact duplicate provider. On successful replacement of a distinct slot in move mode, it constructs a noncopyable source owner and moves it by value to its consuming operation. That operation clears the owner field before calling the exact foreign close. The record's automatic cleanup only has an effect on a still-armed owner. Duplicate, same-slot and refused transfers leave the source with the caller. The physical source lives in a file-description table outside the LLMLang type system. The [C provider](TYPED-DESCRIPTOR-PROVIDER-01/provider.c) records duplicate and close calls while the unchanged workload checks post-transfer availability, ordered reads, close statuses and final slot absence. The independent parent reads positions through the original aliases and checks that both file contents are unchanged.

```mermaid
flowchart LR
    H["Pinned C workload and inherited slots"] --> L["Ordinary LLMLang transfer export"]
    L --> D["Selected exact duplicate provider"]
    D -->|Successful distinct move| T["Create noncopyable source owner"]
    T --> C["Move owner to consuming function"]
    C --> F["Disarm owner and close old slot"]
    D -->|Duplicate, self or refusal| R["Source stays with caller"]
    F --> O["Ordered slot, read and count observations"]
    R --> O
```

The diagram separates the actual duplicate operation from closing the source slot. Construction follows successful duplication in this finite fixture. Both provider calls are observed on the tested successful move route. Atomic replacement-and-consumption would need a different contract and interleaving experiment.

## Results

Each build executes 15 coordinates for duplicate and 15 for move. Four builds produce 120 fresh isolated processes per replay. The independent state model predicts raw errno, ordered trace, parent offsets, both file contents and the two provider counters for every process. It derives expected observations from file contents and descriptor aliases. The [summary](TYPED-DESCRIPTOR-PROVIDER-01/summary.json) records exact outcomes, and the [compressed raw traces](TYPED-DESCRIPTOR-PROVIDER-01/observations.json.gz) preserve the full observations and selected import identities.

| Exact native provider | Oracle matches | Matches archived Linux trace | Matches archived WASI move only | Typed source close calls |
| --- | ---: | ---: | ---: | ---: |
| `dup2` | 60/60 | 60/60 | 24/30 | 12 |
| `dup3`, flags 0 | 60/60 | 48/60 | 18/30 | 12 |

All 24 typed source closes occur after successful distinct moves with an initially live or vacant destination. No observed refusal, same-slot request or duplicate performs a typed source close. Every process makes exactly one duplicate-provider call. O0 and O3 agree on the full retained observations for each provider. Both Linux routes agree with the archived normalized WASI move for an initially live distinct destination. For a vacant destination the Linux routes succeed and consume the source slot, while the archived WASI route refuses and preserves it. For self transfers the `dup2` route succeeds as a no-op and the `dup3` route returns `EINVAL`. Each discrepancy with archived Linux is a transfer-status difference. The change leaves other events and positions intact for those same-slot cases.

An ordinary negative compile control attempts to consume the same noncopyable owner twice. Authoring stores that source at revision 1. Native build then returns `BuildFailed` identifying a moved value. The control never executes. The two exercised valid providers each report `ASSUMPTIONS_RECORDED` for the selected C imports and yield an `unchecked` native build. Native trace and exact caller/provider composition therefore have more evidence here than a discharging proof of the imported effect. Fresh snapshot IDs and the linked C runner digests differ across the two roots. The selected implementation and canonical source remain stable, and the shared library digest agrees across runs for each provider and optimization.

## Compatibility and decision boundary

This result advances the previously missing ordinary source-to-artifact binding on one target. It supports the C2 ownership and ordered effect combination from the [normalized vectors](../RESEARCH-OPTION-MATRIX-01.md#4-integrated-candidate-vectors), with an exact hosted provider dependency. DEP-004 and DEP-016 gain an observed type-and-effect boundary. DEP-019 and DEP-024 retain the exact native target premise. DEP-039 gains an observable same-slot status distinction even when the preserved source and destination bytes agree. A move whose contract includes self transfers cannot freely substitute `dup3` for `dup2`. A distinct-live move contract can reuse the normalized lifecycle observation across the tested providers only within the serial premise and admissible inputs. [Dependency map](../RESEARCH-DEPENDENCY-MAP.md)

The [criterion](../registry/synthesis.json) remains open. Typed WASI publication, an exact checked contract for imported kernel effects, concurrent and atomic descriptor transfer, the other full language candidates and deployment authority remain unmeasured. A maintained typed WASI provider with distinct-live and vacant-target contracts is the next cross-target discriminator. Its evidence would need exact guest and host lifecycle observations and a separately checked account of the status and outstanding owner under every admitted branch.

## Reproduction

The [runner](TYPED-DESCRIPTOR-PROVIDER-01/run.py) pins the exact server and helper sources and reuses the earlier workload bytes. Use the prepared Toolchain from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, CPython 3.12.14, GCC 14.2.0, Rust 1.85.1 and the same Boogie 3.5.5, Z3 4.13.3 and .NET 8.0.419 setup as the [ordinary owner fixture](../../runtime-and-systems/RT-26/RT-26-MOVABLE-PIPE-CLEANUP.md). The native comparison uses no timings. The publication and artifact IDs from [seed 37](TYPED-DESCRIPTOR-PROVIDER-01/37-snapshots.json) and [seed 91](TYPED-DESCRIPTOR-PROVIDER-01/91-snapshots.json) remain separate. Observations and independent summaries match byte for byte. The diagram and links were checked in source. Hosted rendering was outside the replay.

```sh
study=research/research-management/planning-and-synthesis/TYPED-DESCRIPTOR-PROVIDER-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --checkout "$PWD" \
    --server "$LLMLANG_SERVER_RESEARCH" --snapshots "$out/$seed-snapshots.json" > "$out/$seed.json" || exit 1
  gzip -dc "$study/observations.json.gz" | cmp - "$out/$seed.json" || exit 1
  python3 -B "$study/audit.py" "$out/$seed.json" --checkout "$PWD" > "$out/$seed-summary.json" || exit 1
  cmp "$study/summary.json" "$out/$seed-summary.json" || exit 1
done
```
