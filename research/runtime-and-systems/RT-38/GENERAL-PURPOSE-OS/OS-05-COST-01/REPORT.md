# OS-05-COST-01 — Linux route caching reduced traffic with mixed elapsed costs

The [registered comparison](protocol.md) passed its routing and accounting
checks on both clean checkouts. **Caching saved packets in every pair.**
It reduced the full history's elapsed time in five of eight central pairs
and seven of eight delegated pairs. Neither topology met the prespecified
requirement for consistently lower elapsed cost. Keep
[os-namespace-routing/c1](../README.md#os-05-namespaces-and-translators)
open for independent review. No change to c2.

## Execution and provenance

Both clean detached checkouts used the published PR #1098 head
`2d39b2d52a74862890b31a5c8e3a61b14f2d16fc`, experiment tree
`0e625d1af57b725623b53778e501e1ba98715b1e`. The [source check](pin.py)
bound the [roster](cases.json), protocol and programs to that revision.
Linux 6.18.64 x86_64, UID 1000, /usr/bin/python3 3.13.5 and descriptor
limits 16,384 were unchanged. The [first](raw/first.jsonl) and
[clean](raw/clean.jsonl) streams are original bytes. Each contains
1,618 lines including setup and teardown. No retries or exclusions.

| Command | Exit | Elapsed ns | Diagnostics |
|---|---:|---:|---|
| First host | 0 | 2,303,589,819 | [Empty](raw/first.stderr) |
| Clean host | 0 | 2,155,958,554 | [Empty](raw/clean.stderr) |
| Independent checker | 0 | 497,948,659 | [Empty](raw/check.stderr) |

[Run metadata](raw/run.json) records command lines, directories and
SHA-256 hashes. Command times include setup, logging and teardown.
Lookup intervals below exclude those costs and include on-demand starts.

## Criterion-to-evidence map

| c1 requirement | Observation and check |
|---|---|
| Central and delegated lookup with two roots | In each of 32 arms, V or separate A and B servers handled misses. A data reads returned ABC and B returned XYZ. Delegated host misses traversed a selector. The [independent graph](check.py) matched every request, suffix, serving PID and result. |
| Active and passive translators | Setup logged 192 active process readiness packets. Every arm launched direct, archive and filtered once each on demand, in that order. All 288 children reported zero exit status and both private directories were removed. |
| Per-client remaps | A progressed through stock/direct, custom/direct, custom/filtered, stock/filtered and stock/direct with guest access withdrawn. B kept its initial generation. All 128 updates were acknowledged. Cached arms evicted 320 A routes in total and retained B routes. |
| Cold, warm and invalidated opens | The phase table accounts for 256 cold, 1,792 warm and 512 invalidated member reads. The 320 guest and 160 write probes add up to 3,040 lookups. Of these, 2,816 returned read-only file descriptors and 224 returned EACCES, including 64 guest denials after withdrawal. |
| Independent activation and cost accounting | [Checker output](raw/checks.jsonl) covers 32 arm totals and all 20 expected mutation rejections. [Archive recount](recount.py) independently grouped operation positions, counted recorded RPCs and launches, subtracted clock endpoints, checked both streams against the receipts and paired blocks. |

The [host](host.py) used separate Linux processes and private Unix
sockets. Each successful read opened a fresh file on the leaf, including
cache hits. The client inspected access flags, read the payload and
closed the descriptor. The route cache held no open descriptor.

```mermaid
flowchart LR
  Q[Client request] --> K{Positive route cached?}
  K -->|hit| L[Leaf process]
  K -->|miss| R[VFS or client root]
  R -->|delegated host path| S[Host selector]
  S --> L
  R -->|ordinary route| L
  R -->|denied| E[EACCES]
  L --> F[Read-only descriptor]
```

## Phase totals

C denotes central, D delegated, 0 bypass and 1 caching. Each row sums
eight histories. An RPC contributes two packets. Each passive launch
adds one readiness packet. Active setup readiness is separate.
Cold means the first member pass. Invalid means A's first pass after
each update. Warm includes subsequent B reads across A changes.
Elapsed values are sums of per-operation monotonic intervals in ns.

| Arm | Phase | Operations | Hits | Passive starts | Packets | Elapsed ns |
|---|---|---:|---:|---:|---:|---:|
| C0 | cold | 64 | 0 | 16 | 272 | 126040489 |
| C0 | warm | 448 | 0 | 0 | 1792 | 357660209 |
| C0 | invalid | 128 | 0 | 8 | 520 | 148961601 |
| C0 | guest | 80 | 0 | 0 | 288 | 54566967 |
| C0 | rights | 40 | 0 | 0 | 80 | 11010179 |
| C0 | update | 32 | 0 | 0 | 64 | 6992857 |
| C0 | all | 792 | 0 | 24 | 3016 | 705232302 |
| D0 | cold | 64 | 0 | 16 | 304 | 194719069 |
| D0 | warm | 448 | 0 | 0 | 2016 | 522610370 |
| D0 | invalid | 128 | 0 | 8 | 584 | 261655137 |
| D0 | guest | 80 | 0 | 0 | 288 | 91239088 |
| D0 | rights | 40 | 0 | 0 | 80 | 12644529 |
| D0 | update | 32 | 0 | 0 | 64 | 10577392 |
| D0 | all | 792 | 0 | 24 | 3336 | 1093445585 |
| C1 | cold | 64 | 0 | 16 | 272 | 181079754 |
| C1 | warm | 448 | 448 | 0 | 896 | 228965196 |
| C1 | invalid | 128 | 0 | 8 | 520 | 153959273 |
| C1 | guest | 80 | 32 | 0 | 224 | 63467088 |
| C1 | rights | 40 | 0 | 0 | 80 | 16075219 |
| C1 | update | 32 | 0 | 0 | 64 | 11911496 |
| C1 | all | 792 | 480 | 24 | 2056 | 655458026 |
| D1 | cold | 64 | 0 | 16 | 304 | 170777407 |
| D1 | warm | 448 | 448 | 0 | 896 | 238541527 |
| D1 | invalid | 128 | 0 | 8 | 584 | 169516625 |
| D1 | guest | 80 | 32 | 0 | 224 | 52158357 |
| D1 | rights | 40 | 0 | 0 | 80 | 12803116 |
| D1 | update | 32 | 0 | 0 | 64 | 13262879 |
| D1 | all | 792 | 480 | 24 | 2152 | 657059911 |

## Paired differences

Each comparison subtracts the second arm from the first across all 99
operations per history. This charges updates, guest withdrawal and
denials. Columns follow blocks 0–3 of the first run, then 0–3 of the
clean run. Negative means the first arm took less time. All times in ns.

| Comparison | First 0 | First 1 | First 2 | First 3 | Clean 0 | Clean 1 | Clean 2 | Clean 3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| D0 − C0 | 36971453 | 93779837 | 35280901 | -59008695 | 20167713 | 61031596 | 108361282 | 91629196 |
| D1 − C1 | -7826686 | -17109529 | 13318800 | -21528540 | 5395600 | 7167373 | 13028664 | 9156203 |
| C1 − C0 | -33701871 | 8052408 | -2004264 | -32673170 | -1283489 | -648681 | 8760635 | 3724156 |
| D1 − D0 | -78500010 | -102836958 | -23966365 | 4806985 | -16055602 | -54512904 | -86571983 | -78748837 |

| Comparison | Median ns | Minimum ns | Maximum ns | Packet difference in each of eight pairs |
|---|---:|---:|---:|---:|
| D0 − C0 | 49001524.5 | -59008695 | 108361282 | +40 |
| D1 − C1 | 6281486.5 | -21528540 | 13318800 | +12 |
| C1 − C0 | -966085 | -33701871 | 8760635 | -120 |
| D1 − D0 | -66506457 | -102836958 | 4806985 | -148 |

Without caching, the delegated selector added one RPC on 20 archive
lookups per history. With caching, only six archive lookups missed.
The 60 hits per cached arm avoided 120 root packets and, for delegation,
28 further selector packets. Both topologies still launched all three
passive processes. The observations support reducing traffic under this
schedule. They give no basis for a general speed recommendation.

## Reproduction and limits

For an archive-only check run `/usr/bin/python3 -B recount.py` here.
It uses no service or recorded checker code. For a fresh experiment
follow the [registered commands](protocol.md#after-publication) at the
published revision in two separate clean trees with an empty output
directory. The checker can also inspect the two stored JSONL files
from a clean tree at the registration SHA using their absolute paths.
PIDs and times are run-specific.

The graph and the recount rely on the captured observations and host
clock. Application packets omit kernel internals. These block pairs
share a machine and fixed request history. The experiment tests serial
demand and logical principals on one UID. Interpreter and socket names
select identity files. No actual network service, untrusted-client
isolation, open-handle revocation, LLMLang kernel or seL4 proof follows.
[Earlier shared activation](../OS-05-ACT-V2/REPORT.md) tested a forced
failure schedule. Cancellation of the launch owner before readiness
and concurrent timing remain separate questions.
