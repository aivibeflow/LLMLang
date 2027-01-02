# RT-38 OS-05 · Review of translator routing and lookup costs

**Decision.** Mark `os-namespace-routing/c1` met for the registered
serial Linux comparison. Together with the existing [c2 review](../OS-05-LIVE-01/REVIEW.md)
this completes the two registered questions. Neither topology met
the separate threshold for consistently cheaper caching. The comparison
remains informative because the [protocol](protocol.md) required
accounting for all costs and outcomes regardless of timing direction.

## Evidence reviewed

The published registration `2d39b2d52a74862890b31a5c8e3a61b14f2d16fc`
precedes the [results](REPORT.md) at
`98bb5c2cd1192b866853f7a2d4601c668b008848`. The [first](raw/first.jsonl)
and [clean](raw/clean.jsonl) observations came from separate clean
checkouts of the registration. This review used the published archive
without rerunning services or changing the registered test. The
[run record](raw/run.json) preserves all three commands, timings,
stream hashes and zero exits. No attempts were excluded or retried.

| Requirement | Check and decision |
|---|---|
| Central and delegated lookup in two roots | The [host](host.py) used a full-path VFS or separate root processes. The [checker](check.py) reconstructed the routes from its own graph and matched every hop, including the delegated local host selector. A and B data reads returned ABC and XYZ. |
| Active and passive translators | Setup accounted for 192 active processes. Each of 32 histories launched direct, archive and filtered exactly once on demand. The checker matched all 96 launches to live PIDs and all 288 exits to successful teardown. |
| Per-client remaps | Four updates per history changed A's interpreter and socket bindings and withdrew guest access. B retained generation zero. The 128 updates and 320 cache evictions agreed with the graph. Of 3,040 lookups, 2,816 returned read-only descriptors and 224 returned EACCES, including 64 withdrawn guest requests. |
| Cold and warm costs | The [phase table](REPORT.md#phase-totals) covers 256 cold, 1,792 warm and 512 invalidated reads plus 320 guest and 160 rights probes. Each cached topology served all 448 warm reads from cached routes while still opening fresh descriptors. |
| Independent check | The reference derived the ordered requests, expected suffixes, grants, hits, evictions and activation costs independently of the host. It checked nested clock intervals and all 32 arm totals. The [receipts](raw/checks.jsonl) include all 20 required mutation rejections, including missing, duplicate, stale, wrong-root and altered-result evidence. |

## Archive verification and interpretation

From this directory the following [archive recount](recount.py)
verified the stream and source hashes, grouped operations by position
and compared the packet and clock arithmetic with the checker receipts.
It imports neither the producer nor the graph checker. The columns
are mode, phase, operations, hits, passive starts, packets and ns.
C and D mean central and delegated. 0 bypasses the cache and 1 uses it.

```sh
/usr/bin/python3 -B recount.py | grep -E ' all |^C1 - C0|^D1 - D0'
```

```text
| C0 | all | 792 | 0 | 24 | 3016 | 705232302 |
| D0 | all | 792 | 0 | 24 | 3336 | 1093445585 |
| C1 | all | 792 | 480 | 24 | 2056 | 655458026 |
| D1 | all | 792 | 480 | 24 | 2152 | 657059911 |
C1 - C0 packets [-120, -120, -120, -120, -120, -120, -120, -120] -120.0 -120 -120
C1 - C0 ns [-33701871, 8052408, -2004264, -32673170, -1283489, -648681, 8760635, 3724156] -966085.0 -33701871 8760635
D1 - D0 packets [-148, -148, -148, -148, -148, -148, -148, -148] -148.0 -148 -148
D1 - D0 ns [-78500010, -102836958, -23966365, 4806985, -16055602, -54512904, -86571983, -78748837] -66506457.0 -102836958 4806985
```

Each pair matches the same 99 operations in one block and checkout.
The [paired differences](REPORT.md#paired-differences) include all
updates, invalidations and denials. Caching saved packets in every
pair but saved time in only five central and seven delegated pairs
out of eight each. Delegation added 40 packets per history without
caching and 12 with caching. Total measured operation intervals were
3,111,195,824 ns. The two host commands and audit took 4,957,497,032 ns
including startup, teardown and trace handling.

The reference and recount rely on the same observed messages and
clock. These serial blocks share one host and a fixed workload. Logical
clients share one Linux UID. Identity files stand in for interpreter
and network services. The verdict covers no isolation or performance
guarantee. Follow up by cancelling the launch owner before readiness
and checking the waiting client and child cleanup, then measure
concurrent demand separately. LLMLang and seL4 kernel integration
and [ADR-084](../../../../../draft/adr/084-sel4-x64-end-to-end-verification.md)
proofs remain separate work.

```research-verdict
{
  "study": "os-namespace-routing",
  "criterion": "c1",
  "protocol": {"commit": "2d39b2d52a74862890b31a5c8e3a61b14f2d16fc", "path": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-05-COST-01/protocol.md"},
  "observations": [
    "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-05-COST-01/raw/first.jsonl",
    "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-05-COST-01/raw/clean.jsonl"
  ],
  "independent_check": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-05-COST-01/check.py",
  "controls": "All 20 mutations were rejected for the prescribed reasons. Checks included altered routes, stale generations, incorrect activations, cache hits, timing and failed cleanup.",
  "paired_analysis": "Eight matched blocks per comparison charged all 99 operations. Caching saved 120 central and 148 delegated packets in every pair. Time decreased in five central and seven delegated pairs.",
  "cost": "All 3040 lookups and 128 updates contributed 3111195824 ns of operation intervals. Both host commands and the audit took 4957497032 ns with no exclusions or retries.",
  "outcome": "The independent graph matched both roots, per-client remaps, active services, 96 passive launches and cold, warm and invalidated lookup costs. Neither topology achieved consistent elapsed savings.",
  "limitations": "Serial Linux process fixtures with logical principals sharing a UID and one host clock. Owner cancellation, concurrent timing, LLMLang and seL4 integration remain separate work."
}
```
