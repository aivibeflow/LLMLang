# Caller-managed prepare and retention at a provider boundary

- **Registry study** `type-provider-composition/c2`
- **Experiment** `MANAGED-PREPARE-RETAIN-01`
- **Evidence** Ordinary authoring, publication, and native O0/O3 comparisons
- **Status** Bounded caller lifecycle and provider syntax completed; criterion remains open
- **Baseline** [Pinned revision](MANAGED-PREPARE-RETAIN-01/baseline)

## Question and method

The [nominal managed handoff](RT-04-NOMINAL-MANAGED-HANDOFF.md) consumed the original owner before attempting candidate admission. Here the caller keeps its original `Open` owner alive while attempting to admit a distinct `Settled` candidate. An admitted `Settled` requires the same total and a stronger credit floor. The caller explicitly consumes the old owner after the admission attempt returns, then consumes the successfully admitted new owner. The rejected branch has no new owner and still returns the scalar observed by consuming the original.

The [preregistered protocol](MANAGED-PREPARE-RETAIN-01/protocol.json) fixes two provider versions, rejection controls and expected values. Both versions retain the exact receiver declarations and projections from the earlier ordinary fixture and replace only a contracted scalar proposal provider, from two to three. The new carrier stays nominally distinct from the old carrier. The same [consumer text](MANAGED-PREPARE-RETAIN-01/bodies.json) is authored for each selected provider version. Its saved SPG graph must contain the exact rebound proposal and the otherwise fixed receiver call set. A scope test also attempts ordinary same-type forwarding through a local alias and through another provider. A different result, an absent exact provider edge, or either purported restriction admitting the unsupported body falsifies the scoped claim.

```mermaid
flowchart LR
    A[Open owner remains live] --> B[Read explicit receiver and compute proposal]
    B --> C[Try admitting distinct Settled record]
    C --> D[Consume original owner]
    D --> E{Admission succeeded?}
    E -->|No| F[Return old observation]
    E -->|Yes| G[Observe and consume newly admitted owner]
```

This lifecycle is an explicit caller sequence. The receiver provider syntax independently permits the exact direct return `return receiver` and rejects a local-alias return and delegated same-descriptor return under the ordinary check that requires direct return of the owned region parameter.

## Results and boundaries

| Selected proposal | Credit drift | Settled outcome | Observation |
| --- | ---: | --- | --- |
| 2 | 0 | Rejected by credit floor | Old consuming read remains 9 |
| 2 | 1 | Rejected by conserved total | Old consuming read remains 9 |
| 3 | 0 | Admitted | Old read 9, new debit 6, credit 7, final consuming read 6 |
| 3 | 1 | Rejected by conserved total | Old consuming read remains 9 |

Both optimizations and both seed replays agree. The proposal has a scalar result contract and two separately selected implementations. The whole managed consumer remains a runtime observation; ordinary publication reports `NO_OBLIGATIONS` on that consumer and native builds are `unchecked`. There is no demonstrated general provider forwarding, inferred provider effect, static proof of unique cross-owner transfer, or atomic change of the original owner into its replacement. The runtime branch instead demonstrates continued ownership of the original until candidate admission returns.

The initial runner used a batch-local contract reference after the batch and corrected it to the stored contract ID. A subsequent native build exposed that the scalar proposal call returns an ordinary checked `Result` in the generated consumer. The final checked-in source explicitly matches this return without weakening the admitted domain or altering the prepared candidate. The syntax amendment was recorded before the completed replay.

## Reproduce

Set the same prepared server, Boogie, Z3 and Rust environment as the [nominal experiment](RT-04-NOMINAL-MANAGED-HANDOFF.md#reproduction-and-limits). The [runner](MANAGED-PREPARE-RETAIN-01/check.py) checks source applicability and the pinned server SHA-256, and preserves the exact consumer source, callees and loaded artifact hashes in the [seed 37](MANAGED-PREPARE-RETAIN-01/replay-37.json) and [seed 91](MANAGED-PREPARE-RETAIN-01/replay-91.json) receipts. The categorical audit independently checks packed results, provider edges, and forwarding refusals. A chart would duplicate the four cases in the table. Hosted Mermaid rendering remains unverified.

```sh
study=research/language-design/RT-04/MANAGED-PREPARE-RETAIN-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json"
done
python3 -B "$study/audit.py" "$out/37.json" "$out/91.json"
```
