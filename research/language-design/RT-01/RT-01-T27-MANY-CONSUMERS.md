# RT-01 T27 many consumers

[T27](../../../agent-test-tasks/examples/T27-many-consumers.md) tests selective migration with consumers whose names do not identify their role. It extends the [T26 adapter](RT-01-T26-TRANSITIVE-REBATE.md) with separate legacy and current operations. The frozen [public fixture manifest](T27-MANY-CONSUMERS-01/manifest.json) assigns 36 packages to three roles with six rebate and six net queries in each role.

The superseding provider exposes the legacy and current positive-gross operations in one package version. The adapter handles zero locally on both routes. Live consumers use the current operation, with a 150-cent ordinary offer at gross of at least 1,500. Historical consumers use the legacy 100-cent offer at gross of at least 1,000. The member rule stays the same. Independent consumers retain the same previously published package and supplier, which returns zero rebate. The role gate compares each consumer's exact call implementation and required contract and the expected version. It also checks the unchanged independent snapshot.

```mermaid
flowchart TD
    M["Frozen manifest assigns 36 query roles"] --> L["12 live queries"]
    M --> H["12 historical queries"]
    M --> I["12 independent queries"]
    L --> C["Adapter current operation"]
    H --> A["Adapter legacy operation"]
    C --> P["One supplied pricing edition with both operations"]
    A --> P
    I --> S["Original independent zero supplier"]
```

The diagram shows the accepted migration graph. An old and a new root family can be tested in the incremental catalog, and each graph imports into an isolated clean catalog. Within each graph, its adapter selects one provider version. A six-consumer grouped probe builds a native entry for each logical query slot. The proof report counts distinct exact implementation and required-contract pairs, which can be shared across packages with equivalent semantic identities. All six package dependencies still have to appear in each probe manifest.

## Findings

The Toolchain verifies all 36 prior and candidate query paths, including the unchanged independent set. The 12 live consumers change call identities, premises and result streams. All 12 historical consumers keep the original function, contract and call identities and return exactly the original stream, while their manifests select the upgraded adapter version. Independent packages retain both their original snapshots and queried results. In the grouped production previews, six package dependencies give two to four distinct exact call pairs in the old graph and three to five in the upgraded graph. These comparisons concern exact inputs to proof applicability. The fixture makes no cache timing or solver reuse claim.

The native tests check both membership flags for all 40,001 gross values at each of 36 entries. This yields 2,880,072 observations per configuration and 23,040,576 overall across two editions, two optimization settings and clean versus incremental catalogs. Every entry matches its independently computed role result. The archive has six distinct streams because the two query kinds combine with three policies, and the receipt maps every package and edition to its exact stream digest.

| Control | Result |
| --- | --- |
| Leave one historical consumer on the old adapter version | The graph gate detects the missed update even though all query values and the relevant implementation and contract identities are the same. |
| Switch one live and one historical binding | Each real Toolchain candidate returns `REJECTED` and `VerificationFailed`. The manifest role gate attributes both swapped routes even though the supplier set is unchanged. |
| Propose a version edit to an independent package | The staged graph gate rejects the changed identity in the synthetic metadata control. |

At gross 1,212, a nonmember's live net is 1,212 and the historical net is 1,112. A member's rebate is 101 on both routes. At gross 1,500, the live, historical and independent nonmember rebates are 150, 100 and zero. This fixture preserves each valid graph as immutable published packages. External deployment activation, broader proof-cache applicability and sealed trials remain open.

## Reproduction

Use Linux x86-64, Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5, Z3 4.13.3-1, .NET 8.0.419, Rust 1.85.1 and CPython 3.12.14. Configure the research server and solver environment as in [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T27-MANY-CONSUMERS-01/run.py) records source identities, production bindings and control dispositions in the [receipt](T27-MANY-CONSUMERS-01/evidence.json).

```sh
fixture=research/language-design/RT-01/T27-MANY-CONSUMERS-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

Each [distinct gzip stream](T27-MANY-CONSUMERS-01/generated/) stores signed big-endian 64-bit values by ascending gross and then Boolean membership, with false before true. The table lists exact scoped controls. Mermaid source was checked against the production call edges. Hosted rendering was not tested.
