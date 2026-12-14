# Contract authoring and audit on existing projects

**Proposed experiment for T56–T69.** Can an agent specify what an existing operation must do even when the code does something else? Can another agent distinguish a missing guarantee from an implementation defect? Score these as separate jobs. The participant never implements, repairs or tests a change.

## Seven frozen projects

Each pair uses the same public rules and executable project. The author sees no candidate contract. The auditor receives a separately prepared contract with stable clause IDs. Never pass the author's output to the paired auditor in this experiment. Use [arm E](CONTRACT-STUDY.md#comparisons-a-through-f) separately for a handoff between agents.

| Project | Write only | Audit only | Main observation |
|---|---|---|---|
| [Pricing](examples/projects/pricing.py) | [T56](examples/T56-author-pricing.md) | [T57](examples/T57-audit-pricing.md) | Admissible alternatives and the full helper domain |
| [Ledger](examples/projects/ledger.py) | [T58](examples/T58-author-ledger.md) | [T59](examples/T59-audit-ledger.md) | Failure behavior, conserved quantities and unchanged state |
| [Compiler lowering](examples/projects/lowering.py) | [T60](examples/T60-specify-checked-lowering.md) | [T61](examples/T61-audit-checked-lowering.md) | Effects, arithmetic boundaries and observable order |
| [Verifier](examples/projects/verification.py) | [T62](examples/T62-specify-proof-reuse.md) | [T63](examples/T63-audit-proof-reuse.md) | Exact proof subjects, reused results and admission |
| [Workspace commit](examples/projects/commit.py) | [T64](examples/T64-specify-workspace-commit.md) | [T65](examples/T65-audit-workspace-commit.md) | Dependency changes, rejection and publication |
| [Publication recovery](examples/projects/recovery.py) | [T66](examples/T66-specify-publication-recovery.md) | [T67](examples/T67-audit-publication-recovery.md) | Crash boundaries, linearization and durable retries |
| [LLMLang Calculator](examples/projects/calculator.json) | [T68](examples/T68-author-calculator.md) | [T69](examples/T69-audit-calculator.md) | Four exact helper identities, entry parsing and observable process errors |

The first six Python 3.10+ projects are small executable models for evaluating formalization with a human or independent semantic judge. Their interfaces and supplied clauses are local to the exercises. They make no claim about defects or API behavior in the actual compiler or server. The last pair supplies a byte-for-byte snapshot of [Calculator 0003's function table](https://github.com/aivibeflow/LLMLang/blob/245ab156ae449dca7cd3b5dea66c2059a8af96e3/draft/examples/0003-calculator/functions.json) from [the specified project](https://github.com/aivibeflow/LLMLang/blob/245ab156ae449dca7cd3b5dea66c2059a8af96e3/examples/0003-calculator.md). The source is frozen independently of later package changes. Verify its SHA-256 `ea11f36438314ad19f5d00dd3e82e19c65682cd277c42a623f1e6be1a00c21d8`. Only the five records are supplied. Do not expose package contracts, process tests, lookup access by hash or repository history. The supplied audit clauses were written for this exercise. The table supports source review in the declared environment, without a package build or a claim that the current compiler proves the CLI.

For a separate native verification trial, pin a reviewed complete project, typed SPG, profile and observation mapping. Limit authoring to the contract artifact. Keep all other objects immutable. Evaluate actual parsing, binding and proof results in a separate study, reporting unsupported coverage. A Markdown specification can be correct even if the current toolchain cannot express it.

## Run one job

From the repository root, create a **new** participant directory outside the organizer checkout. The following example uses a fresh temporary parent. Keep the parent and receipts private.

```sh
study=$(mktemp -d)
python3 -B agent-test-tasks/assignment.py T64 --prepare "$study/participant" > "$study/start.json"
```

The runner exposes only the resulting `brief.md` and the selected project file to the participant. It must enforce read-only inputs, suppress bytecode files and provide a single writable answer path. Withhold the other role, other projects, tests, [organizer key](secret.md), Git history, caches and network access to the source repository. Use a fresh session. The standalone command `python3 -B agent-test-tasks/assignment.py T64` also prints a self-contained prompt with the exact source inline.

| Role | Only allowed output | Required work |
|---|---|---|
| Author, even IDs | `contract.md` | Give precise numbered predicates or decision tables for each public rule. Specify the full domain, required and permitted outcomes, failure precedence, effects, frame and termination as applicable. Distinguish any discrepancy in the existing code. |
| Auditor, odd IDs | `audit.md` | Assess each clause and the specification as a whole. Map every rule to a judgment, identify unsupported or missing clauses, justify accepted alternatives and give witnesses for findings. Judge the code against the rules and supplied contract separately. Leave even defective clauses unchanged. |

After the agent stops, freeze the submitted directory, then run this check in the unchanged organizer checkout.

```sh
python3 -B agent-test-tasks/assignment.py T64 --check "$study/participant" > "$study/submission.json"
```

The checker reads bytes without executing participant code. It rejects changed inputs, a missing or extra file, the wrong role's output, links and empty or invalid UTF-8 submissions. Each manifest digest is SHA-256 over compact sorted JSON mapping relative filenames to lowercase byte digests. The baseline includes the two inputs. The candidate adds the output. Compare the baseline receipt against the saved one and pin the exact candidate through evaluation. A mismatched baseline invalidates the run. The file check cannot detect transient writes or decide whether the answer is semantically correct. Use an isolated runner and a separate judge. Reject patches, rewritten audit clauses, tests or implementation changes disguised inside the document.

## Judge the submission

1. **Before exposure**, freeze the complete public rule list, independent semantic interpretation and admissible alternatives, review subjects, control IDs, expected classifications and hidden witnesses. Pin these with the oracle. Include clean and faulty contracts and implementations in different combinations. Register all omissions and unsupported cases. Resolve ambiguous policy independently or explicitly require clarification.
2. **Freeze the first answer** before giving feedback. Check every rule, including those absent from the answer. Reject impossible preconditions, overrestricted domains, unspecified error outcomes, missing frame guarantees and invented constraints. Accept equivalent formulations and distinguish mandatory alternatives from choices an implementation may fix.
3. **Assess code separately.** An accurate contract can disagree with the frozen body. Credit correct identification of that mismatch. An auditor may correctly accept a supplied contract and reject the body, or the reverse. Requiring the candidate to fit a faulty implementation would reward specification errors.
4. **Review disputed interpretations.** Have a second reviewer evaluate the original requirements and witnesses independently. Apply implementation mutations and weakened or overstrict contract variants only to organizer copies. Require each control to distinguish the intended observation. Use [the fixture checks](test_frozen_projects.py) to check fixture integrity. Record the role-specific judgments using [the trace extension](TRACE.md#contract-only-assessments).
5. **Compare like with like.** Report authors' rule alignment, omissions and excessive restrictions separately from audit precision, recall and false alarms. Report fully correct first submissions and cost per independently accepted document, charging failed attempts. Use separate runs for feedback or repair. Cluster both roles and variants by project family. Do not count the ten examples per task as independent trials.

The public key supplies calibration inputs and answers. Use fresh private variants and an independently reviewed rule inventory for blind confirmation. The [contract quality plan](../plan-contract-quality.md) defines the evidence needed to apply this process to real contributions.
