# RT-01 T55 public organizer-control replay

**Status:** Bounded native experiment and model checks for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

The [T55 scheduler task](../../../agent-test-tasks/examples/T55-scheduler-refinement.md) separates wait registration, wait commitment, processing of a wake, cancellation cleanup and publication. A right binds a named task, worker and claim epoch. A wait registration binds a generation so old wakes cannot restart a later wait. Registration and a matching early wake retain the current right. Wait commit or a cooperative cancellation releases it. The result becomes visible only after cleanup has finished and a separate publish transition occurs.

The [original fixture](RT-01-T55-SCHEDULER-REFINEMENT.md) independently enumerates the abstract successors and checks a finite refinement map, alongside the host's compiled scalar guards. This replay checks all ten [public organizer rows](../../../agent-test-tasks/secret.md#t55-scheduler-refinement) using exact native guards at O0 and O3. Each directed action or poll is compared to the existing independent abstract graph or to an unchanged state. The two epoch-2 contenders run in real host threads. The harness controls which enters the critical section first, and runs both orders separately.

```mermaid
flowchart LR
    R["Ready with no right"] --> C["Claim creates a fresh right"]
    C --> W["Register wait with right still held"]
    W --> M{"Matching wake before commit?"}
    M -->|Yes| L["Latch once, release to Ready at commit"]
    M -->|No| P["Commit parks until a matching wake"]
    W --> X["Cooperative disposition after cancel"]
    C --> X
    X --> F["Finish cleanup while poll remains Pending"]
    F --> T["Publish once and expose terminal result"]
```

The observed right, ready set and poll are separate. The latched flag is not itself a ready entry, and neither release nor completion of cleanup exposes a final poll result without publication.

## Results

| Public row | Observed result |
| --- | --- |
| T55.01 | Two W1 attempts latch once while U holds epoch 1 and Poll is Pending. Commit makes A ready. Exactly one of the epoch-2 contenders claims A in each forced order. |
| T55.02 | U's epoch-1 commit attempt and W1 have no effect on epoch 2. The current commit parks A on wait 2 and frees U. |
| T55.03 | A wake before claim and a wake with the wrong wait number do not apply. The matching wake resumes A once. Its duplicate has no effect. |
| T55.04 | Cancel keeps the registered right with U until commit. The next cooperative disposition enters cancelled cleanup and releases the right. Both intermediate polls remain Pending. Publication exposes Cancelled. |
| T55.05 | After two waits, returning A selects Completed before the later cancellation requests. Neither cancellation changes the decision. The final poll becomes Completed after publication. |
| T55.06 | Cancellation before the current return selects Cancelled. Replaying the original return after publication leaves state unchanged. |
| T55.07 | Both tasks remain held after both cancellation requests. U's new claim on B fails and no task is ready. A hypothetical extra grant would give U two rights and give B two owners. The grant control is a constructed authority observation, separate from the actual rejected host action. |
| T55.08 | The reference consumes the latched wake and makes A ready. The modified host clears the pending bit at commit and parks, violating the independent successor relation on that very step. |
| T55.09 | Poll is Pending after cancellation begins cleanup and after finishing cleanup. Publication first exposes Cancelled. The premature projection is refuted by the first poll. |
| T55.10 | B publishes Cancelled while A remains ready with both workers free. TLC checks settlement under full weak fairness and admits a liveness counterexample after removing only A claim fairness. An explicit stutter sub-behavior preserves the exact native state. |

The unrestricted weaker-fairness search can select another reachable A-ready state. The dedicated stutter check preserves the complete named state without claiming that the unrestricted search must prefer it. A is neither armed nor parked, cleanup is not owed, and A's dispatch is enabled. The stutter satisfies the retained weak fairness obligations because those operations are disabled in the selected observation. Under full fairness of A dispatch it cannot persist.

For LLMLang, exact rights and wait generations, private pending flags, and terminal publication are distinct boundary obligations. A projection that reports Cancelled early or drops a latched signal can preserve other local observations while breaking refinement. This uses the existing locked host and finite bounded model. It does not establish a production scheduler correspondence proof, a lock-free implementation, or performance under live workloads. The cases are public development evidence and remain outside an independent sealed evaluation.

## Reproduction

Use the [locked Toolchain environment](RT-01-T55-SCHEDULER-REFINEMENT.md#reproduce), CPython 3.12.14, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. The [checker](T55-ORGANIZER-CONTROLS-01/check.py), [selected TLA+ wrapper](T55-ORGANIZER-CONTROLS-01/Selected.tla) and [receipt](T55-ORGANIZER-CONTROLS-01/evidence.json) retain the original receipt and tool identities, exact actions, and public-row hashes from `0b313f36e1f24163de02709f3fc0e3b15eef7b62`.

```sh
fixture=research/language-design/RT-01/T55-ORGANIZER-CONTROLS-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" \
        "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

The two hash seeds reproduced byte-identical evidence. The diagram was checked against the host and the bounded model. Hosted rendering was not tested.
