# Candidate-specific typing and execution on two ledger workloads

**Study** [synthesis-candidate-comparison/c2](../registry/synthesis.json) · **Experiment** TYPED-PROFILES-02 · **Updated** 2026-12-25

**Result.** Four reference implementations enforce different admission rules on the same source. They agree on all required observations for the 16 common programs. None leads robustly across the registered comparisons. The evidence does not support ranking the complete language vectors. This is a finite implementation comparison and no language decision follows.

## Why repeat the comparison?

The [integration review](COMPILED-DELIVERIES.md#integration-review) accepted the earlier sensitivity calculation but withheld the verdict. All routes used one source checker and the thread with a preordered FIFO could not establish isolation or scheduling. Here [profiles.py](TYPED-PROFILES-02/profiles.py) executes candidate-specific rules at the [matrix](../RESEARCH-OPTION-MATRIX-01.md#4-integrated-candidate-vectors) semantics and type boundaries. The common JSON representation, local authority and publication gate hold other choices fixed. [Effect rows](../../language-design/RT-04/RESEARCH-SCENARIO-37-EFFECT-ROWS-HANDLERS-AND-OBSERVATION.md), [authority](../../language-design/RT-04/RESEARCH-SCENARIO-38-EFFECTS-CAPABILITIES-AND-AUTHORITY.md) and [ownership](../../language-design/RT-04/RESEARCH-SCENARIO-39-CLEANUP-FAILURE-AND-OWNERSHIP-TRANSFER.md) motivate the distinctions. These are research choices, without normative or product status.

The [protocol](TYPED-PROFILES-02/protocol.json), [generator](TYPED-PROFILES-02/freeze.py) and [exact sources](TYPED-PROFILES-02/sources.json) were pushed from `b3c485a19078af0482d7580e595b808df4476f01` and verified by ls-remote at `27e53155c56ad0c1c14a1c1f4153c3c02f4f99d0` on work-1098-candidate-comparison2-dec25 before observation. The [census](TYPED-PROFILES-02/census.json) followed at `d1de576be88599e1862c039f8b7ff8a40130d148`, timed receipts at `955f2ec47be5f6e4cccec14a268d7f0cc0c232d9` and the separate receiver check at `b11503436ede8db360805e77785306dbf4bd167d`. No amendment, trial selection, failed run, retry, model call or human participation.

## Programs and observable contract

A source contains typed command data, an instruction body around each atomic command, capabilities, a declared effect set, handler scopes and transport annotations. Each backend interprets its applicable declarations. The source bytes are identical across profiles for a given attempt. Only the registered finite grammar and variants are tested. A local payload is an explicit reference qualifier in this grammar. An implementation that accepts it resolves the value locally. The actor forbids sending it. The sender and observer share no mutable ledger.

* **a** has three independent senders. Credit 2, debit 3 and cancellation of the credit can arrive in any order. This exposes insufficient funds, denied debit, successful update, early cancellation and late refusal.
* **b** requires a credit before its sender's read and cancellation before the second sender's debit. The read exposes intermediate state and the debit is cancelled even without permission. Six of the 24 permutations preserve both edges. This tests causal ordering and cancellation precedence.

Each family crosses initial balances 0 and 2, debit permission off and on, and release versus return on settlement. Each has eight base programs and 16 modifications of each base. Every admitted schedule records ordered command and sender, observed balances, typed reply, resulting balance and disposition on success or failure. These two families discriminate interference and session order within resource management. They do not sample applications at large.

~~~mermaid
flowchart LR
    S[Same frozen source] --> A[Immutable capability plan]
    S --> B[Owner and loan transitions]
    S --> C[Typed process mailbox]
    S --> D[Scoped effect handlers]
    A --> E[Refusal or proof obligations and full traces]
    B --> E
    C --> E
    D --> E
    O[Independent lifetime and precedence oracle] --> E
    E --> F[Base packets through Git and SQLite]
    F --> G[Reopen and reconstruct objects]
~~~

Every variant reaches the comparison at E. Only bases enter the timed publication at F. A wrong refusal, obligation, schedule, observation or receipt invalidates comparison.

## Policy discriminators

| Profile | Static obligations driving execution | Accepted / 272 | Refused | Ordered traces |
|---|---|---:|---:|---:|
| C1 | Check operation set against declared effects and ledger rights. Reject an immediate action. Construct immutable event tuples and interpret them against immutable frames. | 176 | 96 | 1,016 |
| C2 | Track live bindings, consuming moves, shared loans and final consumption. Mutate one store through the live binding. | 176 | 96 | 1,016 |
| C3 | Admit transferable values only. Consume each sender's protocol in order, recheck in another process and recursively explore every enabled queue head. | 192 | 80 | 1,152 |
| C4 | Check rights and effect inclusion, subtract handled operations by innermost matching scope, require the reply type and one resumption. Suspend the remaining computation and forward to the matching clause. | 144 | 128 | 824 |

![Admission or refusal for each variant and profile](TYPED-PROFILES-02/admissions.svg)

Each cell covers 16 inputs. The same admission count for C1 and C2 hides different decisions. Only C1 refuses direct execution. Only C2 refuses a write during a live loan, use after move and missing consumption. Two simultaneous reads are legal. Only C3 refuses a local reference or a credit sent on the wrong channel. Only C4 rejects missing credit handling, double resumption and the wrong cancellation response type. Adding a forwarding scope succeeds. C1 and C4 both reject a foreign capability or undeclared debit. All reject Boolean amounts, duplicate command tags and expired views. More acceptances do not imply greater correctness.

## Independent verification

The [direct oracle](TYPED-PROFILES-02/oracle.py) uses definition and death positions, loan intervals, a channel signature, set differences and lexical handler positions. It reconstructs every typed obligation or rejection. It filters permutations by precedence and computes each balance from committed prefix events, independently of the mutable and functional transitions. The three sequential variants replay legal orders. The actor enumerates them inside a separate Python process using serialized input and private state. The [receiver probe](TYPED-PROFILES-02/boundary.py) also bypasses the normal sender, observes distinct parent and child process IDs, checks private mutation and compares exact responses. [64 direct results](TYPED-PROFILES-02/receiver.jsonl) include 16 complete successes and 48 refusals of local references, wrong senders or mistyped amounts.

Both hash seeds reproduced the 1,088 judgments and 4,008 accepted traces byte for byte. [Audit](TYPED-PROFILES-02/audit.py) checks the frozen roster and rejects omissions, duplicates, stale input, changed verdict, missing obligation, changed disposition, incomplete actor coverage and substituted wire refusal. It reconstructs canonical bytes, source and obligation identity, profile-specific local provider, action and both Git IDs for every timed selection. The runner reopens the catalog, checks ordered history, integrity and Git readback. A missing row fails verification. A missing cost withholds ranking and equal synthetic costs tie.

The field named `proof` records obligations and type states, without a proof of preservation, progress or translation. Process separation gives separate Python heaps, not a hostile-code sandbox. The actor receives a serialized batch and models arbitrary enabled deliveries. It does not measure live competing senders, network failure or fairness. Capabilities are scoped names in a closed environment. The loan checker handles straight-line lifetimes. The handler language has fixed clauses with declared response and resume count. There is no general alias analysis, capability authentication, recursive row inference or arbitrary continuation code.

## Cost and ranking

The [runner](TYPED-PROFILES-02/run.py) carries forward the [original weight design](COMPILED-DELIVERIES-01/protocol.json). No earlier timing enters this comparison. The timed interval starts at decoding eight in-memory JSON programs and includes policy checking, execution of all orders, packet creation, Git storage and the final SQLite selection commit. C3 includes one fresh process per program. Database setup, independent expected packets and reopened readback are outside. Bare Git and WAL with synchronous FULL run on tmpfs. Storage counts canonical packet bytes only. Clock readings depend on the host. The initial timing window overlapped other verification work.

[Seed 37](TYPED-PROFILES-02/raw-37.json) and [seed 91](TYPED-PROFILES-02/raw-91.json) give 64 sweeps and 512 published selections in 12.743354331 summed timed seconds. Each sweep contained 8,436 packet bytes for a or 9,576 for b regardless of profile. Each seed pairs four balanced blocks per workload, reversing block and target order for 91. For each target and metric take the median paired ratio to C2. Minimize the weighted geometric mean. Time and target a shares independently vary over 0, ½ and 1 with complements for bytes and b. These weights are hypothetical.

| Equal shares | C1 | C2 | C3 | C4 |
|---|---:|---:|---:|---:|
| 37 | 1.048 | 1.000 | 2.140 | 1.024 |
| 91 | 0.974 | 1.000 | 2.133 | 1.019 |

Within 5% of the minimum counts as a tie. Both full equal-share tiers contain C1, C2 and C4, but deleting a block can remove C1 or C4. Bytes alone tie all four. With time alone and equal targets, the first replay has C2 and C4 and the second has C1 alone. None of nine settings gives the same sole leader in both seeds and every block deletion. [Summary](TYPED-PROFILES-02/summary.json) gives each full tier followed by its four deletions per seed, and block extrema. For example C1/a ranges from 0.408 to 0.964 at seed 91. These are sensitivity bounds on repeated observations, not population intervals. Fresh-process costs cannot establish that actor semantics inherently cost more.

## Ranking boundary

The [ten full requirements](CANDIDATE-COMPARISON-2026-11-25.md#shared-comparison) still lack common observations. Here clarity and assurance cover finite reference judgments, expressiveness covers two ledger families and runtime covers one local configuration. There are no full front ends or artifact proofs, representative language corpus, simplicity review, agent trials, incremental workloads, deployment budgets, foreign calls, deployed trust tests or migration results. Assigning 10% individually to each missing full dimension withholds the corresponding ranking. No absent cost becomes zero. A next discriminator would compare a persistent receiver with retained sequential runtimes across identical typed sessions and include reinitialization and stale-authority checks. Full implementation and recommendation questions remain separate.

## Reproduction and disposition

A [clean-worktree replay](TYPED-PROFILES-02/replay/summary.json) at the receiver-check revision reproduced the nine unresolved outcomes in 12.744445058 timed seconds. Its receipts were published separately at `f7b21c69cde8d5a4aeae8ac3816584e3a5c183ed`. Use CPython 3.12.14, Git 2.56.1, SQLite 3.53.1, Linux x86-64 and tmpfs at /dev/shm with the pinned revisions available. The comparisons below exit 0 without output. Timings in fresh.json vary.

~~~bash
set -eo pipefail
cd research/research-management/planning-and-synthesis/TYPED-PROFILES-02
python3 -B freeze.py | cmp - sources.json
python3 -B boundary.py | cmp - receiver.jsonl
python3 -B audit.py | cmp - summary.json
python3 -B audit.py replay | cmp - replay/summary.json
python3 -B chart.py | cmp - admissions.svg
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B run.py census | cmp - census.json
  PYTHONHASHSEED=$seed python3 -B run.py timing > "$out/raw-$seed.json"
done
python3 -B audit.py "$out" > "$out/fresh.json"
~~~

The registered test asks for independently checked integrated comparisons and weight sensitivity. It does not require production adoption. This verdict covers the four finite type-to-execution-to-publication implementations and the negative answer about ranking with present evidence.

```research-verdict
{
  "study": "synthesis-candidate-comparison",
  "criterion": "c2",
  "protocol": {"commit": "27e53155c56ad0c1c14a1c1f4153c3c02f4f99d0", "path": "research/research-management/planning-and-synthesis/TYPED-PROFILES-02/protocol.json"},
  "observations": [
    "research/research-management/planning-and-synthesis/TYPED-PROFILES-02/census.json",
    "research/research-management/planning-and-synthesis/TYPED-PROFILES-02/receiver.jsonl",
    "research/research-management/planning-and-synthesis/TYPED-PROFILES-02/raw-37.json",
    "research/research-management/planning-and-synthesis/TYPED-PROFILES-02/raw-91.json"
  ],
  "independent_check": "research/research-management/planning-and-synthesis/TYPED-PROFILES-02/audit.py",
  "controls": "Distinct typing refusals across profiles, independent process probes and mutations of semantic judgments, trace coverage and publication evidence.",
  "paired_analysis": "Eight paired inputs per workload, four balanced blocks in each of two seeds and all one-block deletions across nine settings.",
  "cost": "512 selections across 64 sweeps in 12743354331 ns. Canonical packet sizes coincide within each target. No failed runs.",
  "outcome": "All four finite integrated implementations agree on admitted bases. No stable sole leader. Missing dimensions withhold complete-vector ranking.",
  "limitations": "Closed source population, two ledger workloads, one host, process-local scheduling model, no general type soundness proof or production deployment."
}
```
