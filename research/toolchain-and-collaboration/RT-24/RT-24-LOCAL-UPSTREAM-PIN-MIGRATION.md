# RT-24 — Carry an outstanding Git session between pinned upstream releases

**Study** `upstream-migration`, criterion `c2`. **LLMLang baseline** `24ba4ca6322aafd5c279ce49121eb0be12edcd33`.

[PLAN §7.3](../../../PLAN.md#73-parallel-development-and-collaboration) asks for a local upstream submission and migration rehearsal. The [submission replay](RT-24-ISOLATED-COLLABORATION-REPLAY.md) checked proposal retention, upstream review and publication for three concurrent scenarios. This report compares a separate author-side migration against a complete declared history. The [preregistered scope](UPSTREAM-PIN-MIGRATION-01/scope.md) fixes the observations and falsifiers. The [fixture](UPSTREAM-PIN-MIGRATION-01/fixture.json) contains the exact input operations and the independently written ordered inventories.

## Local migration

The synthetic upstream maintains a routing window and identifies the relay provider. The author wants to add a handoff instruction, lengthen the window from 20 to 30 minutes, and record a pickup note. The first two edits are local commits. The third begins as a tracked unstaged file change. The runner directly observes porcelain status and captures the dirty file before checkpointing. The upstream then changes routing units from minutes to seconds, preserving its 20-minute default as 1200 seconds, and updates its provider. The pinned start is `03dc1db7441bb6c7df56e0b90b32fc7f676e675e`. The pinned target is `e21f480e5eae2b34256d4be8b681c31a937aafaa`. Each is an actual Git commit received by the bare upstream's main branch during fixture setup.

~~~mermaid
flowchart LR
    Start["Pinned old upstream"] --> T["Pinned target with new units and provider"]
    Start --> H["Local handoff edit"]
    H --> W["Local thirty-minute edit"]
    W --> K["Dirty note captured as checkpoint"]
    K --> G["Guarded migration copy"]
    T --> G
    G --> A["Handoff replayed on target"]
    A --> X["Window conflict with three index stages"]
    X --> C["Resolve to 1800 seconds and replay note"]
    X --> E["Keep target bytes and lose duration edit"]
    X --> B["Abort to exact original checkpoint"]
    C --> V["Compare all commits and files in a fresh clone"]
~~~

Git reports a conflict at the original duration commit. Stage 1 holds the old base value of 20 minutes. Stage 2 holds the upstream value of 1200 seconds. Stage 3 holds the author's value of 30 minutes. The resolved candidate retains the target format and provider with an 1800-second duration. Its exact chain contains the old upstream commit, target upstream commit, handoff edit, window edit and note checkpoint, in that order. The chosen candidate ends at `54c205c8a8ffec82d405d61e258c7ce5bd6e88ee`. Each observed commit has the exact preceding parent and the complete declared regular-file inventory, with byte comparison at every prefix. A separate local clone reproduces the exact commit and all working-tree file bytes.

A bare upstream plus separate maintainer, author and disposable migration repositories isolate their refs. The rebase occurs in a guarded branch and leaves the original checkpoint `17ac8d9dcc8ac883d915a0cfc567fcf5bf77e1ac` and its entire history available. Keeping the original history makes abort and audit possible. Direct rebasing of the original branch reduces branch management and relies on other mechanisms to recover the original edit history. Squashing the candidate preserves any accepted net content and would discard the prefix sequence this fixture checks.

## Separate counts

A conflict is a distinct stopped original commit and unmerged path. Lost edits are counted over the three declared author intentions. The duration is tested in seconds so that a change of units can preserve the intent. Recovery steps count successful post-stop actions. Resolution takes inspection, write, stage and continue. Abort takes inspection and abort. Fetch, checkpoint creation, setup, verification and earlier submission actions are outside these counts.

| Rehearsal | Detected conflicts | Lost author edits | Recovery steps | Declared migrated history |
| --- | ---: | ---: | ---: | --- |
| Combine author duration with target units | 1 | 0 of 3 | 4 | Matched every prefix |
| Accept target duration wholesale | 1 | 1 of 3 | 4 | Rejected |
| Abort guarded migration | 1 | 0 of 3 at original checkpoint | 2 | Rejected as an incomplete migration |

The wrong resolution completes native Git rebase. Replaying the duration becomes empty, so the candidate drops the duration commit and retains the target's 1200 seconds. The independent intent check detects exactly one missing edit. The complete-history check also detects the missing step and differing bytes. Abort retains all three edits at the original checkpoint and never reaches the target history. All three cases observe exactly one `main` ref at the target in the bare upstream. No author proposal is submitted in this migration experiment. The earlier [local submission measurement](RT-24-ISOLATED-COLLABORATION-REPLAY.md#outcomes) stays separate.

## Implications and scope

The required migration and both controls support criterion `c2` for this bounded local rehearsal. This is a physical Git history experiment in the scope of [ADR-014](../../../draft/adr/014-git-semantic-merge.md). It supports retaining explicit starting and target identities, keeping an original checkpoint, and checking approved intent and every retained prefix after a Git replay. LLMLang semantic admission, caller binding, interrupted publication and process recovery are separate obligations. The related [prefix validation](RT-24-MULTI-COMMIT-REPLAY-PREFIXES-2026-11-24.md) studies source closure and exact call bindings. The [snapshot mapping recovery study](RT-24-SNAPSHOT-MAPPING-RECOVERY.md) studies modeled caller preservation and injected process exits. Neither mechanism is exercised here. The observations cover one linear upstream transition, one tracked dirty file and one overlapping path. External upstream submission, concurrent author activity, production scale and team effectiveness remain unmeasured.

## Reproduce

CPython 3.12.14 and Git 2.56.1 ran on Linux x86-64. The fixture explicitly fixes all identity and date fields and stores the two upstream Git object IDs before execution. The runner uses only scratch repositories and file transport. The [evidence](UPSTREAM-PIN-MIGRATION-01/evidence.json) retains each full observed prefix, conflict index stage and count. Two Python hash seeds produced byte-identical ledgers. The diagram reflects those actions and refs. GitHub rendering was unverified. The three fixed scenarios report event counts and provide no timing or population estimates.

~~~sh
study=research/toolchain-and-collaboration/RT-24/UPSTREAM-PIN-MIGRATION-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" > /tmp/llmlang-upstream-migration.json
cmp "$study/evidence.json" /tmp/llmlang-upstream-migration.json
~~~
