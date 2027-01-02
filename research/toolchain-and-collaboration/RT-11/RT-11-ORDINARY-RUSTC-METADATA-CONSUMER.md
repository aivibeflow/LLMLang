# Downstream Rust consumers of unequal incremental archives

**Study** `compiler-invalidation/c2` · **Experiment** `ORDINARY-RUSTC-METADATA-CONSUMER-01` · **Ordinary source baseline** `489f4f227125481d5ae194185a82c8ef04a6b109` · **Status** Partial · **Decision** No artifact admission policy adopted.

## Question and result

The [ordinary incremental build replay](RT-11-ORDINARY-RUSTC-INCREMENTAL.md) reused three of four backend objects after editing a consumed dependency contract. First-edited warm and empty-cache v2 builds produced equal native object members and different `lib.rmeta` members. This follow-up asks whether stock rustc observes the difference as a mismatch across direct type checking, executable construction and transitive dependency loading. Both exact v2 archives produce identical outputs within each tested route. The v1 archive is distinguished by both direct name resolution and transitive dependency lookup. The changed byte serialization remains open. [Preregistration](ORDINARY-RUSTC-METADATA-CONSUMER-01/scope.md)

| Original criterion | Result and independent checks | Remaining work |
| --- | --- | --- |
| `c2` · Exercise compiler reuse after an edit to a consumed dependency contract. Compare artifacts, invalidated actions and cost with a fresh build and explain every false hit or avoidable miss. | This follow-up addresses the original artifact discrepancy. Same-version direct and transitive outputs agree across the exact v2 input archives. Three changed-revision controls refuse. The Rust locator header decodes to the same crate hash for both v2 archives, and a distinct v1 crate hash. [Replay](ORDINARY-RUSTC-METADATA-CONSUMER-01/replay.json) · [independent comparator](ORDINARY-RUSTC-METADATA-CONSUMER-01/summarize.py) | Resolve the changed serialized metadata tables by independently checking the remaining consumed fields, or find exact fresh archive reproduction while retaining real partial computation. The byte mismatch still falsifies exact whole-archive equality. |

## Method

Re-run the exact prior ordinary Toolchain builds and copy the complete server outputs while still present. Verify all five ordinary routes' full-archive and per-member identities, emitted Rust input digest and previous probe identity against the original seed-37 ledger. The two v2 copies and v1 prime are inputs to the downstream consumer. The repeated authoring uses new publication snapshots and corresponding proof contexts. The replay checks the same consumed Contract, implementation hashes, provider rules and obligation structure. Both prior and re-authored publication IDs are recorded. The archive comparison is against byte-identical copies of the earlier outputs even though the publication IDs differ.

Build the same downstream sources at a fixed logical path with stock Rust 1.85.1 and the full archive supplied as `--extern` or discovered indirectly via `-L dependency`. The two real exported operations construct the owner and update its projected base. The generic caller accepts `Fn` items for construction, mutation and state observation. Its type checking resolves the inferred owner and the `i64` tuple made from nested fields. It creates two owners, updates the first and independently checks that the second kept its original state, then updates the second. The downstream executable must output all five tuples. The metadata-only route checks export and type resolution without producing an executable. The transitive test declares only its bridge as a direct dependency and lets stock rustc load the selected exact provider archive through the directory search. [Runner and consumer source](ORDINARY-RUSTC-METADATA-CONSUMER-01/check.py)

~~~mermaid
flowchart LR
    W["Warm V2 full archive"] --> D["Direct type check and executable"]
    F["Empty-cache V2 full archive"] --> D
    W --> A["Compile warm bridge"]
    F --> C["Compile clean bridge"]
    A --> T["Four bridge/provider combinations<br/>load provider transitively"]
    C --> T
    X["V1 full archive"] --> N["V2 direct symbols and V2 bridges<br/>revision refusal controls"]
~~~

Both bridges are compiled against their own v2 archive first. Each is then used with both v2 providers. The independent v1 control also checks that the compile path accepts the matching old API.

## Observations

| Consumer case | Successful cases | Exact output |
| --- | ---: | --- |
| V2 direct metadata-only compile | 2 | Same 4,145-byte downstream metadata file |
| V2 direct link and run | 2 | Same 3,981,064-byte executable |
| V2 bridge compile | 2 | Same 29,024-byte Rust archive |
| V2 transitive bridge/provider link and run | 4 | Same 3,980,632-byte executable |
| V1 symbols loaded from v1 | 1 | Accepted metadata-only compile |

The six executed v2 binaries return five triples in this order. Both initial states are `(0,0,7)`. The first updated owner yields `(1,2,7)`, while the still-unmodified second owner yields `(0,0,7)`. The second then updates to `(1,2,7)`. Using v2 symbols with v1 produces `E0432` for unresolved imports. Either v2 bridge with v1 produces `E0460` for the different dependency version. All three refusals leave no compiled output. The independently re-authored [first replay](ORDINARY-RUSTC-METADATA-CONSUMER-01/preliminary.json) and [final replay](ORDINARY-RUSTC-METADATA-CONSUMER-01/replay.json) match the complete consumer case matrix. [Derived identities and counts](ORDINARY-RUSTC-METADATA-CONSUMER-01/summary.json)

| Exact provider | `.rmeta` bytes | Root position relative to section start | Strict Version Hash |
| --- | ---: | ---: | --- |
| V1 prime | 407,597 | 407,144 | `4365dd2b7c31b7e79b155d8bf389816e` |
| V2 warm | 409,391 | 408,937 | `dce8720a984d12fdebb2ac0faa908989` |
| V2 empty-cache | 407,599 | 407,146 | `dce8720a984d12fdebb2ac0faa908989` |

A small independent decoder selects the exact ELF metadata payload and uses the pinned Rust decoder's format-9 stamp, root offset and version string encoding. The crate header decodes to the same compiler, target `x86_64-unknown-linux-gnu`, crate name `llmlang_native` and non-macro setting. The official loader checks target and expected crate hash. This explains how the tested transitive consumer can select either v2 archive and refuse v1 despite the differing v2 payloads. The v2 root position differs by 1,791 bytes and the metadata payload differs by 1,792 bytes. The remaining root entries and tables were left uninterpreted. Equal crate hashes and observed consumer outputs do not establish exact archive identity or equivalence for all consumers. [Pinned upstream source and hashes](ORDINARY-RUSTC-METADATA-CONSUMER-01/upstream.json) · [bounded decoder](ORDINARY-RUSTC-METADATA-CONSUMER-01/header.py)

## Reproduction and limits

Use a checkout at the ordinary source baseline, the exact prior server binary selected by `LLMLANG_SERVER_RESEARCH`, and the exact Rust binary selected by `RUSTC_RESEARCH`. Run the new runner from any checkout containing this report and the prior replay. It reads executable inputs from the named baseline checkout. GNU `ar`, `nm` and `readelf` from the prior Linux x86-64 experiment select and inspect exact outputs.

```sh
study=research/toolchain-and-collaboration/RT-11/ORDINARY-RUSTC-METADATA-CONSUMER-01
baseline=$(mktemp -d)/baseline
git worktree add --detach "$baseline" 489f4f227125481d5ae194185a82c8ef04a6b109
lab=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$study/check.py" --checkout "$baseline" \
  --server "$LLMLANG_SERVER_RESEARCH" --rustc "$RUSTC_RESEARCH" > "$lab/replay.json"
python3 -B "$study/summarize.py" "$lab/replay.json" > "$lab/summary.json"
cmp "$lab/summary.json" "$study/summary.json"
```

The output matrices are reproducible. Publication IDs and proof context identities are fresh on re-authoring. The comparison covers one ordinary provider/caller fixture, two real exports and one stock Rust and LLVM toolchain. It supplies downstream evidence for the exact previously differing pair. It says nothing about general compatibility of other metadata histories, debug metadata or third-party libraries. [PLAN §3.2](../../../PLAN.md#32-incremental-analysis-and-invalidation) · [ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md)
