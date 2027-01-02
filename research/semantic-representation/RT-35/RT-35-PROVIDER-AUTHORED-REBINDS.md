# RT-35 ordinary retained and explicitly authored provider rebinds

- **Registry study ID** `provider-selection-races`
- **Research item** RT-35 / PLAN §6.4 / `c2` / `PROVIDER-AUTHORED-REBINDS-01`
- **Status** Completed for retained-version and explicitly authored paths. Automatic candidate-only binding remains open.
- **Outcome** Scoped refusals and checked publications observed
- **Decision status** Existing [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) and [ADR-036](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md)
- **Baseline** `1f80e0fbeb075862c82a6f887099b363ade56b95` with server source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`
- **Evidence type** Executable and finite exhaustive comparison
- **Updated** 2026-12-20
- **Normative boundary** Exploratory evidence for ordinary authoring

## Problem and hypotheses

The [earlier revision study](RT-35-PROVIDER-REVISION-BINDING.md) demonstrates stale, ambiguous and incompatible active outcomes, and the [two-order study](RT-35-PROVIDER-TARGET-ORDER.md) checks retained queries and compares a candidate-only model with current resolution. The [registry criterion](../../research-management/registry/stage-6.json) requires binding outcomes under each policy. This study tests whether an ordinary author can rebind a retained version safely, and whether an old compatible candidate can inform an explicit binding after exhaustive resolution finds a tie.

A retained rebind should require a new version, preserving the old snapshot and the competing active publication. An advisory candidate should leave the active tie visible. A deliberate choice of implementation should take effect only when an authorized ordinary authoring client names the target row, satisfies both compare-and-set checks and passes checked publication. The [protocol](PROVIDER-AUTHORED-REBINDS-01/protocol.json) records the schedule, exact source literals and falsifiers before the replay.

## Completion criteria and evidence

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work and next test |
| --- | --- | --- | --- | --- |
| retained · Rebind in a new draft based on the old immutable snapshot after v2 publishes. | Changed contents under v1 must refuse. The same compatible edit under an unused version must publish and leave v1/v2 observations intact. | `Conflict` on v1 reuse. `retained-3` publishes 44 with the v1 public bound of 40. Retained v1 still resolves to 42. | [Receipt](PROVIDER-AUTHORED-REBINDS-01/evidence.json). The row oracle rereads both prior versions and joins persisted refinement and run records. | Broader target schedules and external publication authority are outside this fixture. |
| advisory · Recheck the old provider in the active catalog and explicitly bind an exact target row after a tie. | The old row still refines the active contract. Exhaustive resolution has two top rows. A stale draft revision or wrong expected exact row must refuse. | 42 and 43 tie. Both controls refuse. The explicit Linux x86-64 row selects 42 in `active-3` and publishes with the v2 bound of 42. | [Receipt](PROVIDER-AUTHORED-REBINDS-01/evidence.json). The active row set and source constants give an independent reference. | The choice is a predeclared author instruction in the fixture. There is no participant evidence on how authors choose. |
| automatic · Establish the availability of an ordinary candidate-only bind. | An ordinary production operation that automatically writes from a candidate-only refresh would require a separate replay. | The pinned discovery operation returns matches. The ordinary authoring operation requires explicitly submitted operations and separate checked publication. | [Pinned source and execution route](#experiments-and-method). The older comparison still models what candidate-only automatic selection would do. | Production candidate-only automatic binding remains unexecuted. Keep c2 open for that alternative. |

## Prior art and alternatives

[ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) preserves exact published identities and requires separate refinement when rebinding. [ADR-036](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md) orders exact target pairs before partially constrained rows and universal fallbacks. The [earlier experiment](RT-35-PROVIDER-REVISION-BINDING.md) supplies the native `AmbiguousBinding` and incompatible `VerificationFailed` cases. The present replay adds two authoring consequences. A separately versioned publication based on old requirements preserves that published contract lineage. Explicitly adding an exact target row to a draft based on the current version resolves the current tie while keeping its tightened contract.

## Formal model and assumptions

The target is Linux x86-64. Each row has an architecture and OS selector. The empty selector matches all values in its column. The independent oracle filters on both axes and ranks matching rows by the number of explicit selectors. Two maximal rows mean no selected public result. The fixture parses each matching provider's constant body from the inspected graph and compares it with the authored public lower bound. The server independently admits publication using its existing contract verifier. Here, compare-and-set means both the draft revision and the current implementation at the named row must equal the caller's expectations. Expected absence applies to the exact row, even when other matching rows exist.

```mermaid
flowchart LR
    A["v1 · bound 40, selects 42"] --> B["v2 · bound 42, tie 42 and 43"]
    A --> C["Retained draft · change architecture row to 44"]
    C --> D["Publish as v1 · version conflict"]
    C --> E["Publish retained-3 · selects 44 under bound 40"]
    B --> F["Advisory 42 still qualifies · tie remains"]
    F --> G["Author names 42 for exact Linux x86-64 row"]
    G --> H["Stale revision or wrong expected row · refusal"]
    G --> I["Fresh revision and absent expected row · active-3"]
```

The two branches use separate workspaces. `retained-3` inherits the v1 public contract, and `active-3` inherits the v2 public contract. The exact row in `active-3` wins under ordinary target priority. The two earlier partial rows still exist.

## Experiments and method

- **Fixture:** [Preregistered inputs and explicit author choice](PROVIDER-AUTHORED-REBINDS-01/protocol.json) and [ordinary MCP checker](PROVIDER-AUTHORED-REBINDS-01/check.py). The candidate comparison never writes a row. The author choice names a fixture provider and expected row separately.
- **Tool versions:** CPython 3.12.14, Boogie 3.5.5.0, Z3 4.13.3 and .NET 8.0.419 on Linux x86-64. The runner records server and verifier hashes, checks the equality of the pinned server source paths and checks the exact previously published fixture helper.
- **Expected output:** Exit zero with three refusals, two newly checked publications and preserved v1 and v2 observations. The run also records the four exact published snapshot identities.

The pinned [`parameter_discovery.rs`](../../../draft/src/server/parameter_discovery.rs) checks the discovery scope and omits an ambiguous public match. [`changes.rs`](../../../draft/src/server/changes.rs) uses the explicitly submitted interface, implementation and target key, then compares the prior row with the expected implementation. [`lib.rs`](../../../draft/src/server/lib.rs) clones a retained snapshot when opening a draft and checks that its publication version does not already identify different contents. The package's persisted [`verification_runs.rs`](../../../draft/src/server/verification_runs.rs) projection records public-refinement obligations associated with the exact provider and public contract. Source review covers the pinned ordinary surface for this study.

Run from the checkout with the maintained MCP helpers and exact server artifact from the baseline. Set `BOOGIE`, `Z3`, `DOTNET_ROOT` and their runtime paths as in the [earlier replay](RT-35-PROVIDER-REVISION-BINDING.md#experiments-and-method).

```sh
study=research/semantic-representation/RT-35/PROVIDER-AUTHORED-REBINDS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$out" \
    --snapshot-identities "$out/$seed-ids.json" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

## Results and evidence classification

| Claim ID | Claim | Primary class | Scope and falsifier |
| --- | --- | --- | --- |
| R1 | Changing the old architecture row to 44 is a valid retained draft. Publishing it as v1 returns `Conflict` with `binding version already identifies another snapshot for this package`. The same row publishes under `retained-3`. | Ordinary execution and independent table comparison | Snapshot reads must preserve the v1 choice of 42 and the v2 tie. |
| R2 | The cached 42 still satisfies the live bound of 42. The Linux-only 43 ties with the architecture-only 42, so v2 has no public match. | Exhaustive finite comparison and discovery observation | A uniquely selected public result in v2 would falsify agreement. |
| R3 | The ordinary explicit authoring request is refused with `StaleRevision` at revision 0 and with `Conflict` at revision 1 when it incorrectly expects the exact row to hold 42. A revision-1 request expecting exact-row absence publishes `active-3` at revision 2. | Ordinary execution and independent table comparison | The oracle requires 42 at the exact target row and the v2 public contract. |
| R4 | The two new published versions contain persisted `VERIFIED` public-refinement records for their chosen implementations and respective contracts. | Published legacy Toolchain verdict and independent record join | The finite literal-body comparison checks this fixture separately. |

The exact refusal for the wrong row says that the expected implementation hash was present in the request and the actual row was absent. The same implementation remains present on the architecture-only row. Matching an implementation somewhere in the catalog cannot satisfy the exact-row precondition.

### Negative results, rejected options and UNKNOWN

Neither reusing the retained version label nor trying either incorrect active precondition advanced publication. The candidate-only reference would accept 42 from the tied v2 table. An ordinary automatic action using that rule was unavailable in the pinned source. This observation leaves that comparison open even though an author can deliberately introduce a different, exact target rule. The previously observed incompatible-provider control remains in its original report.

## Limitations and threats to validity

One Linux x86-64 target, one daemon, two local clients and a scalar operation are exercised. The choice is recorded in the fixture and supplied as an explicit request. No human-participant decision, uncontrolled concurrency, distributed index or automatic candidate binder was measured. The runner inspects published SPG and verifier records. Native execution stays in the earlier replay. The proof verdict here is from the pinned legacy Toolchain alongside a finite arithmetic reference for this fixture.

## Decision boundary and recommendation

Retained rebinding requires a separate version label. An old candidate that still satisfies the active contract can inform an explicit author choice, and current revision, target-row and publication checks each remain necessary. Evidence of an automatic ordinary route would require a schedule that captures its actual binding or refusal on the same ambiguous table. An unexpected success using an occupied version, stale revision or mismatched row would reverse the relevant finding.

## Draft impact and traceability

The replay extends [PLAN §6.4](../../../PLAN.md#64-implementation-discovery-selection-and-optimization). It proposes no change to the current ADRs. The [registry criterion](../../research-management/registry/stage-6.json) remains open because the candidate-only automatic policy still lacks a production action and an observed binding outcome.

## Reproduction and quality-gate review

The structured receipts for seeds 37 and 91 are byte-identical. The [first](PROVIDER-AUTHORED-REBINDS-01/37-ids.json) and [second](PROVIDER-AUTHORED-REBINDS-01/91-ids.json) run retain their individual snapshot identities. Q1 passes for preregistered bounds and source pins. Q2 passes for replayable ordinary requests and exact row and snapshot evidence. Q3 passes for the separate row oracle and published record join. Q4 passes for the three refusal controls and the unchanged snapshot reads. Q5 passes for keeping the automatic policy open. The pilot exposed version-specific assumptions in a reused oracle and a mismatch between diagnostic and persisted verification terminology. The final runner independently checks the two new version labels and the persisted `public_refinement` rows. Hosted Mermaid rendering and independent human review remain pending. A deterministic table and the authoring diagram carry the evidence without a chart.
