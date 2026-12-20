# RT-01 T53 public organizer-control replay

**Status:** Bounded native and model experiment for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

The [T53 quota task](../../../agent-test-tasks/examples/T53-hierarchical-quota-transfers.md) allows two jobs to move their unspent reservations between sibling groups. Permanent spending stays at its original group. Both quantities contribute to the root charge, but a move between siblings changes only the children. A repeated command ID returns the first recorded reply even after close or later changes in capacity. This replay checks the ten [public organizer rows](../../../agent-test-tasks/secret.md#t53-hierarchical-quota-transfers) using the existing [native guards and reference model](RT-01-T53-QUOTA-TRANSFERS.md).

The checker compares each native action at O0 and O3 with the independent spend-origin and reservation model. It runs both forced arrival orders for each named race with two real threads. The thread harness preordains their first completed operation and checks subsequent observations inside the fixture's existing host lock. It also passes two exact native-reached states into the generated TLA+ model, one for a faulty move and one for the closure condition.

```mermaid
flowchart LR
    I["Command identity and immutable receipt"] --> Q{"Receipt already stored?"}
    Q -->|Yes| R["Replay original reply"]
    Q -->|No| D["Evaluate the open-state and operation guards"]
    D --> M["On move, change sibling reservation charges"]
    D --> U["On use, record spending at its original group"]
    D --> C["On close, release the remaining reservation"]
    M --> E["Compare all groups and root with reconstructed charges"]
    U --> E
    C --> E
    R --> E
```

The comparison keeps the spent/reserved pairs distinct at each group. A stable root total cannot reveal past spending moved to the wrong child. Replaying a reply also preserves its original disposition even when a later command frees space.

## Results

| Public row | Observed result |
| --- | --- |
| T53.01 | X uses two at A, moves its remainder, then closes cancelled. A has (2,0), B (0,2), and root (2,2). |
| T53.02 | The first move is Denied. Closing Y frees B, but the same X move ID replays Denied and X retains two at A. |
| T53.03 | With all of X's reservation spent, X moves its zero remainder into full B and closes there. Its spending remains at A. |
| T53.04 | X's earlier Used reply replays after close without new spending. A fresh move receives Closed. The root remains (2,1). |
| T53.05 | Either competing move can win. The losing reservation remains in A. Total reserved stays three in both forced orders. |
| T53.06 | Moving before Y closes records Denied and leaves X at A. Closing first permits Moved, and X remains at B. Subsequent replay preserves the original result. |
| T53.07 | Closed takes precedence for X's new use ID. Y's Excess replies replay after close. All charges end at zero. |
| T53.08 | The reference leaves (1,0) at A and (0,2) at B. The original model's relocation fault moves the spending to B while keeping root (1,2) and staying within the caps. TLC rejects the resulting spend-origin invariant. |
| T53.09 | The reference moves the one-unit remainder and keeps root (2,3). A host control feeds the native guard the shared root as an additional destination charge, caching a spurious Denied that the independent reply checker rejects. |
| T53.10 | X closes, Y spends its last reservation, and replay leaves Y open with zero remaining. The root is (1,0). Removing only Y closure fairness allows an infinite replay of the cached use. Under full closure fairness the bounded model settles. |

For row 10, the [receipt](T53-ORGANIZER-CONTROLS-01/evidence.json) keeps both the unrestricted weaker-fairness counterexample and a replay-only sub-behavior restricted to the exact observed state and command. This distinguishes the named witness from another valid prefix a model checker may choose. The sub-behavior uses an enabled replay from the inherited transition relation. It preserves the retained X close fairness because X is already closed. The full model retains the continuously enabled Y close obligation.

The experiment supports keeping charge reconstruction, first-reply identity and close fairness separate when LLMLang specifies a hierarchical responsibility transfer. A root-only alternative permits the spend-relocation defect. Benign outcomes in two schedules do not prove arbitrary concurrency or storage durability. The typed proofs cover the scalar contract premises already described in the original study. A whole-production correspondence proof or independent sealed evaluation is outside this result.

## Reproduction

Use the [locked Toolchain environment](RT-01-T53-QUOTA-TRANSFERS.md#reproduce), CPython 3.12.14, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. The [checker](T53-ORGANIZER-CONTROLS-01/check.py) records complete observations, exact named state bindings, the generated TLA+ wrapper, tool digests and the public-row identities at `adf9b3614b448c43dcff0aee012899218a2d122f`.

```sh
fixture=research/language-design/RT-01/T53-ORGANIZER-CONTROLS-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" \
        "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both hash seeds reproduce the same evidence. The diagram was checked against the host transitions. Hosted rendering was not tested.
