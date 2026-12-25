# LOCAL-ACTION-REGISTER-01 · build-action-authority/c2

Can an independently checked local register distinguish changes hidden
from the MCP request while returning the exact fresh ELF and header?
At b3c485a19078af0482d7580e595b808df4476f01 compare the five files in
../CURRENT-BUILD-ROUTE-BOUNDARY-01/protocol.json against its tranche.
Only exercise a remote hit via a documented maintained route. Otherwise
this is a reference-only in-process experiment, never builder authority.

Use ../STATIC-IMPORT-CONTRACT-01/{fixture.json,run.py} versions 1 and 2
with the same exports and helper, no explicit solver request. Use
x+DELTA from a separately included header (1 then 9). For each of
baseline, consumed contract v2, changed header v1, changed compiler
driver bytes v1 (comment only), and changed LC_ALL v1 (C to C.UTF-8),
run two fresh isolated optimized linux-x86_64 c_shared builds with
fresh archives. Compare ordered request-only vs canonical JSON SHA256
keys over exact package files, registry order, server and tools, ABI,
environment and compiler arguments, discovered C input, installed and
staged archives, emitted Rust and observed link closure. Retain raw
paths but abstract temporary roots for this optimized profile only.
Check probes 41 and 7+DELTA, complete output pairs and proof journal.
Record any mismatches, including path variance. No hit if discovery fails.

Prime only the baseline. Expect baseline replay hit and all four changes
miss. Separately reverse component order, change policy generation,
revoke writer or reader, attempt unauthorized overwrite, omit header,
substitute foreign ELF, corrupt bytes or change subject. Require refusal
or miss and unchanged good incumbent. Independently reconstruct keys,
compare retrieved bytes with fresh files and challenge receipts with
omission, duplication, stale result, wrong subject and flipped decision.
Any divergent accepted replay falsifies scoped safety. Count weak-key
aliasing separately. Record elapsed costs including errors, no speed
inference. Budget one ten-build series and one clean replay, up to three
diagnostic retries per series, 180 seconds per series excluding setup.
Keep c2 open absent actual maintained remote admission and mutation tests.

## Clean replay instrumentation

The initial setup stopped at required commit-time verification. Supply
the normal verifier environment only to authoring and retain its package
directory across both series. Never request verify_workspace. In the
planned clean replay also record GNU sha256sum over each delivered file
before teardown and the return values of publication attempts. Keep the
same schedule, keys and decision rule. The first series checks writes by
assertion only. Both series require Python assertions enabled.
