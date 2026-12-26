# Wave9 verification history and CI counters

Base `6ea70de07ac6bc4cc1da33c9d269922fa10fbf7c`. The table below is from
the [Required CI summary job](https://github.com/aivibeflow/LLMLang/actions/runs/51940720337/job/160595951480).
All ten journal artifacts were listed. The local CLI received HTTP 403
from the artifact host, so the per-suite numbers come from the GitHub
job log. The original v1 journal contains operation counters only.
It cannot attribute a particular solver invocation to an obligation or
test fixture retrospectively.

| CI suite | Operations | Direct Z3 starts | Package rows | Local rows | Certificates rechecked | Z3 checks avoided by history | By package rows | History hit rate | Package share of direct Z3 starts + history savings |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| llmlang-server/authoring | 220 | 176 | 6 | 3 | 6 | 9 | 6 | 9/160 (5.6%) | 6/185 (3.2%) |
| llmlang-server/numeric | 203 | 2774 | 0 | 0 | 0 | 0 | 0 | n/a | 0/2774 (0.0%) |
| llmlang-server/abi | 430 | 1105 | 0 | 0 | 0 | 0 | 0 | 0/21 (0.0%) | 0/1105 (0.0%) |
| llmlang-server/io | 52 | 5 | 0 | 0 | 0 | 0 | 0 | 0/4 (0.0%) | 0/5 (0.0%) |
| llmlang-server/scheduling | 79 | 0 | 0 | 0 | 0 | 0 | 0 | n/a | n/a |
| llmlang-linux-syscalls/rust-general | 729 | 168 | 0 | 0 | 0 | 0 | 0 | 0/1 (0.0%) | 0/168 (0.0%) |
| llmlang-linux-syscalls/rust-callbacks | 337 | 42 | 0 | 0 | 0 | 0 | 0 | n/a | 0/42 (0.0%) |
| llmlang-linux-syscalls/packages | 286 | 1183 | 4 | 18 | 11 | 22 | 4 | 22/241 (9.1%) | 4/1205 (0.3%) |
| llmlang-linux-syscalls/migrations | 3 | 69 | 0 | 0 | 0 | 0 | 0 | n/a | 0/69 (0.0%) |
| llmlang-native-concurrency | 372 | 0 | 0 | 0 | 0 | 0 | 0 | n/a | n/a |
| Total | 2711 | 5522 | 10 | 21 | 17 | 31 | 10 | 31/427 (7.3%) | 10/5553 (0.2%) |

Numeric accounts for 50.2% of direct starts and has no history attempts.
The ABI suite has 1,105 starts and 21 misses. Authoring and Linux
packages account for all 31 hits and 401 of 427 attempts. The 396 misses
are lookups. They cannot be subtracted from 5,522 to infer avoidable work.
A solver start in `z3_solver::check_using` counts one direct check. Boogie
batches, checker subprocesses and solver process counts have different
units. Imports do not themselves constitute successful verification.

## What changed

* The CI journal now partitions attempted misses according to whether
  any matching VERIFIED candidate reached the existing admission test.
  It separately counts ordinary local receipt or checked certificate
  hits following a miss. A history candidate is never proof by status.
  Sequence queries already repeated within one solve can use its query
  map before any history attempt. State replay may examine a legacy
  candidate but still requires the exact current wire and checker.
* A completed commit verification is now counted before subsequent
  publication checks. Previously a changed native provider could cause
  that entire verification to disappear from the journal. Early errors
  before a verification result remain outside this count.
* The aggregator validates the partition and subset, reports coverage
  with mixed old and new records, and preserves operation breakdowns.
  No query, path, proof key, or package contents are added to CI journals.
  MCP output, admission, persistence, required assertions and CI gates
  are unchanged.

## Focused Linux MCP replay

Both builds used locked dev binaries with `unified-conformance`,
optimization level 1, debug info off and 128 codegen units. These are
fresh local scenarios, with no extrapolation of per-test identities to CI.

The `verification_history_misses.py` scenario selects the individual
sequence obligation by the warm report's admitted run and reads its row
and context through MCP resources. The four verifications match on all
four fields within each binary. No cache is shared between binaries.

| Identity | Digest |
| --- | --- |
| Obligation | `13c813596694bf279c4393316faf3352422ffd597604e857a68f4c0d0bc5ba0b` |
| Verification context including premises | `7ee64df5dd6d225f01282edf4ba9f78dbafc7efcfbfc8887e18639377bb2db38` |
| Current sequence wire with language and registry | `19b0cbe7a3f93b5125067ed653ae121e74c69458a43712352a09fd4921decda6` |
| Base run toolchain | `15cc5b4e41780f119e91c9f0b195ded429caba0a20f3f0f798ed5b7ebaff61ac` |
| Instrumented run toolchain | `458d4a42d36a2255a97d1787e81fbf42cccb8ad2c9cd55633f3c3ca616a7674e` |

| Phase | Direct Z3 starts | History outcome |
| --- | ---: | --- |
| Cold owner | 1 | No candidate |
| Same workspace | 0 | Local history admission |
| New workspace, same private store | 0 | No candidate, secondary receipt hit |
| Commit original | 0 | Local history admission |
| New consumer, unchecked import | 1 | Candidate without local provenance or certificate |

Under [ADR 069](../adr/069-package-verification-run-history.md), even
the same obligation, premises, wire and run toolchain digest cannot
authorize a verdict-only import. The entire local row and current proof
key must have an applicable private marker. The second solver check is
required. A new server binary also changes the toolchain fingerprint.

### Concrete scenarios

* The authoring workflow runs `package_certificates_target.py`.
  The imported stdlib, with two package certificates rechecked, started
  21 direct checks (18 sequence). A separate deliberately damaged store
  started 23. The fixture's Z3 capture found 19 distinct plain
  `check-sat` wires in common and two additional wires in the damaged
  case. The query keys added were
  `441e176e646cd06adde03880dfe0f04e93781653ba02eea1f0010d8cada2a048`
  and `d5728530ab9acfe4d8481a62fff4c89a1a83a8901e6a7a019f05dcacf70f1fa8`.
  These sets use the fixture's exact language/registry/wire digest.
  Distinct plain wires and total check starts have different units.
  Sharing local receipts between these stores would compromise the
  independent corruption control.
* In the same test, a changed append body reaches the solver for the
  mutant. Repeated local verify and commit succeed after ordinary receipt
  deletion using the private run marker. Altering only the run row or
  configured solver executable in isolated fixtures forces fresh checks.
* The numeric suite's `check_f80_copysign` starts 5 direct checks on
  initial verify, 0 at commit with two verdict hits, and 10 on the two
  wrong-sign and wrong-significand controls. Neither the floating receipt
  cache nor negative counterexamples are history admissions.

### Matched counters

| Scenario | Journal operations before → after | Direct checks | Boogie batches before → after |
| --- | ---: | ---: | ---: |
| Package certificate controls | 12 → 12 | 51 | 2 → 2 |
| F80 sign copy | 3 → 3 | 15 | 0 → 0 |
| Staged static provider, File | 12 → 13 | 8 | 36 → 42 |

All original operation names and cache fields matched exactly for the
first two scenarios. The package fixture's 49 lookups yielded 5 hits,
5 misses with no candidate and 39 with unadmitted candidates. One of
the five misses used an ordinary local receipt. The 17 unadmitted
candidates from the clean imported stdlib each lacked usable local
or replayable evidence. The damaged store had 19.

The static `unified_native_lifecycle_e2e.check` fixture changes the selected
provider between verify and commit. It still refuses the commit. The
journal now includes one additional verification with six Boogie batches
and zero direct Z3 starts. Removing this extra record gives the identical
sequence of original counters. The old aggregator also discarded
`boogie_batches_started`, now summed separately with reporting coverage.
This is a measurement correction. It does not add solver calls.

### Next measurement

Break down the numeric suite by existing timing scenario and verification
phase before changing any cache. Match exact floating job receipts,
including toolchain, environment and applicable premise checks. Separate
counterexample and forced-recovery probes from successful repeated work.
In authoring and packages, inspect misses with no secondary hit first.
A solver-path attempt can expire before a start. Cross-store candidate
counts alone cannot establish any savings. This replay established no
additional safe solver skip. It makes no Carcara or remote cache claim.

### Reproduction

From `draft/build/server`, run in separate work directories for each
binary. Use `--baseline` on the history probe only for a pre-change
binary. The probe owns a temporary journal.

```sh
export CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=128
cargo build --locked --features unified-conformance --bin llmlang-server
export SERVER="$PWD/target/debug/llmlang-server"
work=$(mktemp -d)
python3 -B tests/verification_history_misses.py "$SERVER"
LLMLANG_CI_CACHE_JOURNAL="$work/authoring" python3 -B tests/package_certificates_target.py "$SERVER"
PYTHONPATH=tests LLMLANG_CI_CACHE_JOURNAL="$work/focused" python3 -B - <<'PY'
import os, tempfile
from pathlib import Path
from f80_copysign_target import check_f80_copysign
from mcp_e2e import server, shutdown_suite_daemons
from unified_native_lifecycle_e2e import check
binary = Path(os.environ["SERVER"])
with tempfile.TemporaryDirectory() as tmp:
    try:
        with server(binary, Path(tmp) / "numeric") as c:
            check_f80_copysign(c)
    finally:
        shutdown_suite_daemons()
    check(binary, Path(tmp) / "staged", "file", "static")
PY
python3 -B ../../../tools/ci_cache_statistics.py --job authoring="$work/authoring" --job focused="$work/focused" --output "$work/summary.json"
python3 -B ../../../tools/test_ci_cache_statistics.py
```
