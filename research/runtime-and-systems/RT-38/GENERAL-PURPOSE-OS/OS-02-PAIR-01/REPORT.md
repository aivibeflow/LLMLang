# OS-02-PAIR-01 — Both allocator arms completed but the pressure control stopped the audit

**Inconclusive. No allocator selected.** One authorized PC99 boot produced
120 receipts. The guest finished both arms and the registered checker
accepted the unmodified trace before rejecting four altered copies.
It then selected a kernel diagnostic while preparing control five.
The [protocol](protocol.md) requires all eleven controls. The remaining
seven have no verdict. [OS-02](../README.md#os-02-components-and-resources)
`os-resource-domains/c1` and `c2` remain open.

## Scope and chronology

The prior [VKA sibling lookup](../OS-02-VKA/REPORT.md) used two separate
allocations. Here the [service allocator](paired.c) held one 16 KiB VKA
untyped across a central arm followed by a delegated arm. The question was
whether a replacement could obtain a page after a partial construction
rolled back while a sibling retained two frames. This one pair is separate
from the [earlier one-task series](../OS-02-ALLOC-02/protocol.md).

The isolated branch descends from wave-3
`456343066988e71884c622016fc0dac9acfaefbe`, through development
`c3b3ad94ce9b079079036fe7c668f70fabdb9873` and published protocol
`2bb5538c602ecc602fac3379c267ef919b2d3518`, tree
`ade7a2733648bd6e0dc026f16e8c67f809fa18a8`.
[Seven-file manifest](raw/manifest.json) SHA-256
`ca5b8e18802724941eb6af76789129c9e7136526b1f507b548110bf1d948ab1d`.

On 2026-12-26 the coordinator reported owner authorization at 21:12:49 UTC
to continue the existing wave under the transitional exception. The worker
recorded the [coordinator's exact one-boot approval](raw/approval.json)
at 21:14:18 UTC, the first worker clock check after receipt. This is
not a canonical journal event. A redundant [remote lookup](raw/lookup.txt)
returned HTTP 503 before any registered command. Subsequent read-only
checks confirmed the published pin. [Preflight](raw/preflight.json)
at 21:15:16 UTC verified that tip, clean detached checkout, parent, tree,
manifest, package hashes, 16,442,376,192 available bytes after the cgroup
limit and 30,260,396,032 free disk bytes. The [preparation](raw/prepare.stdout)
matched the [pinned inputs](pins.json), including the new driver selector
and embedded ELF. One registered attempt of one, no change or retry.

## Guest observations only

The [serial log](raw/serial.log.gz) contains 11,605 bytes. Nineteen
startup allocation messages preceded the suite. The suite reported three
passes including two framework checks. All three nonzero PAIR replies were
seL4_NotEnoughMemory (10) with zero bytes left. There were no missing arms.

| Recorded event | Central, first | Delegated, second |
| --- | ---: | ---: |
| Receipts | 53 | 67 |
| Sibling frames held | 2 | 2 |
| Partial service pages granted of 3 | 2 | 2 |
| Replacement pages granted of 1 | 0 | 1 |
| Sibling addresses reread after replacement cleanup | 2 | 2 |
| Original addresses refilled simultaneously after teardown | 4 | 4 |

Both arms used parent slot 114 and cookie 5147712. At pressure, four
4 KiB frames consumed the reservation, with five requested child frame
slots. Delegation added two 8 KiB regions backed by that same allocation,
using parent slots 5351 and 5350 and one child untyped slot per live
service. The third request failed at child slot 10 centrally and 11
locally. Central cancelled slots 8 and 9 in CNode 2073. Delegated
revoked region 5350 for CNode 6516. Both helpers then closed.

The central replacement in CNode 3941 received error 10. The delegated
replacement in CNode 8165 received and reread address 14934016. The raw
difference is one page for this pair. Both siblings reread 14925824 and
14929920. Both arms then created frames at 14925824, 14929920, 14934016
and 14938112 before deleting any of those refill caps. Each arm returned
its four refill slots. The delegated arm also returned both partition
slots. The additional final slot release and cookie return cover the
single original reservation. A void callback records return of control
only. The observations do not independently certify physical reclamation.

## Audit failure and decision boundary

The [audit](audit.py) checked identity and termination and ran its
[ledger](ledger.py) before entering controls. The [stdout](raw/audit.stdout)
records rejection of omission, duplication, reversed cancels and changed
policy. For the false pressure success edit, audit.py added two to the
first central generation 2 line index. Lines 233 and 234 held successes.
Line 235 contained the kernel's insufficient-memory diagnostic. The
third receipt followed at line 236. The [traceback](raw/audit.stderr)
shows that the guard requiring field 6 to be 10 failed **before mutation**.
This was neither a rejection nor acceptance of a pressure edit.

```mermaid
flowchart LR
  A[One boot] --> B[Both arms and marker]
  B --> C[Original ledger accepted]
  C --> D[Four controls rejected]
  D --> E[Diagnostic selected before pressure edit]
  E --> F[Seven verdicts missing]
  F --> G[No policy decision]
```

Wrong revoke target, wrong owner, changed sibling address, changed reuse
address, changed final cookie and reversed suite verdict never ran. No
checker edits or substitute controls were applied. A future separately
authorized protocol should locate the unique matching operation by arm,
generation, requested slot and reply among parsed receipts, preserving
diagnostics in the raw trace. This failure cannot be repaired retroactively.
Fixed order, one boot and trusted child and host reporting also limit the
result. No inference about physical performance, isolation, zeroed data,
LLMLang or general allocator superiority follows.

## Cost and offline reproduction

| [Command](raw/commands.jsonl) | Deadline (s) | Exit | Host elapsed (ns) |
| --- | ---: | ---: | ---: |
| prepare.py | 30 | 0 | 654203314 |
| collect.py | 155 | 0 | 15888773321 |
| audit.py | 30 | 1 | 330157884 |

The three registered commands took 16,873,134,519 ns together, including
the failed audit. [QEMU](raw/identity.json) used one TCG CPU and no NIC.
The [marker stop](raw/stop.json) interval of 15,447,734,519 ns is included
in collection. [Termination](raw/stderr.log) was requested by the collector.
These are budget records only.

Run `/usr/bin/python3 -B recount.py` here to verify [original byte hashes](raw/SHA256SUMS)
after decompression, compare the manifest to source, recount the recorded
observations and locate the failure. [Recount](recount.py) neither reruns
the audit nor supplies missing controls. The [recording wrapper](raw/record.py.txt)
is archival only. Empty command streams are retained.
