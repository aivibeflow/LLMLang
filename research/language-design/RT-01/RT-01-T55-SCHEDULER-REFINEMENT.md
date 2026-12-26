# RT-01 T55 split scheduler refinement

The [T55 assignment](../../../agent-test-tasks/examples/T55-scheduler-refinement.md) refines the [0012 scheduler contract](../../../examples/0012-scheduler-cancellation.md) for two tasks, two workers and two sequential waits per task. Compared with [T33](RT-01-FORMAL-PILOT-QUALIFICATION.md), a worker can claim any named ready task, each claim has a distinct per-task epoch, and the cleanup finish and terminal publication are separate operations. The concrete model stores a ready set and an explicit armed phase between registration and commit.

The abstract task machine has an executing phase with private registration and signal fields. The concrete running and armed locations map to this phase while preserving the owner, epoch, registration, pending signal, wait count and cancellation decision. A matching wake latches one signal when the worker still holds a right. Commit releases the right and uses that signal to choose ready or parked. A parked wake resumes the task. Cancellation of a holder records the request; its next cooperative disposition releases the right and begins cancelled cleanup. Cleanup and publication are separate even for immediately cancelled tasks.

```mermaid
flowchart LR
    Q["Ready task"] --> R["Claim with fresh epoch"]
    R --> A["Register wait while retaining right"]
    A -->|Matching signal| L["Same right with pending signal"]
    A -->|Commit without signal| P["Park and release right"]
    L -->|Commit with signal| Q
    P -->|Matching wake| Q
    R -->|"Return or cooperate with cancel"| C["Release and begin cleanup"]
    A -->|Commit observes cancel| C
    C --> F["Cleanup finished, poll still Pending"]
    F --> T["Publish terminal outcome once"]
```

The production Toolchain verifies scalar SPG guards for exact execution rights, matching wake identity and publication. The generator projects these checked Contract IR bodies into the [concrete TLA+ model](T55-SCHEDULER-REFINEMENT-01/generated/Concrete.tla). A separately authored [abstract TLA+ machine](T55-SCHEDULER-REFINEMENT-01/generated/Abstract.tla) is instantiated with the concrete view. TLC checks the resulting abstract specification as a property of the concrete one. Stale rights stutter. Registering does not release the right, and observing a wake changes private data needed by the subsequent atomic release. The [Lean model](T55-SCHEDULER-REFINEMENT-01/Refinement.lean) checks that stale epochs preserve the state, concrete commit refines the abstract release, cancellation clears ownership and registration, and paired states with identical public polls, readiness and rights but distinct pending signals have different commit successors.

The finite TLA+ map is a checked refinement for the stated bounds. The kernel proof verifies the local commit interpretation. A production compiler correspondence for all transitions remains open. The host uses the compiled scalar guards and its own lock. Production scheduler implementation, general lowering and live-agent comparison remain open.

## Finite and host evidence

TLC and a separate abstract-state enumerator agree on all 3,208 concrete state projections and 8,152 distinct state-changing successor pairs. The 45,912 raw graph rows include 35,920 stutter edges, mostly from stale rights. Multiple named actions can reach the same successor, including different cooperative cancellation dispositions. TLC checks safety without fairness. In the progress configuration, weak fairness applies separately to successful dispatch by any worker, registration, wait commit, return, wake while parked, cleanup completion and publication. The admitted tasks both settle. Dropping dispatch fairness exhibits a stuttering history with a task still ready.

| Control | Detected failure |
| --- | --- |
| Lose a matching precommit signal | The abstract action property rejects the wake edge, which leaves the concrete pending bit clear. |
| Allow a busy worker to take another task | A worker owns two active rights and violates safety. |
| Publish before cleanup finishes | A terminal result has no completed cleanup. |
| Drop dispatch fairness | A ready task remains eligible without eventual settlement. |

Both native optimization levels compare 72 right inputs, six wake inputs and fourteen publication inputs. The physical host observes 56 actions across both controlled winning claim orders, normal completion and held-right cancellation, plus the two paired commit continuations. The same worker can claim a later epoch while its stale earlier right is rejected. Duplicate precommit wake attempts coalesce, the old wait ID cannot resume the next wait, and both before and just after cleanup completion the client still sees Pending. The good histories and the competing claim observations match projected abstract successors or exact stutters.

The [public organizer-control replay](RT-01-T55-ORGANIZER-CONTROLS.md) checks all ten named cases, including a lost precommit signal, premature cancellation visibility, and the exact public fairness witness.

## Reproduce

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Use Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC uses one worker, seed 5503 and fingerprint polynomial 0. The [runner](T55-SCHEDULER-REFINEMENT-01/run.py), [configurations](T55-SCHEDULER-REFINEMENT-01/generated/) and [receipt](T55-SCHEDULER-REFINEMENT-01/evidence.json) retain exact subjects and tool identities, full model counts, local proof axioms, counterexamples and native traces. The local kernel checks report only `propext`.

```sh
fixture=research/language-design/RT-01/T55-SCHEDULER-REFINEMENT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" "$TLC_JAR" \
    --generated "$out/generated-$seed" > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
  diff -r "$fixture/generated" "$out/generated-$seed"
done
```

Both seeds produced identical receipts and source artifacts. The diagram was checked against the concrete transitions and abstract projections. Hosted rendering was not tested.
