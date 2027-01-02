# RT-33 — Requiring an exact Boolean replay at workspace preview

**Study** `smt-07-12-proof-checker`, c4 open. REQUIRED-BOOL-01.
The two requested package certificates replayed. With a damaged witness,
the gated preview refused to store a result. On the identical damaged
catalog, an ordinary preview called the solver and generated evidence.
**All three accepted previews reported PARTIALLY_VERIFIED overall.**
Requiring one checked run does not certify the whole workspace.

## Registration and scope

The coordinator confirmed publication of the [protocol](protocol.md),
[collector](collect.py), [independent checker](audit.py) and
[preview filter](../../../../draft/src/server/boolean_requirement.rs)
on PR #1102 at `3faf6e6ea94f382857b3cded2120dd8e9a859a84`, tree
`2572dc56cbdddfb4181f6191f431061cf91b01e1`. The clean detached checkout
matched both identifiers before collection and contained POB-025.
A locked offline [build](evidence/build.log) in an empty external target
produced [binary](evidence/binary.sha256)
`0cf5f7431cc0b89c0660a19fe59ffdefe8c66c69ea75ffd0eeb6c184051e0687`.
Its digest matched again after collection. The [environment](evidence/environment.txt)
records Linux x86-64, CPython 3.12.16, Rust and Cargo 1.85.1,
Boogie 3.5.5, .NET 8.0.22, Z3 4.13.3 and both input table hashes.
There were seven compiler warnings about unused code. No amendments,
retries, omitted cases or unavailable observations.

The [daemon command study](../DAEMON-BOOL-01/REPORT.md) exercised a
diagnostic. Here the ordinary verify_workspace operation takes an optional
pin before recording a preview. Each daemon received its own JSON catalog
derived from a [single seed](evidence/capture/seed.json.gz) imported from
the four shipped packages in [setup](evidence/capture/setup.json).
No workspace from another session supplied data.

## Results

Each linked capture contains the request, response, binary, revision,
elapsed nanoseconds and state file hashes. The four substitution controls
replace just one first-event pin field with its zip counterpart.

| Attempt | Outcome | Catalog | Elapsed ns |
| --- | --- | --- | ---: |
| [First event](evidence/capture/first.json.gz) | Replay | Changed | 9,128,507,550 |
| [Zip](evidence/capture/zip.json.gz) | Replay | Changed | 11,474,742,888 |
| [Run](evidence/capture/run_id.json.gz) | RequiredEvidenceMissing | Unchanged | 13,226,409,197 |
| [Implementation](evidence/capture/implementation_hash.json.gz) | RequiredEvidenceMissing | Unchanged | 13,624,158,218 |
| [Obligation](evidence/capture/obligation_hash.json.gz) | RequiredEvidenceMissing | Unchanged | 15,395,040,439 |
| [Query](evidence/capture/query_digest.json.gz) | RequiredEvidenceMissing | Unchanged | 12,853,870,753 |
| [Future revision](evidence/capture/stale.json.gz) | StaleRevision | Unchanged | 995,436,794 |
| [Damaged, pin required](evidence/capture/damaged.json.gz) | RequiredEvidenceMissing | Unchanged | 12,930,093,727 |
| [Damaged, ordinary](evidence/capture/fallback.json.gz) | Solver and new certificate | Changed | 20,730,539,779 |

The matched damaged inputs share SHA-256
`cd4b044d0d8f872c72c02c6a84a762b9ca4a95b34dd86a8451705fa6461cbad4`.
Index 255 replaces the last first-event witness in both. There were zero
false admissions among six required refusals. Equality of state hashes
measures the catalog only. Solver work and cache effects can precede
rejection. The error reply alone cannot establish which internal checks ran.

```mermaid
flowchart LR
    A[Same damaged history] --> B[Require first-event replay]
    A --> C[Ordinary preview]
    B --> D[RequiredEvidenceMissing and unchanged catalog]
    C --> E[Solver checked first event and generated evidence]
    E --> F[Stored partially verified preview]
```

Each accepted response contained 49 sequence rows marked VERIFIED. The
two exact previews each reported two replayed Boolean certificates.
The fallback reported one replay and one generation. The remaining
47 rows in each lacked certificate_evidence. Of those, 18 had solver_check
true and 29 had it false. A false flag by itself cannot establish independent
checking. These are row counts within the same package, not independent
samples of solver correctness.

## Independent check and cost

The [registered audit](evidence/audit.txt) reconstructed the two keys
from historical wires and manifest fields, checked the package obligation
links and zero witness vectors, reconstructed the damaged input and
checked every outcome. It rejected omission, duplication, changed subject,
revision, verdict and state. All nine attempts matched. This fixed census
has no population estimate or performance ranking.

Five setup calls took 10,691,487,126 ns in total. The nine case intervals
including daemon lifetime summed to 110,358,799,345 ns. Both are inside
the collector wall interval. The build, collector and audit each exited
zero. Their respective wall intervals were 445,445,307,711 ns,
122,463,148,959 ns and 1,266,626,565 ns. The [cost script](evidence/counts.py)
reads all raw attempts and phase receipts without starting a server.

```sh
study=research/formal-verification/RT-33/REQUIRED-BOOL-01
python3 -B "$study/evidence/counts.py"
```

For the original commands and budgets see the [protocol](protocol.md).
The captured tree and binary identify this execution. The compiler,
daemon, host, source lowering and historical wire origins remain trusted.

## Open production work

The opt-in request checks one historical run. It does not set a persistent
policy, gate commit_workspace, cover models or demonstrate applicability
after a genuine source change. The stale control requested a future
revision. Keep c4 and related integration c3 open. Next test a complete
obligation inventory at preview and commit, with pinned source, polarity,
assumptions and independent proof or model validation. Exercise source
edits and unsupported routes explicitly before any promotion.
No normative decision changes.
