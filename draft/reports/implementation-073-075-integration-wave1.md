# Focused integration of ordinary callers on Linux x86-64

The starting point was `47f4924ae5d5bdf4f3f888531d84a58d17e32eb1`.
The merge parents, in order, were

| Work | Commit |
| --- | --- |
| Owned collections | `0c6fb7967e67633bff8bda47a85df1f6abbf07b2` |
| Numerical callers | `c3e17ba2225462d67867fea0053389aac4c2dc61` |
| Five scalar wrappers and libc callers | `7f66acfd76cce976dfff762a11bcc9265d5d3952` |
| Foreign loan review and refusal | `cb531476be6153b31947c994558548b378bff950` |

The only merge conflict involved native type selection. Explicit sum
applications retain their existing dispatch and ByteVec requirement.
The cursor return and vector parameter mappings require the dedicated
unified cursor signature. Source consumption remains closed.

## Identity checks

The [integrated snapshot](implementation-073-075-integration-wave1.json)
records the replacement runtime inputs and the two scalar receipt digests.
Against the [sum caller snapshot](implementation-073-075-sum-calls.json),
only `native.rs` changed in the primitive runtime v3 input set.
The proposal registry changed only in its runtime field. The 13 alternate
routes retain their provider and consumer identities. All 21 boundary
digests changed. Approval remains pending and there is no linked receipt.

For the [scalar publication receipt](implementation-080-scalar-publications.json)
the comparison point was the scalar parent above. A separate server built
from that commit reproduced the five syscalls and 37 libc obligations.
Reconstructing each ordinary transfer and errno adapter query under both
runtime identities reproduced the five old and five new queries per package.
The primitive contract hashes bind the runtime. The libc verification
contexts in turn bind the adapter query. The 21 call edges feed the
projection input for the other 16 obligations, so all 37 libc obligation
keys changed. The obligation subjects, syscall obligation digest, versions,
imports, interfaces, implementations and binding digests stayed fixed.

The [five approved entries](implementation-080-scalar-approved.json)
remain scoped to the raw return domains and possible effects. They confer
no foreign loan, ownership, pathname provenance or durability guarantee.

## Focused controls

* `check_sum_calls.py` exercised 29 concrete applications on File O0 and
  SQLite O3, including repinning and stale input controls.
  `check_parametric_sums.py` checked 11 declarations per store.
* `unified_owned_cursor_e2e.py` checked seven forms and 35 refusals.
  Cold File and SQLite builds at O0 and O3 all yielded the same native
  source SHA-256 `f0be21ce5c0696038383005566d8755c39470074e1facc017ee0dded6d1b4122`.
  Parent specialization, record package, fallible output and owned byte
  vector controls passed.
* `unified_numeric_e2e.py` verified 119 checks after deadline retries
  and ran 67,771 native comparisons. `unified_saturation_e2e.py`
  exercised 65,536 vectors per shape with two SSE2 assumptions pending.
* `check_linux_approved_scalars.py` reproduced 80 solver cases,
  14 wrapper and 41 libc refusals. Each cold store rejected three stale
  builds and passed native success, EBADF and 17 injected controls.
* `check_memory_read_exact.py` verified the memory reader. Its separate
  stale native proof test passed against that archive.
* `check_linux_loans.py --file-control` imported the Linux open author
  packages from `bootstrap_current_unified_regenerate.py base --linux-open`
  at stdlib `8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`.
  Linux File `read_exact` failed validation for missing all-return suffix
  confinement, release and isolation. Read, write and openat reproduced
  their refusal and review identities. Six stale import substitutions
  and 27 source and scope mutations failed. Eight private native
  loan tests passed. The subsequent compiler regeneration was outside
  this check and was stopped after the required imports succeeded.
* `builtin_instruction_e2e.py` passed on a fresh run after floating
  verification deadlines on earlier runs. The host and QEMU baseline
  and optional profiles exercised the linked oracles. Disassembly showed
  all 16 required mnemonics. These observations leave approval pending.
* Focused unit selections passed 8 library, 16 server and 45 Python
  tooling tests. The separate stale test above covered one of six
  ignored server cases. Five requiring other catalogs were omitted.

These results cover focused publications only. They leave the historical
archives, launcher, platform limits and hardware approval gates in place.
