# RT-03 — One parsed resource program across four semantic profiles

PLAN §1.4 compares profiles A–D on the same programs. The [earlier four-profile task](RT-03-FOUR-RESOURCE-PROFILES-2026-11-25.md) evaluates manually matched workloads. This follow-up uses one source file, one typed occurrence inventory and four execution routes. It checks how typed calls, branch selection, cleanup recursion, cancellation and returned ownership reach the same exact observation. The admitted source is a restricted Python-shaped fixture with explicit annotations interpreted by an experimental evaluator. It makes no claim about the production LLMLang grammar.

The program processes two requests and one cancellation. A request can update a shared balance after cancellation, grant and nonnegative-result checks. Every request settles its lease exactly once, returning it to its owner or releasing it according to the case. Cleanup recursively reduces a natural counter whose inputs are 0, 1 or 2. Each entry receives a four-call budget, which covers one request, at most three cleanup entries and its terminal primitive. The cancellation entry has no recursive calls. The full result includes the final balance, ordered cancellation, write and settlement events with their payloads, plus any returned lease. The laws for this closed model do not cover asynchronous close failure or arbitrary aliasing.

```mermaid
flowchart LR
    S["One annotated resource source file"] --> T["Parse and type eleven call sites and four branch sites"]
    T --> I["Interpret exact calls and selected branches"]
    I --> P["A: immutable effect description"]
    I --> M["B: mutable sequential owner"]
    I --> Q["C: actor mailbox and single owner"]
    I --> H["D: synchronous handler with an explicit effect set"]
    P --> O["Check result, effect trace, ownership and cleanup depth"]
    M --> O
    Q --> O
    H --> O
```

The parser checks local and effect-call argument and result types and derives stable occurrence coordinates from the source text. All routes use the same parser and interpreter. A threads immutable state and records effects as descriptions. B and C share one mutable owner implementation, with C consuming a mailbox in an explicit enumerated order. D uses a synchronous handler that checks availability before forwarding an operation to its owner. A separately written checker from the prior corpus supplies the expected projected trace, and the new runner derives corresponding branch outcomes and cleanup paths. There is no physical lease, foreign call, asynchronous handler or native artifact in this experiment.

## Results

The input matrix has 768 cases with two starting balances, four options per job, two cancellation targets, four grant sets and three cleanup-depth pairs. It exercises all six possible deliveries of the three messages. Each other profile runs the same order per pair. All 18,432 profile observations agree with the reference on the full result. Every parsed call site and both outcomes of all four branch sites execute in each profile. The auditor checks that each branch result agrees with the independently derived expected outcome, including branch conditions skipped after an earlier refusal. Cleanup paths decrease exactly from the specified depth to zero. The C mailbox count decreases from three to zero for each order. This is exact finite progress for an admitted order, with no inference about an arbitrary scheduler.

| Discriminator | Result |
| --- | --- |
| Replace one call's role operand with an integer | Source type check refuses the program. |
| Remove the decrease from the cleanup recursion | Parsed recursion guard refuses the program. |
| Omit settlement from the handler's supplied effects | Handler refuses before settlement. |
| Request a depth above the stated execution bound | Entry refuses before executing the request. |

The four routes can share a typed source-to-observation contract and exact effect roster for this profile. Their common evaluator is a shared assumption. Keeping all admitted actor schedules remains necessary when the claimed property is schedule independent. The [publication audit](../../research-management/planning-and-synthesis/PROFILE-PUBLICATION-COMPATIBILITY-AUDIT.md) tests a distinct gate for exact schedule and provider scope. Production parser and backend correspondence, dynamic resource failures, arbitrary recursion, asynchronous actors and use of these profiles in general language programs remain open.

## Reproduce

Use CPython 3.12.14. The [source fixture](PARSED-RESOURCE-PROFILES-01/workload.py), [restricted parser](PARSED-RESOURCE-PROFILES-01/parser.py) and [runner](PARSED-RESOURCE-PROFILES-01/run.py) define the experiment. The [ledger](PARSED-RESOURCE-PROFILES-01/evidence.json) pins source bytes, the earlier checker, per-site observations, inputs and exact trace digests. Hash seeds 7 and 37 agree. This is an enumerated comparison without timing. The Mermaid flow was inspected against the fixtures. GitHub rendering remains unverified.

```sh
fixture=research/language-design/RT-03/PARSED-RESOURCE-PROFILES-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" > parsed-profiles.json
cmp "$fixture/evidence.json" parsed-profiles.json
```
