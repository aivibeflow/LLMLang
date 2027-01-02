# OS-05 · Live namespace lookup and retained descriptors

Preregistration for [os-namespace-routing/c2](../../../../research-management/registry/stage-6.json)
under [OS-05](../README.md#os-05-namespaces-and-translators).
Base `048eeec648449d1eecab1c3a95dacdfc5cdffb4d` on PR #1098.
No study observations. No product decision. [Earlier serial lookup](../OS-05-C1/REPORT.md)
covered activation and remaps. [Earlier retained opens](../OS-05-C2/REPORT.md)
used Linux names without live delegation. This is the latter report's
requested live resolver comparison, independent of the activation trials.

**Question.** Exercise cyclic delegation, parent traversal, symlinks, denied
access and rebinding while a file is open. Compare old and new handles,
rights and errors with a reference resolver. Do both process topologies
satisfy this entire rule on the fixed graph?

## Environment and trust

Before registration, one [empty-channel check](setup_check.py) on
`26abe094646dd6d497e796943bb6be478c356d35` passed with exit 0.
[Receipt](setup.json) pins Linux, architecture, effective UID, CPython
and executable hash. This check only exchanged a readiness message and
an empty file descriptor with one child. No graph operation ran. Setup
command from this directory was equivalent to

```sh
TMPDIR=/workspace/scratch timeout -k 2s 15s python3 -B setup_check.py
```

Trust the Linux host, CPython, trace capture and broker. Two distinct
live client processes use distinct socket pairs and Linux SCM_CREDENTIALS.
A and B are application principals bound to the peer process and endpoint.
They share a Unix UID. No claim of different Unix users, adversarial
isolation, kernel confinement, LLMLang implementation, seL4 proof or
[ADR-084](../../../../../draft/adr/084-sel4-x64-end-to-end-verification.md) acceptance.
No SPG, upstream theorem, boot image, machine or binary proof is consumed.
The [X64 gates](../../RT-38-SEL4-X64-END-TO-END.md) remain unchanged.
Confinement here concerns the resolver's virtual roots. Only readlink
is applied to fixture symlinks. No request is used as a host path.
Physical files have three fixed names. No host namespace is altered.

## Frozen workload

[Graph and ordered requests](graph.json), [live runner](run.py) and
[independent finite reference](audit.py) are fixed. Run central then
delegated in separate private temporary directories. Two clients per arm.
The broker owns the virtual directory stack and the generation map.
One active service process handles every node in the central arm. Five
separate active services handle root, subdirectory, store and the two
redirect nodes in the delegated arm. Each hop sends principal, requested
rights, generation, current component and suffix. Require the exact reply
and originating service PID. Local parent traversal pops a directory,
with EXDEV at the root. Repeated resolution states give ELOOP. Cap all
walks at twelve steps. No activation, caching, concurrency or c1 test.

```mermaid
flowchart LR
  A[Client A] --> Broker
  B[Client B] --> Broker
  Broker --> Root
  Root --> Store
  Root --> Sub
  Root --> Left
  Left --> Right
  Right --> Left
  Store --> Old[A0 ABC]
  Store --> New[A1 DEF]
  Store --> Stable[B0 XYZ]
```

The diagram shows logical edges. The broker relays actual server messages.
Each arm performs 26 ordered requests including the rebind. At index 14
only A's virtual binding changes, from A0 read/write to A1 read-only.
B keeps B0 read-only. No implicit descriptor revocation. An allowed
file response transfers one real descriptor via SCM_RIGHTS, attenuated
to the requested rights. For every outstanding descriptor of the issuing
client after every request, record device, inode, actual bytes, access
mode and a same-byte positional write at offset zero. Require 1 for
writable handles and EBADF otherwise. Both A0 and A1 must be observed
simultaneously and B0 must stay unchanged. Errors and rebind transfer
nothing. Explicit close inventories and all child exits are mandatory.

The reference expands each path independently as a fixed sequence of
node, unconsumed path and expected response triples. It recomputes the
generation cut, exact grants and per-client descriptor inventories
without importing runner code. Cover successful absolute and relative
link targets, local parent success, root boundary refusals directly and
via a symlink, an absent entry, policy denial, excessive grant, repeated
symlink and two-service delegation cycle. Check EACCES, EXDEV, ENOENT,
EPERM and ELOOP separately. Compare both topologies and both runs on
semantic outcomes, identities relative to each arm's inventory and hop
counts. Record resolution time and IPC hops descriptively. Timing excludes
file opening and client I/O. No speed claim or sampling inference.

## Budget and acceptance

Only after confirming the complete published SHA R reachable from PR #1098,
use two clean detached worktrees at R, a new external OUT and the pinned
Python executable. Use the same shell variables in both trees. One initial
run and one clean run of 60 seconds each, then one 30-second audit.
Client receive and shutdown limits are five seconds. No retries. Retain
partial JSONL, exits, elapsed times, stdout, stderr and file hashes.
Stop on any command failure or timeout.

```sh
export TMPDIR=/workspace/scratch
D=research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-05-LIVE-01
timeout -k 2s 60s python3 -B "$D/run.py" "$R" first "$OUT/first.jsonl"
# Change to the second clean worktree at R.
timeout -k 2s 60s python3 -B "$D/run.py" "$R" clean "$OUT/clean.jsonl"
timeout -k 2s 30s python3 -B "$D/audit.py" "$R" "$OUT/first.jsonl" "$OUT/clean.jsonl"
```

Require all 104 requests, all credential, hop, grant, old/new identity,
error, cleanup and replay checks, and 15 rejected mutations on the
first trace. Controls remove, duplicate or reorder evidence, change the
graph hash, credentials, generation, subject or verdict, truncate a cycle,
change a parent error or link, permit excess authority, retarget a held
handle, change write success or omit a close. A real wrong route,
unbounded walk, changed right, lost handle or wrong error falsifies the
correspondence claim. A missing record, setup failure, timeout or missed
mutation is inconclusive. Only a complete independently checked pass can
support c2 at the registered resolver scope. Require separate review before
any status change. No decision on c1 or kernel acceptance follows.
