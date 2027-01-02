# RT-38 OS-05 · Live namespace routes and retained Linux descriptors

**Study** `os-namespace-routing/c2` · OS-05-LIVE-01 · 2026-12-26

**All 104 requests matched the finite reference.** Rebinding A changed
subsequent lookup and preserved access through earlier descriptors.
Neither the other root nor its open objects changed. All 15 archive
mutations were rejected. The registered resolver comparison supports
c2 within this scope. Its status stays open pending independent review.
No change to c1, the plan checkbox or any ADR.

## Baseline and execution

Before collecting data, the fetched PR #1098 head was
`e31d62ba2a4df250f499d735aed9a9170d9e240a`. Its tree
`1c7f4bb5339498de692432f7a6ec5287174c80dd` matched the prepared
registration. Two clean detached worktrees ran the same
[protocol](protocol.md), [graph](graph.json), [runner](run.py) and
[reference](audit.py). The [setup receipt](setup.json) and both trace
headers identify Linux 6.18.64 x86-64 and CPython 3.12.16. No amendment,
retry, external service or host namespace change.

In each run, two client processes used separate Unix socket pairs. The
broker matched kernel-supplied sender credentials to each assigned peer.
One process served all nodes in the central arm. In the delegated arm,
five processes served root, subdirectory, store and two redirect nodes.
The broker tracked the virtual directory stack, relayed messages and sent
actual Linux descriptors using SCM_RIGHTS. Only private fixture files
were opened. The earlier [Linux study](../OS-05-C2/REPORT.md) tested a
filesystem rename. This experiment changes a virtual binding generation.

## c2 evidence by requirement

> Exercise cyclic delegation, parent traversal, symlinks, denied access and rebinding while a file is open. Compare old and new handles, rights and errors with a reference resolver.

The same request indices apply to [first](raw/first.jsonl) and
[clean](raw/clean.jsonl). For index i use one-based line 3+i for central
or 31+i for delegated. Lines 2 and 30 identify processes and file objects.
Lines 29 and 57 record shutdown.

| Requirement | Indices in each arm | Observation in all four arms |
| --- | --- | --- |
| Cyclic delegation | 8, 21 | Root delegated to left, then right, then back toward left. Resolution returned ELOOP after three service hops, before and after rebinding. |
| Parent traversal | 3, 4, 7, 23 | A local parent reached A0. Direct ascent above root and both link-mediated ascents stopped with EXDEV. |
| Symlinks | 5, 6, 9, 13, 18–20 | Relative and absolute targets stayed in the issuing root. The self-link yielded ELOOP after one hop. A's relative link reached A0 before the cut and A1 afterward. |
| Denied access and errors | 2, 10–12, 15, 22, 24 | B's write request, both policy denials and A's new write request yielded EACCES. A missing entry gave ENOENT. Two excessive grants gave EPERM. No refusal added a handle. |
| Rebind with live handles | 0, 1, 14–17, 25 | Only A advanced to generation 1 at 14. A retained its writable A0 and acquired read-only A1. B's old and new descriptors both named B0. |
| Compare rights and identity | All 26 | Every issuing client's retained handles matched the expected device, inode, bytes, access mode and same-byte write outcome. The reference checked every hop, suffix, principal, generation, grant and terminal response. |

For example, [first delegated request 16](raw/first.jsonl#L47) shows
device 65040 with old inode 730434, bytes ABC, mode 2 and a one-byte
write. The new inode 730435 returned DEF, mode 0 and EBADF on write.
[Clean delegated request 16](raw/clean.jsonl#L47) repeats the distinction
with inodes 730438 and 730439. The reference compares each identity to
its own arm inventory. It never assumes inode equality across runs.

Each arm recorded 12 successful opens, four EACCES, three EXDEV, three
ELOOP, two EPERM, one ENOENT and one rebind. Across four arms that is
48 descriptor transfers, 52 refusals, four rebindings and 388 retained
handle observations. All 48 handle IDs appear in the respective close
inventories. All eight clients and twelve service processes exited zero.

## Independent check and cost

The [reference resolver](audit.py) uses an explicit finite expansion of
each path rather than the live stack traversal. It calculates the cut at
14 and the rights and object ledger separately. It imports no runner
logic. The [audit output](raw/audit.stdout) records matched decisions and
all 15 rejected first-trace mutations, including stale generation, altered
credential, shortened cycle, changed link, excess rights, retargeting,
write outcome, omission, duplication, order, subject, verdict, parent
error, input pin and missing close. The input schedule and host trace
remain trusted. Rejection of altered archives checks the oracle only.

| Command receipt | Exit | Seconds | Limit |
| --- | ---: | ---: | ---: |
| [First](raw/first-invocation.json) | 0 | 1.056808932 | 60 |
| [Clean](raw/clean-invocation.json) | 0 | 0.896052089 | 60 |
| [Audit](raw/audit-invocation.json) | 0 | 0.117729865 | 30 |

Total elapsed command time was 2.070590886 seconds. Each arm used 53
service request/reply pairs. Median resolution time over its 25 lookups
excluding rebind was 362755 ns central and 345560 ns delegated on first,
352625 ns and 563292 ns on clean. This interval excludes opening and
client I/O. No comparative speed inference follows from this fixed order.

For a new reproduction follow the [registered commands](protocol.md#budget-and-acceptance).
For archive review from this directory use the following command with
assertions enabled and compare stdout with the recorded audit output.

```sh
python3 -B audit.py e31d62ba2a4df250f499d735aed9a9170d9e240a raw/first.jsonl raw/clean.jsonl
```

## Limits and decision

The rule concerns this resolver and its observable handle semantics.
Clients have different PIDs and endpoints but share UID 1000. The broker
is trusted. Error labels for routing are application outcomes. EBADF
comes from Linux positional writes. The virtual graph uses readlink and
never asks Linux to follow client paths. This does not demonstrate
different-user isolation, explicit revocation, a general filesystem
resolver, concurrent activation, LLMLang or seL4 execution, or any
[X64 verification gate](../../RT-38-SEL4-X64-END-TO-END.md). Independent
review should compare the two inventories and the old and new grants at
indices 14–17 against the graph before deciding c2. A wrong object, stale
right, lost handle or wrong error would falsify the bounded conclusion.
