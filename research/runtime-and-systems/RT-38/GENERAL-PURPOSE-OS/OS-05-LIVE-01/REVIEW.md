# RT-38 OS-05 · Review of live lookup and retained grants

**Decision, 2026-12-26.** Mark `os-namespace-routing/c2` met for the
registered resolver comparison. The study stays partial. The original
[report](REPORT.md) records the state before independent review. Its
measurements, protocol and receipts are unchanged.

> Exercise cyclic delegation, parent traversal, symlinks, denied access and rebinding while a file is open. Compare old and new handles, rights and errors with a reference resolver.

## Evidence and decision rule

The [protocol](protocol.md), [graph](graph.json), [runner](run.py) and
[reference resolver](audit.py) were published on PR #1098 at
`e31d62ba2a4df250f499d735aed9a9170d9e240a` while c2 was open.
The collector verified the shared head and tree before the two clean
detached executions. The [first](raw/first.jsonl) and
[clean](raw/clean.jsonl) observations entered the branch separately at
`1f153a182255997230aa8b3eecd6fbd6de0cb864`. Both are fresh executions
of the same registered schedule. The subsequent archive review adds
no live trials.

Each trace contains a central arm and a five-service delegated arm.
In both traces, request i appears on lines 3+i and 31+i respectively.
The independent reviewer checked the [requirement table](REPORT.md#c2-evidence-by-requirement)
and traced the binding change against the graph at indices 14 through 17.

| Required comparison | Evidence in all four arms |
| --- | --- |
| Cyclic delegation | At 8 and 21, root, left and right handled three hops before the repeated state yielded ELOOP. |
| Parent traversal | Index 3 reached A0 through the local parent. Direct ascent at 4 and link-mediated ascent at 7 and 23 stopped at the virtual root with EXDEV. |
| Symlinks | Relative and absolute targets resolved in the issuing root at 5, 6, 13 and 18–20. The link at 9 returned ELOOP. |
| Denied access | Indices 2, 11, 15 and 24 returned EACCES. Overgrants at 12 and 22 gave EPERM. A missing name at 10 gave ENOENT. No refusal transferred a descriptor. |
| Rebind and retained rights | At 14 only A advanced. A new write request failed at 15. At 16 the original A0 still read ABC and accepted a one-byte write. A1 read DEF and its write returned EBADF. At 17 B's old and new handles both read XYZ from B0 and rejected writes. |

The [first](raw/first.jsonl#L47) and [clean](raw/clean.jsonl#L47)
delegated records show distinct old and new inode pairs, 730434/730435
and 730438/730439 respectively. Linux supplied descriptors, sender
credentials and write outcomes. The broker implemented the virtual
namespace, policy errors and generation cut.

## Independent check

The checker expands fixed path triples independently of the broker's
stack algorithm. It derives expected generations and rights, then compares
the entire retained handle inventory for each issuing client. It checked
104/104 requests, 48 descriptor transfers, 52 refusals, four rebindings,
388 handle observations and all close inventories. All 20 child processes
exited zero. The two topologies agreed at each of 26 positions in each
run. Repeated positions are paired controls, not independent samples.

The reviewer replayed the archive and matched the [recorded output](raw/audit.stdout)
byte for byte. The following check from this directory also passed at
the result commit. Both commands exited zero and cmp produced no output.

```bash
set -eo pipefail
python3 -B audit.py e31d62ba2a4df250f499d735aed9a9170d9e240a raw/first.jsonl raw/clean.jsonl | cmp - raw/audit.stdout
sha256sum raw/audit.stdout
```

```text
96ec2ea4b6a3348b15dec29d63afd56261cca575dc50da92989f33b0e671e862  raw/audit.stdout
```

All 15 registered mutations failed the reference check, including
omission, duplication, changed order, stale generation, wrong subject,
changed verdict, altered grants and omitted close. This establishes
discrimination on the listed mutations only. The
[first](raw/first-invocation.json), [clean](raw/clean-invocation.json)
and [audit](raw/audit-invocation.json) receipts record 1.056808932,
0.896052089 and 0.117729865 seconds respectively. Total registered
command time was 2.070590886 seconds with no excluded attempts or retries.
The separate [empty-channel qualification](setup.json) and later archive
review are outside that total.

## Boundary and remaining work

The verdict depends on the pinned Linux host, CPython, broker and recorded
events. Clients used different PIDs and endpoints with one UID. The test
does not establish different-user isolation, general path confinement,
explicit revocation, LLMLang or seL4 execution, or a kernel proof.
A wrong hop, error, object, right or missing handle would invalidate the
correspondence. No speed or activation conclusion follows. Keep c1 open
for the paired active and passive translator comparison, including
per-client remaps and independent accounting of cold and warm costs.
The [activation study](../OS-05-ACT-V2/REPORT.md) identifies owner
cancellation before readiness as the next discriminating case.

```research-verdict
{
  "study": "os-namespace-routing",
  "criterion": "c2",
  "protocol": {"commit": "e31d62ba2a4df250f499d735aed9a9170d9e240a", "path": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-05-LIVE-01/protocol.md"},
  "observations": [
    "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-05-LIVE-01/raw/first.jsonl",
    "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-05-LIVE-01/raw/clean.jsonl"
  ],
  "independent_check": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-05-LIVE-01/audit.py",
  "controls": "All 15 mutations were rejected, including stale generation, wrong subject, altered verdict, retained handle substitution and omitted close.",
  "paired_analysis": "Central and delegated outcomes agreed at 26 matched positions in each of two clean executions. The reference checked all 104 requests and 388 handle observations.",
  "cost": "The two executions and registered audit took 2.070590886 seconds total. All exited zero with no retries or exclusions.",
  "outcome": "Cycles, parent traversal, symlinks, denials and rebinding matched the reference. A0 kept write access, A1 was read-only and B0 stayed unchanged.",
  "limitations": "Finite virtual roots and two process principals with one Linux UID. No cross-user isolation, kernel proof, LLMLang execution or activation claim."
}
```
