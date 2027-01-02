# RT-05 operation envelopes and exact recursive provider bindings

The [integrated identity study](RT-05-INTEGRATED-IDENTITY-REPLAY.md#resolve-operation-identity-conformance-and-lifecycle-separately) separates a candidate operation identity, implementation identity and scoped binding. The [independent scalar operation study](RT-05-PERMISSIVE-OPERATION-IDENTITY-2026-11-25.md) tests a public relation whose interpretation changes across arithmetic profiles. The [recursive prototype](RT-05-RECURSIVE-IDENTITY-EXPERIMENT.md) compares keyed and structural member addresses. This study joins those two lanes for the Stage 1 registry's [operation identity criterion](../../research-management/registry/stage-1.json). It asks which address should change when a recursive provider, public alias, explicit call pin or interpretation changes independently.

## Candidate boundary

The [frozen plan](RECURSIVE-OPERATION-ENVELOPE-01/preregister.json) specifies a two-member recursive group. Starting at member A, it emits the member's tag and alternates to B until fuel reaches zero. Its result is computed at that final member. Member A advances the input once. The base B advances it once and tuned B advances it twice. The two profiles either wrap modulo five or saturate at four. This public contract permits either provider's coupled value and trace. The selected caller and the exact caller should reproduce the particular implementation that each resolves.

The operation address commits to the exact interface, public contract and interpretation profile. The group rows commit to their provided contract, interpretation, ordered bodies and local call positions. The prototype publishes a member address from that group and position. A candidate binding independently records the operation and selected implementation. A catalog assigns the qualified public alias to that binding. This distinguishes an alias-only change from a change to the immutable interface itself. The direct caller has an exact target plus required contract in its addressed body. The exercise requires literal identity between its required contract and the common provided contract. A general contract-refinement proof is outside the fixture.

```mermaid
flowchart LR
    I["Interface and public contract"] --> O["Operation address"]
    P["Interpretation profile"] --> O
    P --> G["Addressed recursive group and local call positions"]
    C["Provided contract and ordered bodies"] --> G
    G --> M["Exact member address"]
    O --> B["Operation and selected-member binding"]
    M --> B
    N["Qualified alias in catalog"] --> B
    M --> E["Exact caller and required contract"]
    B --> R["Decode and observe the resolved member"]
    E --> R
```

The maintained [recursive encoder](../../PROTOTYPES/DEPENDENCY-GRAPH-01/src/recursive_identity.py) and [content store](../../PROTOTYPES/DEPENDENCY-GRAPH-01/src/semantic_graph.py) publish the candidate objects. The experiment reads the actual member and group records back through those APIs. Its small interpreter follows the recorded local selectors. A separate oracle uses only fuel parity, arithmetic and the expected ordered tags. In particular, an odd fuel lands at B and distinguishes base and tuned providers when the arithmetic profile permits the results to differ.

## Independent changes

The two encoding schemes are crossed with two public aliases, two profiles, two selected providers and two independently chosen direct pins. Both call routes run on all six fuel values and all five words in each of 32 settings. All 1,920 result-and-trace pairs match the independent oracle. The two address schemes also agree on every observation while retaining their separate group identities.

| One factor changed | Operation | Current exact member | Current binding | Catalog | Exact caller and its target |
| --- | --- | --- | --- | --- | --- |
| Selected provider | Retained | Changed | Changed | Changed | Retained |
| Exact caller pin | Retained | Retained | Retained | Retained | Changed |
| Qualified public alias | Retained | Retained | Retained | Changed | Retained |
| Arithmetic interpretation | Changed | Changed | Changed | Changed | Changed |

There are 16 adjacent comparisons per row across the two encoders. Moving the public alias into the operation address would unnecessarily replace the operation for this display-only move. Omitting interpretation would identify two contracts that disagree at the boundary. Embedding the currently selected body in the operation would replace its address for an alternative already admitted by the public contract. The wrapped case at fuel 1 and word 4 illustrates the separation. Rebinding from base to tuned changes the named output from 0 to 1 and keeps trace `AB`. An exact base pin still returns 0. Under saturation both return 4, while their exact identities remain distinct.

The unchanged exact caller follows its original member after the named rebind. A stale claim about the current named target is refused. An old alias queried in a newly renamed catalog, a member from the other interpretation and an absent exact caller are refused separately. Both encoders reproduce all four refusal classes. The fixture separately verifies that renaming the recursive declarations and reversing their input order leaves every published member and caller identity unchanged under the chosen candidate encodings.

## Status and reproduction

This is a maintained candidate route, with no production recursive source admission or general proof of canonicalization. [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) supplies the accepted requirement to retain exact implementation and contract references. The tested candidate discusses how to satisfy it for this bounded relation. It does not establish that a display alias is nonsemantic under every future profile. It also leaves symmetric member policy, native correspondence and distributed catalog publication outside this run.

Use Git and CPython 3.12.14. The [runner](RECURSIVE-OPERATION-ENVELOPE-01/check.py) verifies its prototype inputs at `24ba4ca6322aafd5c279ce49121eb0be12edcd33`. The [receipt](RECURSIVE-OPERATION-ENVELOPE-01/evidence.json) records the addressed groups, exact caller tokens, operation scopes, independent comparison outcomes and raw ordered output vectors. Hash seeds 37 and 91 produce identical receipts. These are categorical controls, with no elapsed time or resource measurements. The diagram was inspected against exact program data flow. Hosted rendering was outside local validation.

```sh
study=research/semantic-representation/RT-05/RECURSIVE-OPERATION-ENVELOPE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/envelope-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/envelope-$seed.json" || exit 1
done
```
