# RT-38 — Actual inputs in two official X64 proof jobs

- **Registry study** `x64-m0-upstream-refinement/c3`
- **Experiment** `RT38-X64-OFFICIAL-JOB-LOGS-01`
- **Baseline** `b4e986e7e8e70698edc0621506a633986cccb67a`
- **Evidence** Public official-job log excerpts, resolved source selection and independent Git tree reconstruction
- **Decision status** Exploratory under proposed [ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md)

The earlier [official status review](RT-38-SEL4-X64-UPSTREAM-CI.md) corroborated successful X64 jobs at the desired l4v revision. It could not identify the actual selected kernel and Isabelle inputs or which sessions used saved heaps. The [preregistered scope](X64-OFFICIAL-JOB-LOGS-01/protocol.json) at `1f676638` selected the default and one-domain jobs of the same upstream push run. This follow-up asks how closely their actual inputs match the proposed independent replay and whether the public job logs establish fresh proof coverage.

The configured GitHub connector retrieved decoded text for both exact job IDs. The [retained excerpts](X64-OFFICIAL-JOB-LOGS-01/public-excerpts.json) record original line numbers, digest and byte count of each decoded response, five relevant full manifest pins and the reported test rows. The setup lines identify the GitHub action resolution as `1d96d20092526f3d1403561a16ce9d7c1aeee397`. The action's later proof checkout and caches are visible in the available text without a full execution trace. The action log records the manifest input and the public child runner reports its matching abbreviated checkout IDs.

~~~mermaid
flowchart LR
    J["Two exact official X64 push jobs"] --> L["Read manifest, runner targets and reported test rows"]
    R["Independent release and observed Git trees"] --> D["Reconstruct exact directory identities and source differences"]
    L --> A["Audit applicability to the pinned independent replay"]
    D --> A
    H["Logged saved Isabelle heap restoration"] --> A
~~~

## Observed scope and identity differences

| Dimension | Default-domain job 123874148090 | One-domain job 123874148167 |
| --- | --- | --- |
| Runner arguments | X64, empty explicit domain override | X64, explicit domain override 1 |
| Named reported dispositions | 38/38 passed, including all 16 targets selected by the independent preflight | 38/38 passed, including the same 16 targets |
| Restoration before tests | 25 named heap files, including ASpec, ExecSpec, Refine, CSpec and CRefine | 25 named heap files, including the same five |
| Explicit permissive-proof setting lines in the decoded output | Zero found for the inspected settings | Zero found for the inspected settings |

The default-domain row records the empty argument. It does not derive the effective numerical domain count. Both jobs restore architecture-scoped Isabelle heaps from an Arm64 Poly/ML path. The X64 reported scope identifies the target, not the architecture of the proof provider. The logs show that the corresponding tests passed. They do not establish whether each associated heap was then rebuilt or consumed as saved input, nor which per-theory settings governed checking. Absence of explicit option lines supplies no proof that permissive modes were disabled.

| Subject | Official jobs | Pinned independent release | Exact comparison |
| --- | --- | --- | --- |
| l4v | `12c300e75bb0ca0c82f76496fafacd7e614c0aba` | Same | Full manifest identities agree. |
| seL4 | `29f941764d2a3da28cef6c4b2ef3e534df2ec63e` | `62e345c240a15671484530b4e6e069ce266c28d7` | The release is one commit after the observed revision. Only `CHANGES.md` and `VERSION` differ as tracked leaf entries. |
| Isabelle | `f08e9cceda0a8f8e7ecedb81385c86a21404b003` | `e64f55a6b7d0e803f73f13e346e7630f3f021dc8` | The observed revision is 16 commits after the release pin. There are 65 changed leaf entries, including 11 under `src/Pure/`. |

The selected HOL and Poly/ML manifest revisions also match the pinned release entries. The exact seL4 metadata-only difference supports applicability of tracked kernel source bytes. It leaves environment, generated proof input and built artifact identity as separate questions. The Isabelle comparison excludes the interpretation that the observed revision differs from the pin only in documentation. It makes no claim about the correctness or effect of any proof-engine change.

## Independent verification and remaining criterion

The [checker](X64-OFFICIAL-JOB-LOGS-01/check.py) verifies the prior official job metadata and exact preflight sources, recomputes the test counts and reconstructs every directory object from the acquired recursive tree projections. The recomputed object IDs match the official Git commit tree IDs and the per-leaf differences agree with the separate compare API. The [commit and tree records](X64-OFFICIAL-JOB-LOGS-01/commits.json) and [independent receipt](X64-OFFICIAL-JOB-LOGS-01/evidence.json) retain the exact revisions and changed entries. Two Python hash seeds reproduced identical receipts.

| Criterion | Checked scope | Open |
| --- | --- | --- |
| c3 · Independently execute the complete exact X64 proof stack without skipped or admitted proofs | Public job logs give actual checked-out source pins, restored heap names and reported results for both jobs. Exact Git tree comparison resolves both release deltas. | Run the release-pinned Isabelle independently with fresh verified dependencies and actual effective proof options. Record per-session results and checked theorem coverage for the selected PC99 configuration. |

Use CPython 3.12.14 with the baseline available in Git and the archived projections alongside the checker. Reproduction works offline. The report presents categorical results and exact counts. It adds no new native proof, performance or security measurement. [Default official job](https://github.com/seL4/l4v/actions/runs/40997518952/job/123874148090) · [One-domain official job](https://github.com/seL4/l4v/actions/runs/40997518952/job/123874148167)

~~~sh
study=research/runtime-and-systems/RT-38/X64-OFFICIAL-JOB-LOGS-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" | cmp - "$study/evidence.json"
done
~~~
