# RT-26 — Hosted socket attribution across migration and delegation

In 32 Linux processes the host attributed 288 worker intervals and
96 delegated intervals to 96 movable invocations. In all 20 denied
starts the queued socket retained all 1063 bytes. Dropping an already
read result reduced logical delivery by 1553 bytes in each of four
discard cases, with no change to stream consumption.

This supports using the [stream grant counters](../../../../draft/build/read-executor/README.md)
for the tested host adapter in T08/T10/T13. The [earlier trial](../HOSTED-SHARED-DELIVERY-01/REPORT.md)
checked shared delivery. This trial also checked live provider authority,
worker placement and buffer coverage. [Criterion c3](../../../research-management/registry/stage-5.json)
remains open across providers. No change to ADR-056 or ADR-057.

## What the socket parent and forwarding probes saw

The [protocol sequence](protocol.md#frozen-experiment) fixes the two
blocked reads, the queued third job and the order of release. Each arm
ran once per client in each of two opposite orders. All four observations
per arm agreed on decisions and byte counts. Values below are per process.

| Arm | Cases | Queued B decision | Delivered bytes | Dequeued bytes | Peak registered capacity by grant, bytes |
| --- | ---: | --- | ---: | ---: | --- |
| Normal | 4 | Granted | 3527 | 3527 | 57344 |
| Cancel and claim | 4 | Granted | 3527 | 3527 | 57344 |
| Cancel and discard | 4 | Granted | 1974 | 3527 | 57344 |
| Memory | 4 | Staging | 2464 | 2464 | 49152 |
| Transport | 4 | Transport | 2464 | 2464 | 49152 |
| Revoke | 4 | Revoked | 2464 | 2464 | 49152 |
| Expiry | 4 | Expired | 2464 | 2464 | 49152 |
| Rate | 4 | Rate | 2464 | 2464 | 32768 and 16384 |

The parent sampled queue depths at both barriers and exit. All 28
cancellation acknowledgments left A's reservation in place. Across
all arms 91604 bytes were dequeued and 85392 delivered. The difference
is exactly four discarded A results. B ran on C's freed worker in
32/32 processes. Each task migrated and had two suspensions and one
cleanup. Process case, grant generation, invocation and slot together
identify a record. Grant numbers recur in fresh processes.

## Coverage and costs

The two groupings below partition the same events. Each row sums
individual readings across processes. Sampled and resident byte totals
coincided in each row. Capacity sums describe repeated allocations.

| Group | Jobs | Reads | Task CPU ns | Provider CPU ns | Inclusive ns | Initialized and capacity bytes | Sampled and resident bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A, slot 0 | 32 | 32 | 2840930 | 1350322 | 4191252 | 1048576 | 917504 |
| C, slot 1 | 32 | 32 | 358028 | 1659357 | 2017385 | 524288 | 393216 |
| B, slot 2 | 32 | 12 | 41452 | 115422 | 156874 | 294912 | 245760 |
| Main grant | 92 | 72 | 3197498 | 3002359 | 6199857 | 1802240 | 1507328 |
| Spare grant | 4 | 4 | 42912 | 122742 | 165654 | 65536 | 49152 |
| Overall | 96 | 76 | 3240410 | 3125101 | 6365511 | 1867776 | 1556480 |

No required clock or buffer sample was missing. The 76 buffers excluded
311296 boundary bytes from sampling. In the 16 probed clients, all 38
successful reads had a separate earlier sample and a matching witness
of the provider's actual mincore output. The 10 denied jobs in these
clients made no watched read. Plain clients had no linked probes.
The linked observer shares the kernel and process with the runtime.
Neither samples nor repeated page counts establish continuous residency,
unique physical pages or process RSS.

The [authority table](protocol.md#attribution-authority-and-limits)
limits zero excess to covered logical delivery, reserved staging and
stream dequeue under their serialized checks. Revocation, spacing and
expiry apply at start, with no completion deadline. CPU brackets omit
owner work and scheduler activity outside the recorded intervals.
There is no finite CPU, virtual memory or residency enforcement bound.
One workload with repeated controls supports no population or speed
inference. The next gate is to trace an ordinary published stdlib read
through its own provider admission and settlement using independent
descriptor observations. The optional Unix stream path does not cover
that route, arbitrary raw reads or other providers.

## Reproduction and provenance

The coordinator verified publication before the single authorized series.
[Preflight](preflight.json) records the shared wave-3 ref, ancestry and
14 SHA-256 checks against the original and replayed registrations.
[Amendment 3](protocol.md) fixed PIN
`31c54d8cc96ca4ebf829cd887995b9e169d557a3`, tree
`58162df6f36b60615bb43a94d25c85367278181a`.
The clean detached checkout used Linux x86-64, 4096-byte pages,
Rust/Cargo 1.85.1, Python 3.12.14, GCC 14.2 and GNU ld 2.44.
[Raw observations](raw.json) retain exact inputs, four artifact digests
before and after, commands and individual intervals. The release
libllmlang_read_executor.rlib SHA-256 was
`2a23c802bd237cf9382ea05ce88f87f4a9f540de6a6c208a787299e28051f43b`.

The [runner](run-receipt.json) and [checker](audit-receipt.json) exited
zero in 24138646359 and 57223168 ns respectively. Combined outer
elapsed time was 24195869527 ns. Internal setup took 3166646785 ns,
the 32 client intervals summed to 20891000644 ns and ranged from
1426422 to 5207367350 ns. No failures, retries or exclusions.
The [independent audit](audit.json) retained every task subtotal and
rejected all 27 registered alterations. To check saved observations
without launching clients, run the following from the result checkout
with the registration commit available locally.

~~~sh
d=research/runtime-and-systems/RT-26/HOSTED-ATTRIBUTION-01
python3 -B "$d/audit.py" 31c54d8cc96ca4ebf829cd887995b9e169d557a3 "$d/raw.json" | cmp - "$d/audit.json"
~~~
