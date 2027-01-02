# RT-16 — Exact release evidence and witnessed publication state

PLAN §7.4 compares the effect of signing, issuer scope and transparency on release admission. This local fixture composes an exact signed build claim, a separately signed checkpoint and a SQLite WAL digest chain of publication statements. An **issuer** is the fixture key role permitted to sign the relevant statement. A **checkpoint** binds the observed log sequence, its digest and the current authority epoch. Separate test keys represent a builder, a witness and a former builder. The experiment uses isolated files and locally generated Ed25519 keys. It evaluates defensive admission for one synthetic release.

```mermaid
flowchart LR
    B["Builder signs exact subject and recipe"] --> A["Check current role and epoch"]
    B --> D["Append statement against exact prior head"]
    D --> C["Witness signs head and epoch"]
    A --> R["Admission of exact release"]
    C --> R
    D --> I["Read verified chain and exact statement membership"]
    I --> R
```

The comparison distinguishes validating a known signature and its artifact digest, validating the issuer's current role and exact recipe, and requiring that exact statement in the chain under a fresh independent checkpoint. The chain binds stable statement bytes rather than the randomized fixture key material. The claim signature is verified separately. Appending compares the exact previous sequence and digest in one write transaction. A prior observer cannot append after the head has moved.

## Results

| Case | Valid signature and subject | Exact current authority | Exact authority and witnessed membership |
| --- | --- | --- | --- |
| Writer closes with an uncommitted head | Accept | Accept | Refuse |
| Committed claim under current checkpoint | Accept | Accept | Accept |
| Earlier exact claim under refreshed checkpoint | Accept | Accept | Accept |
| Prior checkpoint on a later head | Accept | Accept | Refuse |
| Checkpoint signed by the builder | Accept | Accept | Refuse |
| Known key with the former-builder role | Accept | Refuse | Refuse |
| Recorded claim for a different recipe | Accept | Refuse | Refuse |
| Claim signed under an old authority epoch | Accept | Refuse | Refuse |

All eight dispositions agree with the independently assigned policy outcomes. Closing the writer leaves the initially committed head and chain intact on reopen. A second append that uses the initial head loses the compare-and-swap and leaves the first statement intact. A later correctly scoped append advances the head once. Readback after closing verifies each link and exact statement digest. [Runner](SIGNED-PUBLICATION-LEDGER-01/run.py) · [Ledger](SIGNED-PUBLICATION-LEDGER-01/evidence.json)

The existing [build attestations](RT-16-BUILD-ATTESTATION-2026-11-25.md), [trust handoff](RT-16-TRUST-HANDOFF-BOUNDARIES-2026-11-25.md), [proof revocation](PROOF-REVOCATION-01/evidence.json) and [recovery closure](RT-16-RECOVERY-AND-VERIFIED-RESTORATION-2026-11-25.md) reproduce their archived outputs. The [worker launch isolation](RT-16-WORKER-ISOLATION-2026-11-25.md) repeats all 48 launches and 336 field observations, with the host kernel version changing to 6.18.64. Its Landlock capability query remains unavailable in this environment. It therefore supplies only the recorded, bounded launch checks. The [RT-19 recovery authority replay](../../toolchain-and-collaboration/RT-19/RT-19-RECOVERY-AUTHORITY-2026-11-25.md) exercises distinct writers and revocation through 48 schedules. The new fixture tests stale-writer admission and connection close, with the existing hosted fixtures supplying the other client and sandbox controls.

A stricter local policy can require the exact independent role, scope, current authority and verified checkpoint for the requested release. The model leaves recovery under power loss, key establishment and rotation, audit log equivocation detection across organizations, external witness availability, production sandboxing and operational approval as open questions. The expected current authority and target release predicates are trusted inputs to the fixture.

## Reproduction

Use CPython 3.12.14, SQLite 3.53.1 and OpenSSL 3.5.7. Running with Python hash seeds 7 and 37 yields identical machine-readable decisions. The diagram was checked against the signing, persistence and validation paths. GitHub rendering remains unverified.

```sh
fixture=research/security/RT-16/SIGNED-PUBLICATION-LEDGER-01
PYTHONHASHSEED=7 python3 -B "$fixture/run.py" > signed-publication.json
cmp "$fixture/evidence.json" signed-publication.json
```
