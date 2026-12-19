# RT-15 matching Unison identity cases on the LLMLang candidate

The [Unison 2.0.2 replay](RT-15-UNISON-IDENTITY-REPLAY.md) exercised namespace moves, recursive terms, provider replacement and a symmetric pair. The [Stage 1 transfer criterion](../../research-management/registry/stage-1.json) asks how the equivalent cases behave on the LLMLang candidate. This study runs the maintained [recursive group encodings](../../semantic-representation/RT-05/RT-05-RECURSIVE-IDENTITY-EXPERIMENT.md) on the exact archived source fragments and compares their identity equalities and resolved observations with the published Unison results. It also tests how separately pinned callers behave when symmetry is broken.

## Matched setup

The [frozen scope](UNISON-LLMLANG-TRANSFER-01/preregister.json) specifies the archived [ordinary transcript](UNISON-IDENTITY-01/identity.md) and [symmetric transcript](UNISON-IDENTITY-01/symmetric.md). The fixture adapter accepts only three declaration shapes: a scalar literal, a Boolean guard that either calls that scalar or returns a fixed fallback, and a two-member natural-number recurrence with saturating decrement. The normal sequence publishes the initial graph, moves two display names, reauthors equivalent parameter names and declaration order, changes the scalar provider from 3 to 4, and edits the first recursive member's decrement from one to two. The candidate follows rewritten source references when making a new graph and reads retained calls through their original addresses.

A keyed recursive group uses stable member keys. A structural recursive group uses canonical body positions and can share one value identity across a symmetric pair. The retained catalog can keep separate display names pointing to a shared value. The runner adds a separate exact caller to each member, then decodes each published member position and each caller's exact reference. It independently evaluates each result on inputs 0 through 12. In the initial pair the two results alternate by parity. After the decrement edit, the first member returns true exactly at `n mod 3 = 0` and the second at `n mod 3 = 1`. With both initial base results false the symmetric result is always false; changing the first base result back to true restores parity. These independent closed forms do not use the candidate group order.

```mermaid
flowchart LR
    T["Pinned public declaration fragments and explicit namespace moves"] --> G["Publish candidate groups and exact callers"]
    G --> K["Keyed member selectors"]
    G --> S["Structural member selectors"]
    K --> D["Decode exact callees and evaluate bounded inputs"]
    S --> D
    M["Independent parity and periodic arithmetic"] --> C["Check member and caller outcomes"]
    D --> C
    U["Archived Unison term equalities and watches"] --> C
```

The diagram distinguishes source equivalence, candidate encoding and evaluation. Archival observations are used for the cross-system comparison. This study made no new Unison process calls and did not compile or publish a production LLMLang package.

## Ordinary identity changes

| Transition | Archived Unison equality change | Candidate change in both encodings |
| --- | --- | --- |
| Move the provider and first member names | No term reference changes | No addresses change for any of the six roles. Renamed catalog entries select the retained values. |
| Reauthor parameter names and reorder declarations | No term reference changes | No addresses change. |
| Replace the scalar provider | Scalar provider and guarded caller change | Those two addresses change. The guarded caller's old address still points to the old scalar provider. |
| Change the first recursive decrement | Both recursive member references change | Both member addresses and both additional exact callers change. The unrelated scalar provider and caller keep their addresses. |

The published watch tuples and both candidate encodings give `(3, 7, true, false)`, then `(4, 7, true, false)`, then `(4, 7, false, false)`. Across the five ordinary states, the checker compares all 25 ordered stage pairs for each of four matched term roles per encoding, including same-stage pairs. All 200 identity equality checks agree with the archive. It probes both old and current caller addresses after building the later graph. The old guarded call still returns 3 and the old first-member caller at input 2 remains true.

## Symmetry and exact selection

| Approach | Symmetric pair | Effect of changing one base result |
| --- | --- | --- |
| Archived Unison 2.0.2 | Refused with E253299 | Outside the archived run |
| Candidate DAG-only | Refused for this pair and for the ordinary recursive group | Outside its admitted graph shape |
| Candidate keyed group | Two member positions and two exact callers in one group | Both members and both callers acquire new exact addresses |
| Candidate structural group | Shared member position and shared exact caller value; the catalog retains both names | Formerly shared values split into two different member and two different caller addresses |

Both candidate encodings return false from either symmetric member and caller for every tested input. Renaming the symmetric declarations preserves all four exact role addresses. The asymmetry control changes the first zero result to true. Each candidate then reproduces the different parity functions through its addressed members and callers. The old exact first caller still returns false at zero after publication of the new group.

The comparison covers 862 scalar, member and exact-call observations across five ordinary states and three symmetry states. An additional six retained-call checks per encoding confirm historical behavior after the later changes. A structural address for an equivalence class can preserve behavior and still lose occurrence identity. Independent management of those occurrences would require the separately retained catalog roles, keyed member identities or an explicit rejection policy. The bounded fixtures support those distinctions under [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) and do not choose a production recursive canonicalizer.

## Reproduce

Use Git and CPython 3.12.14. The [runner](UNISON-LLMLANG-TRANSFER-01/check.py) checks the archived input digests at `bd7f6cf381af991ed3a581e63bd2b18b12bad3f0`. The [receipt](UNISON-LLMLANG-TRANSFER-01/evidence.json) records exact catalog selections, group encodings, member selectors, per-role results and all matched/refused cases. Hash seeds 37 and 91 produce byte-identical receipts. All nine maintained recursive identity unit tests pass. These categorical observations have no performance metrics. The Mermaid source was checked against the runner, with hosted rendering outside local validation.

```sh
study=research/toolchain-and-collaboration/RT-15/UNISON-LLMLANG-TRANSFER-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/transfer-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/transfer-$seed.json" || exit 1
done
```
