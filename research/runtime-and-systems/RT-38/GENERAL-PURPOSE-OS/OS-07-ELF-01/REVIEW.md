# OS-07 · Review of the fixed Linux ELF and Unicorn file service

**Decision.** Mark `os-linux-abi/c2` met for the registered static
x86-64 client and emulated file service. The [study](../README.md#os-07-compatibility-environments)
remains partial. Native seL4 entry analysis under c1 remains open.

## Evidence against the unchanged test

The [protocol](protocol.md) at `129eb1e810244126a747f33eb811eaa15c80a6ac`
precedes the [result](REPORT.md) at
`f8a7b74ce03491cb62635feb9c51407af99c58d8`. Both raw streams were
added after registration. The client, driver, service, checker and
frozen inputs stayed unchanged. This review inspected the published
archive without another client execution.

| Requirement | Reviewed evidence |
|---|---|
| Fixed unmodified ELF | Both clean builds produced the same 9,208-byte static ELF with SHA-256 `200c4218ef3188d5c7cb93bc8b31a9509f0a8b852a86e0e1bde656c89aa69897`. Every invocation preserved that digest. The [first](raw/first.jsonl) and [clean](raw/clean.jsonl) streams reversed execution order on the same two inputs. |
| Direct calls and errors | Linux ran the [client](client.s) directly. The [service](service.py) executed the same instructions under Unicorn and handled the calls in memory. Each emulated trace covered all 23 sites. Each output included -2 for a missing file, -14 for the null destination and three -9 returns for invalid file operations. |
| Shared offsets and positioned reads | After duplication the first read advanced the shared position to 1. Reading at offset 2 returned the last byte and left the shared position at 1. A read on the duplicate advanced it to 2. After the first descriptor closed, the duplicate read the last byte and reached EOF at 3. Linux exposed positions through SEEK_CUR. Only the emulated side supplied register and descriptor traces. |
| Independent byte verification | The [registered oracle](audit.py) imports no service or driver logic. It predicts the signed returns, both payloads, untouched sentinels and trailer and separately checks the emulated call sites, arguments and open slots. All four pairs matched byte for byte, including the embedded zero. |
| Unsupported operations | The [support matrix](REPORT.md#support-boundary-and-follow-up-profiles) separates observed errors from unsupported cases. Dynamic loading, process creation, mappings, signals, synchronization, networking, namespaces, devices and other architectures need separate profiles. |

All [22 mutations](raw/checks.jsonl) produced their registered reasons.
These include missing and duplicate rows, changed content, stale source,
wrong image, changed byte or errno, altered verdict on the same inputs,
an advancing positioned read and a surviving descriptor. The checks
depend on recorded observations and the pinned host tools.

## Archive recount and costs

Run the [archive recount](recount.py) here. It verifies hashes, decodes
the signed words and reconstructs payloads from input offsets without
importing the checker. The columns give checkout, input, payload, Linux
ns, service ns and service minus Linux ns.

```sh
/usr/bin/python3 -B recount.py
```

```text
first 414243 4143427e7e437e7e 515134 10775556 10260422
first 51005a 515a007e7e5a7e7e 1033994 4288613 3254619
clean 414243 4143427e7e437e7e 1913067 12232571 10319504
clean 51005a 515a007e7e5a7e7e 551024 2970468 2419444
arm ns {'linux': 4013219, 'service': 30267208} command ns 1901780061
```

The [command record](raw/run.json) covers both builds and executions
and the audit. All three commands exited zero with empty stderr and
no retries or exclusions. Startup and instrumentation differ by arm.
Two files repeated across two builds support no speed inference.

The next c1 review must separately account for native entry paths,
number collisions, reachable authority and required interception
changes. No native LLMLang or seL4 execution, hardware isolation,
general binary compatibility or kernel proof follows from c2.

```research-verdict
{
  "study": "os-linux-abi",
  "criterion": "c2",
  "protocol": {"commit": "129eb1e810244126a747f33eb811eaa15c80a6ac", "path": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-07-ELF-01/protocol.md"},
  "observations": [
    "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-07-ELF-01/raw/first.jsonl",
    "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-07-ELF-01/raw/clean.jsonl"
  ],
  "independent_check": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-07-ELF-01/audit.py",
  "controls": "All 22 evidence mutations were rejected for the prescribed reasons, including wrong identity, changed verdict, bytes, errors, positions and cleanup.",
  "paired_analysis": "Four matched Linux and Unicorn pairs across two inputs and two clean builds yielded identical 176-byte records and zero exits. The second checkout reversed execution order.",
  "cost": "Linux invocations took 4013219 ns and service invocations 30267208 ns. Both series and the audit took 1901780061 ns with no exclusions or retries.",
  "outcome": "The fixed ELF matched the independent predictions for direct calls, signed errors, shared file position, positioned reads and exact output bytes on both routes.",
  "limitations": "One static x86-64 ELF and a Python file service under Unicorn. No general ABI, native LLMLang or seL4 execution, hardware isolation or performance guarantee. Native entry remains open under c1."
}
```
