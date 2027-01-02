# RT-35 provider policy replay through ordinary binding

- **Registry** `provider-selection-races/c2`
- **Experiment** PROVIDER-POLICY-ADAPTER-01
- **Baseline** `023b7f5d98db3771dc1b29123c0821b8d3703c42`
- **Server source** `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`
- **Evidence** Executable model-guided clients, ordinary local Toolchain and independently enumerated binding tables
- **Decision status** Exploratory. The accepted rules are [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) and [ADR-036](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md).

## Question and method

The [target-order experiment](RT-35-PROVIDER-TARGET-ORDER.md) compared candidate-only selection without an authoring action. The [independent review](../../research-management/RT-00/RT-00-Q3-FOUR-CLOSURE-REVIEW.md) required a measured consequence when an actual candidate reaches binding. The [author-directed experiment](RT-35-PROVIDER-AUTHORED-REBINDS.md) covered an explicit choice and the retained version conflict. This follow-up takes the implementation from the actual older discovery response and lets a research client compute the authoring request. The Toolchain still owns revision checks, exact-row compare-and-set and verified publication. Compare-and-set requires that the named draft revision and the named binding row match the request's expectations.

The [preregistered protocol](PROVIDER-POLICY-ADAPTER-01/protocol.json) fixes the cases, policies and disconfirming outcomes. One client records the published version 1 choice of 42 under the public lower bound 40. Another client edits the active branch to raise the bound and replace its fallback. The tie case adds a provider returning 43 on a Linux-only row. The old provider remains on the x86-64-only row. A separate case raises the bound above 42. Before any refreshed action, the first client tries a request staged against the older draft revision. In the retained case it then opens an isolated draft from version 1 and publishes under a distinct new label using the exact candidate returned by the original discovery.

For an active decision, the exhaustive policy uses a unique compatible winner among all matching rows. The candidate-only policy checks only the presence, eligibility and scalar compatibility of the older observed implementation. The selected implementation, when present, is submitted through the ordinary authoring endpoint with the current revision and an absent expected exact row. The harness validates discovery using an independent enumeration of the stored SPG rows by exact, single-axis and fallback tiers. Published results are joined to their exact verified public-refinement obligations. This ensures that the public claim for each selected body belongs to the appropriate contract revision. The [raw summary verifier](PROVIDER-POLICY-ADAPTER-01/summarize.py) re-derives priorities by the number of matching explicit axes, checks all nine outcomes and checks the observed value in the incompatible control.

```mermaid
flowchart LR
    O["Retained discovery: 42 under bound 40"] --> E["Second client edits active contract and rows"]
    E --> S["Old active revision refused"]
    E --> A["Current policy enumerates all matching rows"]
    E --> C["Candidate-only client checks cached 42"]
    O --> R["New retained version under bound 40"]
    A --> D["Tie held"]
    C --> W["Tie: client submits cached 42 as an exact row"]
    W --> P["Checked publication under active bound 42"]
    R --> Q["Checked publication under retained bound 40"]
```

The diagram follows the tie case. The older response supplies 42 in both research routes. The two publications differ in which public contract authorizes the binding. The active exhaustive decision preserves the pre-existing tie by sending no binding request.

## Results

| Active table after edit | Active exhaustive client | Retained snapshot client | Candidate-only client |
| --- | --- | --- | --- |
| Unique provider 42, bound 42 | Publishes exact 42 under 42 | Publishes exact 42 under 40 | Publishes exact 42 under 42 |
| Equal-priority providers 42 and 43, bound 42 | Holds on ambiguity | Publishes exact 42 under 40 | Publishes exact 42 under 42 |
| Unique provider 42, bound 43 | Holds on incompatibility | Publishes exact 42 under 40 | Holds on incompatibility |

Across the nine cases, six new checked publications and three holds matched the independent portable-table oracle. All nine stale active authoring requests returned `StaleRevision` and left the refreshed table intact. The original immutable snapshot was reread after every cell. The separate ordinary negative control deliberately submitted the incompatible old provider after the client held its automatic choice. The normal binding staged in the disposable draft and checked publication returned `VerificationFailed` for the exact new public contract, with independent model and source outcomes both equal to 42. The draft stayed open at its staged revision. For the tie, ordinary discovery omitted a public winner until the research client created a legitimately more specific exact row. The published exact row is compatible and names the same implementation returned by the original discovery.

One cost of the candidate-only strategy is the loss of information about competing equal-priority rows. Checked publication can confirm refinement of a newly authored exact row even when the existing active table did not have a unique choice. Exhaustive rereading can detect the original tie and hold. Retaining a version instead tests compatibility with its own older public contract. These are different authoring consequences under the same normal publication checks. Numerical timing and broad workload costs were outside the preregistered comparison.

## Maintained boundary and remaining criterion

The [pinned source dispatcher](../../../draft/src/server/lib.rs) exposes discovery, authoring and checked publication separately. The [discovery handler](../../../draft/src/server/parameter_discovery.rs) scopes its read to a snapshot or an exact workspace revision. The [binding operation](../../../draft/src/server/changes.rs) takes an explicit interface, implementation, target and row expectation. The live local MCP tool listing and schemas corroborate these separate operations. The candidate-only implementation is a research adapter which chooses what to submit using that existing authoring surface.

This answers the bounded research question about the candidate's externally visible binding effect. The [registry criterion](../../research-management/registry/stage-6.json) stays open for a maintained automatic policy endpoint. A later replay would run the same compatible tie and incompatible controls against that endpoint, checking its actual policy inputs, exact authoring action or refusal and immutable historical snapshots. The tested scope is one host target, one scalar interface, two clients on one daemon and deliberately serialized interleaved requests. Distributed index visibility, arbitrary schedules, other target builds and production automatic behavior remain unmeasured.

## Reproduction

Use CPython 3.12.14 on Linux x86-64, the exact pinned daemon and the Boogie 3.5.5, Z3 4.13.3 and .NET 8.0.419 setup described in the [original native replay](RT-35-PROVIDER-REVISION-BINDING.md#experiments-and-method). The [runner](PROVIDER-POLICY-ADAPTER-01/check.py) validates the daemon SHA-256, the source and helper pins and records the verifier hashes. [Evidence](PROVIDER-POLICY-ADAPTER-01/evidence.json) was byte-identical across hash seeds 37 and 91. Both runs preserve their [first](PROVIDER-POLICY-ADAPTER-01/37-snapshots.json) and [second](PROVIDER-POLICY-ADAPTER-01/91-snapshots.json) exact snapshot IDs. The report's criterion and integration boundaries were checked against the pinned source. The Mermaid flow is supported by the recorded edges, and hosted rendering was outside this replay.

```sh
study=research/semantic-representation/RT-35/PROVIDER-POLICY-ADAPTER-01
scratch=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$scratch" \
    --snapshots "$scratch/$seed-snapshots.json" > "$scratch/$seed.json" || exit 1
  cmp "$study/evidence.json" "$scratch/$seed.json" || exit 1
done
python3 -B "$study/summarize.py"
```
