# RT-38 public X64 proof workflow evidence at the pinned l4v revision

The [upstream source baseline](RT-38-SEL4-X64-UPSTREAM-BASELINE.md) binds the seL4 17.0.0 inputs and records the storage-limited local replay. This follow-up asks what the official GitHub Actions records can establish about execution at that l4v revision while the independent proof environment is unavailable. It audits public status metadata and the exact workflow source. Public CI success, exact job input recovery and independent prover replay have distinct evidence scopes under [X64-M0](../../../PLAN.md#651-sel4-x86-64-end-to-end-verification-rt-38-extension).

```mermaid
flowchart LR
  Release[17.0.0 manifest names a pinned l4v revision] --> Match[Compare workflow run and job commit fields]
  Workflow[Exact proof-deploy workflow source] --> Match
  Match --> Jobs[Identify successful X64 proof job phases]
  Jobs --> Logs[Check available log artifact metadata]
  Logs --> Scope[Record official status and unresolved run inputs]
  Release --> Replay[Independent local X64 replay remains open]
```

The workflow at `12c300e75bb0ca0c82f76496fafacd7e614c0aba` obtains a frozen source selection through a `devel.xml` checkout action. It passes that XML to the X64 matrix jobs and specifies two domain-count entries, default and 1. The published workflow refers to its proof action with a floating `master` reference. The archived workflow file establishes this configuration route. The actual resolved XML, proof action commit and per-session check details require the job logs or a separate exact receipt.

## Observed public results

| Official run | Trigger | X64 status |
| --- | --- | --- |
| [40997518952](https://github.com/seL4/l4v/actions/runs/40997518952) | Push | Default and 1-domain `Proofs` steps succeeded |
| [40998086597](https://github.com/seL4/l4v/actions/runs/40998086597) | Repository dispatch | Default and 1-domain `Proofs` steps succeeded |
| [41129766894](https://github.com/seL4/l4v/actions/runs/41129766894) | Repository dispatch | Default and 1-domain `Proofs` steps succeeded |

All six matching jobs have the pinned l4v `head_sha` and an observed successful `Upload logs` step. The push workflow metadata identifies two corresponding log archives of 221,877,206 and 221,889,324 bytes with recorded digest strings. Their payloads were outside this check. The official job-log redirects returned HTTP 403 from the current environment. The metadata does not establish that the exact 17.0.0 kernel and Isabelle revisions were used in each job. It also does not distinguish a fresh checked theorem from a cached step or establish which local replay targets in the X64 plan were exercised. There were zero local proof sessions in this study.

The official records corroborate that the upstream proof workflow reported success for the selected X64 job variants. A stronger checking route would use the exact job setup and per-session logs, then rerun the pinned release workbench with explicit proof flags and verify its results independently. The [ELF pilot](RT-38-X64-HIGHER-HALF-ELF.md) remains a separate load-layout result. No binary correctness, security or complete X64 configuration claim follows from the job status.

The [later official-job log recovery](RT-38-SEL4-X64-OFFICIAL-JOB-LOGS.md) obtains decoded logs through the connector for the two push jobs. It records the reported target coverage, actual manifest inputs and cache restoration, and independently compares the observed source trees with the release pins.

## Reproduction

Use CPython 3.12.14. The [captured metadata](SEL4-X64-UPSTREAM-CI-01/metadata.json) retains only public job, artifact and workflow scope fields. The [checker](SEL4-X64-UPSTREAM-CI-01/check.py) validates those fields and derives the [receipt](SEL4-X64-UPSTREAM-CI-01/evidence.json), including the exact workflow blob identity. Hash seeds 37 and 91 reproduced the receipt. An optional fresh capture uses GitHub CLI and may observe changes to artifact retention status. It queries public metadata and does not retrieve the job log payloads.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-UPSTREAM-CI-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" > "$out"
cmp "$study/evidence.json" "$out"
```

The diagram was checked against the status and scope distinctions. Hosted rendering was outside local validation.
