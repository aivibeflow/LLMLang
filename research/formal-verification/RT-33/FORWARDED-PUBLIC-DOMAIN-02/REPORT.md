# RT-33 — Forwarded I32 calls across a provider domain change

**Study** `backend-claim-correspondence/c4` · **Experiment** FORWARDED-PUBLIC-DOMAIN-02 · **Updated** 2026-12-26

**Supported within this matrix.** A caller reused its conditional proof across
a version change and a target permutation. Strengthening the provider's public
precondition excluded zero. Both consumers then refused publication even
though both concrete bodies satisfy the numeric goal at zero. Restoring the
domain restored warm reuse. All ten warm versus fresh comparisons agreed on
the verdict and on the published obligation pair where applicable. **c4 remains open.**

## Registration and scope

Before observation, the fetched PR #1098 head was
`b7eba3c1a84a2c17540e7b28f31fe77d6149cf5b`. Its patch ID
`28e344eaee6dea01b95849e9b09a949452f53229` matched the prepared registration.
The intervening RT-38 report did not change the study or draft. Two clean
detached worktrees used that published SHA. The [V2 protocol](protocol.md)
retains the [original matrix and rule](../FORWARDED-PUBLIC-DOMAIN-01/protocol.md)
from `5320897c6166566d369ac4dc0012a422824bfaf4`, including the same
[bodies](../FORWARDED-PUBLIC-DOMAIN-01/inputs.json) and
[operations](../FORWARDED-PUBLIC-DOMAIN-01/operations.json). The
[V1 failure](../FORWARDED-PUBLIC-DOMAIN-01/REPORT.md) remains separate.
V2 registered private state creation, mode and ownership checks after
[empty daemon qualification](setup.json). No rerun or subsequent amendment.

The [runner](run.py) used the stock HTTP MCP server from
`023c590405e6527689e015389b48e3b2ae882f51` with matching draft tree
`42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea`. All eleven pinned file hashes
matched. All 22 state directories were initially empty, owner and effective
UID 1000, mode 0700 before startup and after shutdown. Each daemon negotiated
MCP 2025-11-25 and exited 0. The [qualified build](../../../toolchain-and-collaboration/RT-11/PRIMED-ARCHIVE-WITHDRAWAL-01/qualified-build.json)
and its local environment are trusted dependencies.

## c4 observations

Each series authored five provider packages. For each version, a persistent
consumer and a pristine consumer imported the same unchecked snapshot,
inspected the caller, verified twice, inspected again and attempted commit.
The forwarded caller always requires x ≥ 0 and promises a result ≥ x.
The table gives full caller hits on first and repeated preview in each
series. The special binding is aarch64 macOS.

| Version | Change from prior version | Warm | Fresh | Commit in both |
| --- | --- | --- | --- | --- |
| 1 | Default identity, special max(x,81) | 0, 1 | 0, 1 | Published |
| 2 | Version and dependency pin only | 1, 1 | 0, 1 | Published |
| 3 | Exchange implementations and corresponding guarantees | 1, 1 | 0, 1 | Published |
| 4 | Public x ≥ 0 becomes x > 0 | 0, 0 | 0, 0 | Refused |
| 5 | Restore public x ≥ 0 | 1, 1 | 0, 1 | Published |

Across both series, 32/40 previews verified and 16/20 caller commits published.
All 12 negative attempts (eight previews and four commits) returned
VerificationFailed with a rejected conditional check, confirmed callee
precondition witness at zero, no observed runtime outcome, no run IDs
and no caller package. Inspected tables were unchanged across rejected
previews. Each of the four repeated negative previews reported **one
reused obligation and zero fully reused checks**. First previews emitted a
portable caller Boogie input exactly on full misses. Neither successful
commit RPCs nor provider jobs are assigned caller hit counts.

Each successful caller package contained six verified runs, two per preview
and two from publication, for body conformance and public refinement.
Within each series the four successful versions had disjoint obligation
pairs even when the warm conditional check was reused. The two consumers
agreed within each version. Snapshot and version changes accompany the
permutation, so the context change cannot be attributed solely to the swap.

## Evidence and independent check

| Invocation | Exit | Elapsed seconds | Budget seconds |
| --- | ---: | ---: | ---: |
| [First](first-invocation.json) | 0 | 51.948126100 | 300 |
| [Clean](clean-invocation.json) | 0 | 55.173765164 | 300 |
| [Audit](audit-invocation.json) | 0 | 0.254329620 | 120 |

Total command time was 107.376220884 seconds. [First](first.json.gz) and
[clean](clean.json.gz) each retain 95 tool requests and raw responses,
package JSON, 21 Boogie input files with argument records and 101 observed
solver stdin fragments. These are stream counts, not independent samples.
Invocation receipts include command lines, stdout, stderr and archive hashes.

The [audit](audit.py) checked directory records and rejected owner and mode
substitutions in both series. The [source oracle](../FORWARDED-PUBLIC-DOMAIN-01/audit.py)
computed the missing input from the exact published predicates and two
piecewise affine bodies. The sole excluded input is zero, where the two
results are 0 and 81. It checked publication against inspection, recomputed
run and obligation IDs, and rejected all nine original archive mutations.
The 13 rejection checks passed. For an archive-only check from this directory
use Python 3.12 with assertions enabled.

```sh
python3 -B audit.py b7eba3c1a84a2c17540e7b28f31fe77d6149cf5b first.json.gz clean.json.gz
```

## Limits and next test

This is a bounded legacy verification result. The oracle trusts captured
transport and tool inputs and does not derive the opaque provider admission
context or establish arbitrary translation soundness. No macOS execution,
second renderer or remote build admission was tested. The next generator
comparison needs two separately qualified production builds supporting this
same forwarded call, matched fresh controls and a separate registration.
No ADR or criterion status changes.
