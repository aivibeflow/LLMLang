# U135 proc-stat enumeration budget amendment

**Registration** — `unified-spg-scale`, criterion `c1` in the [research registry](../../../research-management/registry/stage-4.json).

**Status** — Protocol change for a future control retry and migration-only campaign. Publish this amendment and a separately reviewed implementation before collecting any new controls or workload observations. The [measurement protocol](protocol.md), the [first helper-discovery protocol](helper-discovery-protocol.md), and the recorded first campaign retain their original scope.

The first `proc-stat` control attempt used implementation `41d95b62` and the helper-discovery protocol at `f342682f6afb8a8f84a28a97fc9e5b262611ce33`. All six helper sweeps stopped during enumeration. Three reached 256 numeric process entries and three exhausted the 4 ms cap. They emitted zero helper readings. The controls rejected the attempt before any migration workload ran. The [raw journal](stage-rss-data/helper-initial-controls.json) preserves the original cap profile.

A subsequent capability check read only the numeric `stat` index, without role checks, RSS or workload runs. It found 571 readable numeric process entries among 622 directory entries. Three index passes using separate PID directory handles took 10.1–11.5 ms. Three passes reading `PID/stat` directly relative to a held `/proc` directory took 4.4–6.0 ms. These aggregate timings inform the budget and do not measure helper-discovery accuracy or workload overhead.

| Limit | First attempt | Retry |
| --- | ---: | ---: |
| Numeric process entries per sweep | 256 | 768 |
| Elapsed time per sweep | 4 ms | 12 ms |

Keep the previously registered caps of 1,024 directory entries, 16 ancestry edges, and 16 candidate leaves. Keep the 10 ms helper and 2 ms test-PID target periods. A sweep can overrun a target period. The observer must retain missed-deadline and cap counts and skip expired deadlines. A capped enumeration still yields no helper readings, and samples must complete within the registered sweep budget. The existing 180-second attempt, 30-minute campaign, disk and retention limits stay in force.

For the transient index only, open each numeric `PID/stat` directly relative to the held `/proc` directory. Validate the encoded PID and retain only the PID, parent PID and start ticks in memory. The index is still a discovery hint. Continue to hold individual proc directory handles for the full candidate ancestry and recheck the chain and exact verifier role before and after each RSS read. The attribution, command-line privacy and evidence retention rules from the original helper-discovery protocol continue to apply. This change avoids one directory open at each index entry and does not change the read path for attributed RSS.

The raw journals must identify the applicable cap profile by the exact protocol revision and include the applied limits. The independent checker must replay the failed profile under its own historical limits and reject a profile or cap substitution. A new campaign requires the amended controls to pass under the new profile. Rerun all registered controls, including the same-executable off-tree decoy and the synthetic enumeration-limit and ancestry failures. Keep the failed control journal and any failed retries. If the new limits do not let the controls distinguish the helper and decoy, stop before the workload. Preserve the migration-only fixture sizes, order and reporting criteria from the first helper-discovery protocol.
