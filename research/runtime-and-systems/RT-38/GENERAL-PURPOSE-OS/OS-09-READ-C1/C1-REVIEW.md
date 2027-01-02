# OS-09 · Review of versioned reads across replacement

**os-integrated-read/c1 is met for the registered host profiles.**
Both clients retained the v1 identity or received the scheduled error.
Neither consumed v2 data through the old handle. The [original report](REPORT.md)
records the observations before this review. The study remains partial
because c2 requires the admitted LLMLang kernel and upstream control.

The [registered criterion](../../../../research-management/registry/stage-6.json)
reads “Replay the versioned read matrix for both clients against a separate
reference store. Check identifiers, offsets, data, errors, late replies,
cancellation and resource balances after each fault.”

## What ran

The [protocol](protocol.md) at `425112ab53dcfe9a1e5e3cc9166adb43a869c7e9`
preceded the [raw attempts](raw/attempts.jsonl) published in
`0364a285d792bc7cedcfa2e4accf9b3d32661ef4`. The protocol tree
contained no attempts. All nine frozen files remained unchanged through
publication. The following paths distinguish the full matrix from the
single direct Linux control.

```mermaid
flowchart LR
  A[Python native API pair] --> H[Private broker]
  E[Fixed ELF bytes] --> I[Two restricted interpreters]
  I --> H
  H --> S[Linux files and server processes]
  S --> M[Ten schedules per profile]
  E --> L[Two direct Linux processes]
  L --> N[Normal rebinding only]
  M --> C[Independent reference store and transcript checks]
  N --> C
```

Rows 1–10 call the broker API directly. Rows 11–20 execute the actual
[frozen image](reader.hex) through the [fixed instruction interpreter](client.py).
It reads the entry point, decodes the image's MOV and SYSCALL subset
and translates calls to broker requests. The broker and workers operate
on private Linux descriptors. Row 21 alone invokes the same executable
directly on Linux. Both direct records matched the interpreted normal
case byte for byte. This control checks the ordinary shared position,
closed descriptor error and fresh open. The fault cases depend on the
broker and interpreter. No system syscall interception was used.

## Criterion review

The [frozen checker](check.py) defines v1 and v2 independently as byte
sequences ABC and XYZ, specifies admissible requests and checks ordered
events without importing client, broker or server code. The [event
mapping](REPORT.md#criterion-to-evidence-mapping) and the [decoded
pairs](clients.txt) support the following conclusions.

| Requirement | Reviewed evidence |
| --- | --- |
| Identifiers, rights and data | Old read-only objects 10 and 11 resolved to the same v1 inode. Fresh objects 20 and 21 resolved to a different inode and returned XYZ. Offsets 0 and 2 produced A and C on successful reads. Shared position remained 1 at disposition. |
| Errors and restart | Early replacement succeeded. Purge, revocation, restoration failure and restart exhaustion retained distinct causes despite returning −5. Repeated failure stopped after one restart. |
| Late replies and order | Rows 3 and 13 discarded generation 41's held A after requeue on 42. The accepted byte was also A, so a byte-only test would miss stale admission. Rows 9 and 19 settled q1 before q0 with unchanged request identity. |
| Cancellation and capacity | Rows 7 and 17 dropped the cancelled completion and returned −125 once. Rows 8 and 18 refused q1 with −11 before leasing a slot. Each profile had 19 settlements and one separate refusal. |
| Resource balances | All 38 leases were released after the corresponding servers exited. Each matrix row ended with zero pending requests, leased slots, unconsumed results and live client handles. All 21 cleanup records showed removal of the private directory and zero owned descriptors or live children. |

The paired results support retaining open identity and checking generation
and pending status before delivery. One execution per schedule supplies no
latency ranking or assurance about untested interleavings. The host supplies
the event log. The scope excludes direct Linux fault execution, general
binary compatibility, a native LLMLang runtime and kernel proof.

## Archive-only reproduction

Use Bash in a clean disposable detached checkout at the result commit
on Linux 6.18.64 x86-64, UID 1000 and the pinned system Python 3.13.5.
This review and the integration review both reproduced the [archived
checker output](raw/audit.jsonl) and [client table](clients.txt).
The separate [decoder](derive.py) reads client results and unpacks
signed ELF returns without the producer's policy logic.

```bash
set -eu
pin=425112ab53dcfe9a1e5e3cc9166adb43a869c7e9
result=0364a285d792bc7cedcfa2e4accf9b3d32661ef4
dir=research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-09-READ-C1
out=$(mktemp -d /workspace/scratch/os09-review.XXXXXXXX)
git merge-base --is-ancestor "$pin" "$result"
test -z "$(git ls-tree "$pin" -- "$dir/raw/attempts.jsonl")"
test "$(git log -1 --diff-filter=A --format=%H "$result" -- "$dir/raw/attempts.jsonl")" = "$result"
git diff --exit-code "$pin" "$result" -- "$dir"/{protocol.md,fixture.json,client.py,server.py,host.py,build.py,reader.hex,pin.py,check.py}
git archive "$result" "$dir" | tar -x -C "$out"
report="$out/$dir"
git checkout -q --detach "$pin"
export OS09_READ_PROTOCOL="$pin"
(cd "$dir" && /usr/bin/python3 -B check.py "$report/raw/attempts.jsonl") > "$out/check" 2> "$out/errors"
cmp "$out/check" "$report/raw/check.jsonl"
cmp "$out/check" "$report/raw/audit.jsonl"
test ! -s "$out/errors"
/usr/bin/python3 -B "$report/derive.py" > "$out/clients"
cmp "$out/clients" "$report/clients.txt"
head -1 "$out/check"
grep -c '"rejected"' "$out/check"
cat "$out/clients"
git checkout -q --detach "$result"
```

The first two lines give accepted traces and rejected mutations.
The remaining lines show matching positioned results and lease counts.

```text
{"accepted": 21}
34
case q0 q1 native_leases elf_leases
normal A C 2 2
early A C 2 2
late A C 2 2
purge -5 -5 2 2
revoke -5 -5 2 2
failed -5 -5 2 2
cancel -125 C 2 2
full A -11 1 1
reverse A C 2 2
repeat -5 -5 2 2
direct Linux matched 2
```

The [host and checker](raw/exits.txt), [wrapper](raw/timeout-exit.txt)
and [audit](raw/audit.exit) each exited zero. The 14 scheduled server
exits with status 41 were part of the workload. No clients or servers
were relaunched for review.

**c2 remains open.** Replay the workload on the admitted kernel and
upstream profiles, then compare the service, route and kernel changes
with independently checked invalidation and revalidation costs.

```research-verdict
{
  "study": "os-integrated-read",
  "criterion": "c1",
  "protocol": {
    "commit": "425112ab53dcfe9a1e5e3cc9166adb43a869c7e9",
    "path": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-09-READ-C1/protocol.md"
  },
  "observations": [
    "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-09-READ-C1/raw/attempts.jsonl"
  ],
  "independent_check": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-09-READ-C1/check.py",
  "controls": "All 20 matrix traces and the direct Linux rebinding pair passed. All 34 evidence mutations were rejected. Both direct ELF records matched the interpreted normal case.",
  "paired_analysis": "Both positions agreed across all ten paired schedules. Each profile had ten successful reads, eight EIO results, one cancellation and one separate capacity refusal.",
  "cost": "One local run within 30 seconds, 40 matrix clients, 26 server processes including scheduled restarts and two direct ELF children. No paid runners, human trials, exclusions or repeat runs.",
  "outcome": "Both registered clients preserved v1 identity or returned the scheduled error. Stale and cancelled packets were discarded. All 38 admissions settled once and every lease was released.",
  "limitations": "Private Linux files and workers with a native broker API and fixed-image interpreter. Direct Linux covered normal rebinding only. No admitted LLMLang kernel, upstream comparison or general Linux ABI claim."
}
```
