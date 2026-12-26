# OS-05-COST-01 — Live central and delegated lookup with route caching

Preregister [os-namespace-routing/c1](../README.md#os-05-namespaces-and-translators)
on PR #1098 at baseline `ee32cc11b15fea20464b47e2c35fa6a02d0aafe0`.
Publish this protocol, [inputs](cases.json), [binding](pin.py),
[Linux services](host.py) and [independent checker](check.py) together
before observations. Keep the existing test unchanged.

> Compare central and delegated lookup using two roots, active and
> passive translators, per-client remaps and cold and warm opens. Check
> routing, activation counts and lookup costs from an independent graph.

The [serial model](../OS-05-C1/REPORT.md) counted modeled messages.
[Activation V2](../OS-05-ACT-V2/REPORT.md) exercised shared startup
failure, cleanup and later reuse. This experiment measures live lookup
and route invalidation under serial demand. Does skipping resolution
on cache hits preserve results and save enough time to cover updates
and withdrawal of guest access? Neither a speedup nor a timing threshold
is required to answer c1.

## Processes and authority

Each arm starts fresh Unix sequenced-packet services. A coordinator
submits A and B as logical client principals. On a miss central V uses
one full-path table for both roots. Delegated A and B have separate
processes, consume the first component and return a target and suffix.
For hosts the delegated route continues through a local selector
consuming local and returning archive. The coordinator follows replies.
A hit skips routing and still opens the file. No remote network is used.

```mermaid
flowchart LR
    C[Coordinator] -->|central miss| V[Full path VFS]
    C -->|delegated miss| R[Client root]
    R -->|hosts via coordinator| H[Host selector]
    V -->|target via coordinator| T[Leaf]
    R -->|ordinary via coordinator| T
    H -->|archive via coordinator| T
    C -->|hit| T
    T -->|read-only descriptor| C
```

The active leaf processes are left, right, stock and custom. Passive
bindings direct, filtered and archive each authorize one local fork
on the first miss that needs the service. Only these three fixed roles
may start on demand, with one instance per arm and no retry. The parent
owns that budget. Children close inherited peer channels. No process
serves two arms. Require distinct live PIDs, matching ready packets,
exact serving PIDs, successful wait status for all children and removal
of the private directory. A delegated arm has at most ten children.

Leaf services open fixed private files read-only and pass the descriptors
via SCM_RIGHTS. Require F_GETFL access mode 0, exact positional read
and close before the next request. Interpreter and socket services
return identity records. No interpreter or network stack is executed.
Processes share UID 1000. Client names, guest credentials, update
authority and launch budgets are cooperative application rules.
There is no claim of confinement against a peer with the same UID.

## Ordered workload

One arm comprises five epochs with four intervening A-only updates.
The binding columns give the interpreter and socket service.

| Generation | A interpreter | A socket | A guest read |
|---|---|---|---|
| 0 | stock | direct | allow |
| 1 | custom | direct | allow |
| 2 | custom | filtered | allow |
| 3 | stock | filtered | allow |
| 4 | stock | direct | deny |

B keeps generation 0 throughout. The data roots yield ABC and XYZ
respectively. Both host paths yield local-archive. Every epoch runs
two passes over A then B, each in the four-path order in cases.json,
as member with read access. Then issue two A guest reads and one
A member write request for /data/report. Always reject writes. Require
EACCES after guest withdrawal even though the member route is hot.
Invalidate all A entries on each acknowledged update. Preserve B.
Use only positive routes keyed by client, generation, principal, access
and path. Store neither handles nor negative replies.

Each arm has 95 lookups and four updates. Per execution, run four
position-balanced blocks in the exact orders in cases.json. C and D
mean central and delegated, 0 bypasses the cache and 1 enables it.
This gives 16 arms, 1,520 lookup attempts and 64 updates per checkout.
Keep every observation including setup failures. A complete stream
has a header, 16 groups of setup, 99 operations and teardown, then
one directory cleanup receipt. No service crosses a block boundary.

## Cost and interpretation

Classify the first eight member lookups as cold. For each later epoch,
the first four A member lookups are invalidated. Other member reads are
warm, including B after A changes. These are route histories. A cold
route may reach an already active server. Separate guest, rights and
update rows. Report launches separately from route misses.

Count two application packets per completed RPC and one ready packet
per passive launch. Include launch readiness in the triggering request.
Account for active setup readiness separately. Shutdown by EOF adds
no application packets. CLOCK_MONOTONIC nanoseconds run from before
the cache probe or update through result validation work including
descriptor read and close or cache eviction. Include serialization,
in-memory event capture and scheduling. Exclude initial service setup,
printing the completed row and final shutdown. Preserve nested RPC
and launch intervals. The oracle independently checks interval order,
containment and subtraction. It cannot independently observe the clock.

For each run and block pair identical histories. Report count, hits,
passive launches, packets and elapsed totals by phase and arm. Compare
D minus C at each cache setting and cached minus bypass within each
topology. Use full 99-operation totals for the caching decision,
including invalidations, denied probes and generation 4 withdrawal.
Report all eight paired differences per comparison and their median
and range. Call caching consistently cheaper here only if every paired
elapsed difference is negative and packet totals decrease in every
pair. Otherwise report mixed or absent savings. No general speed
claim, independent-request confidence interval or inference beyond
these two local executions.

## Validation and rejection

The checker imports only the source binding. Its own path graph,
epoch enumeration and positive-route set predict each hop, suffix,
service, activation, hit, eviction, grant, denial, payload and packet
count. Compare both runs against the same graph. Require correct run
labels, increasing nonoverlapping execution intervals, all 3,040
lookups, all 128 updates and every setup and cleanup. Independently
recount the archived data before reporting. Reject correspondence
on any wrong route, stale access, inconsistent activation or cost.
An environment failure, timeout, incomplete stream or failed control
precludes a positive finding. Only full agreement and separate review
can support c1 in this scope. No c2 decision follows.

Require these 20 individual rejections on mutations of the first stream.
An unexpected exception cannot count as a rejection.

| Mutation | Reason |
|---|---|
| omit | coverage |
| duplicate | order |
| stale, wrong-run | source |
| arm | arm |
| root | request |
| wrong-result, rights, revocation | result |
| activation | activation |
| worker, host, old-generation | route |
| credential, warm | cache |
| eviction | invalidate |
| cost | elapsed |
| clock | clock |
| extra | extra |
| exit | cleanup |

## After publication

Metadata preflight found Linux 6.18.64 x86_64, UID 1000, system Python
3.13.5 with the digest in cases.json, descriptor limits 16,384,
SOCK_SEQPACKET, fork and CLOCK_MONOTONIC with nominal 1 ns resolution.
[Prior paired transfers](../CQ-LEASE-01/REPORT.md) exercised descriptor
passing on that interpreter. Require this platform and at least 64
permitted descriptors. Keep limits and permissions unchanged.

Confirm R is the full published registration SHA reachable on PR #1098.
Use two clean detached worktrees at R and an empty absolute OUT directory
on /workspace/scratch. Run from this experiment directory in each tree.
Use one local machine without reboot. Run once per command in order,
without network, retries, paid runners or fallback. Parent packet timeout
is five seconds and worker idle timeout ten seconds. Budget 45 seconds
per host command, 30 seconds for checking and 32 MiB for evidence.
Stop on any nonzero exit. Keep original bytes, diagnostics, elapsed
times, commands, digests, exits and partial evidence.

```sh
timeout -k 2s 45s /usr/bin/python3 -B host.py "$R" first > "$OUT/first.jsonl" 2> "$OUT/first.stderr"
# Switch to the second worktree at R.
timeout -k 2s 45s /usr/bin/python3 -B host.py "$R" clean > "$OUT/clean.jsonl" 2> "$OUT/clean.stderr"
timeout -k 2s 30s /usr/bin/python3 -B check.py "$R" "$OUT/first.jsonl" "$OUT/clean.jsonl" > "$OUT/checks.jsonl" 2> "$OUT/check.stderr"
```

This does not test launch-owner cancellation, general concurrency,
kernel-enforced quotas, live-handle revocation, a full network stack,
LLMLang integration, seL4 or [ADR-084](../../../../../draft/adr/084-sel4-x64-end-to-end-verification.md)
proofs. Owner cancellation during startup remains a separate follow-up
to Activation V2.
