# RT-01 — Public contract-only role transport and evaluator preflight

- **Registry study** `contract-author-and-auditor-trials`, criterion c2.
- **Experiment** `CONTRACT-ONLY-ROLE-TRANSPORT-01`.
- **Status** Completed for the bounded public preflight.
- **Baseline** `6c97c836349369c51a6630618b54a42a5ad1ba09`.
- **Evidence** Exact public assignment CLI replay and a bounded Linux x86-64 process experiment.
- **Decision status** Exploratory. The live trial criterion remains open.

## Question and hypotheses

Can a fixed restricted worker receive the exact public T56 author or T57 auditor inputs, produce the expected file, and hand off that specific output to a separate local evaluator? The [previous preflight](RT-01-CONTRACT-STUDY-HARNESS.md) checks the submitted workspace's file set, original bytes and nonempty UTF-8 output. Its scope follows from the [assignment CLI](../../../agent-test-tasks/assignment.py) and the [public contract-only protocol](../../../agent-test-tasks/CONTRACT-ONLY.md). The [frozen pricing project](../../../agent-test-tasks/examples/projects/pricing.py) is shared, while the briefs and output names differ. Neither a successful submission gate nor a file-name match establishes runtime isolation or quality of reasoning.

## Prior art, alternatives and sources

The [preregistered protocol](CONTRACT-ONLY-ROLE-TRANSPORT-01/protocol.json) fixes the two roles, their expected public placeholder, the exact input identifiers and the role transport controls. It excludes live participant data, hidden assignments and access to a real evaluator environment. [RT-16 worker isolation](../../security/RT-16/RT-16-WORKER-ISOLATION-2026-11-25.md) examines more general process primitives. This replay instead joins an unchanged public task release with a separate transport and evaluator admission check. It proposes no change to the production worker profile.

## Method and assumptions

The experiment first invokes the normal organizer CLI on a clean directory for each role. It prepares the public files, writes the expected placeholder and checks the directory. The runner compares its preparation receipt with the historical preflight archive and independently recomputes the final receipt from file bytes and names. Both original files stay unchanged. No adverse cases are injected into the original harness.

A separate workspace is then prepared from the same CLI. The [fixed C worker](CONTRACT-ONLY-ROLE-TRANSPORT-01/worker.c) receives two inherited read-only descriptors and one write-only descriptor. It successfully requests metadata for an ordinary public marker before applying a syscall allowlist. Under that allowlist it verifies that the metadata request for a distinct inert synthetic evaluator marker returns `EACCES`. It does not read the marker. The allowed operations are sufficient to observe the exact input streams and write the placeholder through the existing output descriptor. The runner checks the two byte streams separately against the original inputs and repeats the ordinary final check. The experiment trusts Linux syscall enforcement, process setup, the compiled worker and the local organizer. The trusted worker is fixed code, with no arbitrary participant program or shell.

The evaluator runs in a separate process after the workspace check. It compares the offered task and final workspace identities with the expected frozen pair before opening either the output or its inert marker. The expected pair gives the output path and the authorized evaluator marker. Each mismatched identity is supplied with absent input paths, so an attempted open would cause a failed process instead of the expected refusal. The evaluator only confirms the known placeholder digest and fixture marker. Its work is independent of the archived assignment CLI's shape check.

```mermaid
flowchart LR
    P["Pinned public task and project"] --> A["Ordinary prepare and expected output"]
    P --> D["Fresh preparation with authorized descriptors"]
    D --> W["Fixed worker restricts new file operations"]
    W --> M["Inert marker metadata returns EACCES"]
    W --> O["Exact placeholder through permitted output descriptor"]
    A --> G["Ordinary final workspace check"]
    O --> G
    G --> F["Freeze task and candidate identities"]
    F --> E["Separate evaluator checks the exact pair"]
    E --> C["Matching pair: confirm placeholder and marker"]
    E --> R["Changed task or candidate: refuse before open"]
```

The figure separates the two normal submissions from the synthetic operating-system observation and the subsequent evaluator input check. The denial occurs only in the restricted fixture. The evaluator controls use inert and absent paths.

## Criteria and observed results

| Scoped test | Expected or falsifying result | Evidence and independent check | Remaining work |
| --- | --- | --- | --- |
| Replay both original public role workspaces | A mismatched historical receipt or failure on the expected output falsifies the baseline connection. | **2 of 2** original checks pass. The preparation receipts match the previous archive. A fresh file manifest independently matches each candidate identity. | Extend comparable transport coverage to the other public projects if adopted for trials. |
| Repeat the same submission through the restricted fixture | Changed bytes, a failed install or an unexpected metadata result falsifies this route. | **4 of 4** input descriptors yield the exact bytes. There are **2 of 2** expected metadata denials and **2 of 2** matching final receipts. The author and audit briefs are 2,456 and 3,211 bytes respectively, with one unchanged 532-byte project in each case. | Production isolation, endpoint configuration and arbitrary participant programs remain unevaluated. |
| Exercise evaluator admission after freezing the candidate | The exact pair must admit, and an incorrect identity must refuse before opening either input. | **2 of 2** exact pairs admit and **4 of 4** controls refuse. The control processes never reach an open of their deliberately absent inputs. | Score clause coverage, false alarms, missed defects and body identification per role on actual submissions. |

The [receipt](CONTRACT-ONLY-ROLE-TRANSPORT-01/evidence.json) stores file and process input identities, dispositions and totals for one run. The totals use two role cases and do not combine reproducibility runs. This is execution evidence for the selected public fixture, with zero participant or model observations. The table and the flow diagram show categorical observations and exact denominators. No timing or rates were measured.

## Limitations

A production deployment still needs independent role access, authorized trial inputs and a scorer of behavioral clauses and fault cases. The fixed fixture inherits explicitly assigned descriptors and never accepts an interactive program.

## Decision boundary

The results distinguish an ordinary final workspace inspection from a restricted preflight and an exact evaluator handoff. Use these as separable checks if configuring isolated trials.

## Reproduction and quality checks

Run from the repository root using CPython 3.12.14, GCC 14.2.0 and Linux 6.18.64 on x86-64. The [runner](CONTRACT-ONLY-ROLE-TRANSPORT-01/run.py) checks the archived Git blobs, compares the previous receipt baselines and generates the raw observations. Exact command options and source hashes are stored in the receipt. For a new compatible environment, preserve its actual tool and artifact identity instead of equating it with the archived environment.

```sh
study=research/language-design/RT-01/CONTRACT-ONLY-ROLE-TRANSPORT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

Two local runs agree byte for byte. The separate manifest reconstruction and absent-path checks address the experiment's assertions. The diagram was inspected against the actual commands and receipts. Hosted Mermaid rendering remains untested.

## Draft impact and traceability

No language or toolchain gate changes follow. This study provides a preflight for the [Stage 7 contract-author and auditor criterion](../../research-management/registry/stage-7.json) and the [adoption plan](../../../PLAN.md#75-developer-experience-and-adoption). Scored trials and independent review of the production launcher remain pending.
