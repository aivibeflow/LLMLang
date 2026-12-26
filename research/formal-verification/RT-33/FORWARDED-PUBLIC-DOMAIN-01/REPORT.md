# RT-33 — Forwarded public domain blocked at daemon startup

**Study** `backend-claim-correspondence/c4` · **Experiment** FORWARDED-PUBLIC-DOMAIN-01 · **Updated** 2026-12-26

**Inconclusive.** The first JSON daemon refused its state directory before
the first provider was authored. There is no observation of invalidation,
reuse or contract rejection. The criterion remains open. No ADR change is proposed.

## Question and registration

Can the caller retain its conditional proof across version and target changes,
reject the newly excluded zero argument and recover on restoration, matching
fresh verification each time? Before execution, the fetched PR #1098 head
was `5320897c6166566d369ac4dc0012a422824bfaf4` with the expected registration
tree `8613c33b68915d21e56161e2a4947abd76f2181c`. Both clean detached checkouts
used that SHA. The [protocol](protocol.md), [bodies](inputs.json),
[edits](operations.json), [runner](run.py) and [oracle](audit.py) are unchanged.
The [qualified server](../../../toolchain-and-collaboration/RT-11/PRIMED-ARCHIVE-WITHDRAWAL-01/qualified-build.json)
from `023c590405e6527689e015389b48e3b2ae882f51` has the same draft tree.
Server, Boogie, dotnet and Z3 file hashes matched before launch.

## Attempt and stop rule

The [invocation](first-invocation.json) records the command, stdout, stderr,
exit 1 and 1.368380167 seconds elapsed against 300 seconds. The daemon
announced `AccessDenied: state directory must be private to its owner`
instead of a listening endpoint. The [checkpoint](first.json.gz) contains
the revision, tool and input digests and an empty case list. The helper
reported the startup line through its assertion. No separate daemon exit
code was captured.

| Stage | Attempted | Planned |
| --- | ---: | ---: |
| First series process | 1 | 1 |
| Provider commits, both series | 0 | 10 |
| Consumer imports / previews / commits | 0 / 0 / 0 | 20 / 40 / 20 |
| Clean series process | 0 | 1 |
| Archive audit / mutation controls | 0 / 0 | 1 / 9 |

No RPC, Boogie input, solver input, package or witness was produced.
The registered process-failure stop rule skipped the clean series and audit.
No retry or post-observation amendment was made.

## Independent receipt and source check

Separately decompressed the checkpoint, verified its SHA-256 against the
invocation, compared both JSON input digests and the qualified build and tool
digests, and confirmed zero cases and no completion flag. This checks the
failure record only. To inspect it without starting a daemon, run from this directory

```sh
sha256sum first.json.gz inputs.json operations.json
gzip -dc first.json.gz
cat first-invocation.json
```

The [runner](run.py#L49-L52) creates the state subdirectory with the default
mkdir mode. The [server](../../../../draft/src/server/lib.rs#L341-L347)
explicitly rejects any group or other permission on that directory.
A subsequent shell umask of 0022 is consistent with mode 0755. The temporary
directory was removed on exit and its exact mode was not recorded.
A private parent alone does not establish the child mode.

## Next discriminating test

Separately register owner-only creation for every state directory and a
recorded mode check before launch. Preserve the entire original matrix,
fresh references, negative controls and acceptance rule. A compatible
second production renderer is still needed for the generator transition
in c4. No previous evidence or criterion status changes here.
