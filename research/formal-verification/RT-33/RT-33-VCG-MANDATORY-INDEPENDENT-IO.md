# RT-33 evidence strength of the mandatory independent libc I/O leaf

- **Registry study ID:** `vcg-10-migration`
- **Research item:** RT-33 / VCG-10 c4 / VCG-MANDATORY-INDEPENDENT-IO-01
- **Status:** Executed one exact mandatory I/O subroute; complete cohort qualification open
- **Outcome:** Bounded runtime evidence and conditional verification
- **Decision status:** Existing [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
- **Baseline:** `9048fc90632ccc58660bcb3f3eebf4dd26ed01c6`, detached sparse worktree
- **Evidence type:** Executable, source and artifact correspondence
- **Updated:** 2026-12-19
- **Normative boundary:** Research only. Existing admission and CI gates apply.

The [VCG-10 c4 workload review](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) asks which exact mandatory legacy subjects have comparable evidence at their original strength. The [earlier workflow matrix](RT-33-VCG-MANAGED-CI-COVERAGE.md) identified eight managed job instances and left both selected I/O fixtures uncovered by a matching local replay. This study records one exact leaf of the retained `check_libc_io` scenario, its platform binary and behavior, and its actual proof and publication dispositions.

## Criteria and evidence

The [preregistration](VCG-MANDATORY-INDEPENDENT-IO-01/preregister.json) pins the scope and falsifiers before replay. The question is whether the maintained independent libc leaf supplies strong enough evidence to count as a qualified required workload. An independent executable with successful tests can still carry unclosed semantic assumptions.

| Criterion | Falsifying observation | Observed result and scope | Exact evidence and independent check | Remaining work and applicability |
| --- | --- | --- | --- | --- |
| I1 · Match current selector and executable correspondence | A changed workflow selector, authored fixture or server build input makes the archived comparison inapplicable. | The retained server matrix still selects `io → exercise_io → check_libc_io` and `check_shared_errno`. The exact independent leaf was selected within `check_libc_io`. | The [runner](VCG-MANDATORY-INDEPENDENT-IO-01/check.py) compares the server and Linux workflow bytes to the observed legacy revisions, reconstructs the current I/O selector with an independent Python AST read, and compares relevant server/library build inputs against the prepared server source. The [receipt](VCG-MANDATORY-INDEPENDENT-IO-01/evidence.json) pins the prepared executable and package tree IDs. | Applies at `9048fc90` to this selector and archived server executable. Fresh compiler qualification or a change to source, package content or policy needs a new comparison. |
| I2 · Observe the actual source and proof boundary | A changed stored body, missing scope or suppressed assumed primitive or syscall would invalidate the evidence classification. | The Toolchain body matches the maintained authoring text and verifies as `PARTIALLY_VERIFIED`. It reports four assumed primitive boundaries and 14 assumed syscall contracts. Commit succeeds and reimport returns the same snapshot with disposition `unchecked`. | The runner reads the stored body from MCP, compares it with the maintained authoring function's independently parsed source literal, and captures the actual verification and reimport fields. The receipt records the emitted boundary statuses and exact body and dependency identities. | These assumptions require independent discharge or explicit qualified policy before unconditional source admission. The same snapshot ID and executable output provide different evidence from renewed proof closure. |
| I3 · Retain maintained runtime assertions and optimized artifact identity | Different stdout or exits, a dynamic interpreter or provider edge, or identical executable text after the optimization comparison. | Both O0 and O3 independent builds pass all four unchanged input cases. Independent ELF inspection finds no interpreter or dynamic segment. The two exact text sections differ. | The runner executes the maintained `run_independent` check and independently derives the expected I/O and status from the bounded buffer contract. It independently parses ELF program headers and section names to verify static structure and text identity. | Eight concrete executions establish the stated buffer and covered I/O behavior within the fixture. They leave universal error/effect semantics, kernel syscall implementation and proof-to-native-binary correspondence open. |
| I4 · Account for all retained workload classes at their actual strength | A retained mandatory workload is absent from review, or an unrelated proof or executable observation is counted as full qualification. | All eight prior managed workload classes are reconciled below. The new evidence covers one independent leaf inside the `io` suite. | The receipt binds prior matrix evidence to unchanged server/Linux selectors and records the current required workflow delta. The table makes the coverage assessment at the level of each selected job. | Full current equivalence of every required workload, separate acceptance review and c5 clean build/install/verification/publication remain open. |

## Exact method and observations

The archived server at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` has the same checked server/library source and Cargo build inputs as the pinned workload baseline. The runner additionally verifies the server executable's SHA-256. It uses the ordinary maintained MCP authoring and import functions and inherited archived managed-tool discovery. The term **independent** is the executable runtime profile. It does not imply dependency-free Toolchain setup or c5 qualification.

```mermaid
flowchart LR
  CI[Required server io selection] --> Route[Maintained libc I/O fixture]
  Route --> Leaf[Independent libc leaf]
  Leaf --> Verify[Exact SPG body and partial verifier report]
  Verify --> Publish[Commit and reimport same snapshot]
  Publish --> Build[Independent O0 and O3 ELF]
  Build --> Runtime[Four maintained input and output cases each]
  Runtime --> Review[Bounded workload evidence]
  Verify --> Trust[Primitive and syscall assumptions remain]
  Route --> Other[Hosted libc and shared errno remain separate]
```

The observed graph attaches the executable result to the exact authored subject. The four assumed primitive boundaries are `builtin__syscall`, `builtin__libc_task_errno_slot`, `builtin__libc_thread_errno_slot` and `unsafe_source`. The 14 named syscall assumptions cover read, write, close, lseek, pread64, pwrite64, dup, fsync, truncate, ftruncate, fchmod, openat, dup3 and pipe2. The trusted kernel behavior of these operations lies beyond the replay's evidence. The source matching and receipt audit do not remove those assumptions.

| Input | Bytes | O0 exit and stdout | O3 exit and stdout |
| --- | ---: | --- | --- |
| `abc` | 3 | 0, `abc` | 0, `abc` |
| `abx` | 3 | 38, empty | 38, empty |
| `abc` and 4,093 zero bytes | 4,096 | 0, `abc` | 0, `abc` |
| `abc`, 4,092 zero bytes and a final `ff` byte | 4,096 | 38, empty | 38, empty |

All eight stderr results were empty. The maintained executable also checks the errno and syscall behavior internally before returning the listed status. A successful exit means those checked branches took their expected path for that input. It is not an unconditional theorem of the kernel's future behavior. The O0 ELF has 21,728 bytes and O3 has 13,376 bytes in both replays. The two replays produced the same authored body and implementation identity, the same executable text at each level and all the same exits and bytes. The exact full ELF hashes and fresh published and generated-builtin snapshot IDs differ across replays. The [seed 37](VCG-MANDATORY-INDEPENDENT-IO-01/raw-37.json) and [seed 91](VCG-MANDATORY-INDEPENDENT-IO-01/raw-91.json) receipts retain those differences. The build request, publication and reimport share the exact fresh snapshot within each run. Stable executable text and the observed behavior do not establish identical binaries across runs.

## Mandatory workload coverage review

The previous managed workspace recipe and workload list bound the historical observations to earlier hosted runs. The current server and Linux job workflow bytes match that observed selection; the required aggregate source adds registry checks. That source match is evidence for which workloads are retained and supplies no observed current hosted job result.

| Retained managed group | Strongest exact scoped evidence retained here | Boundary left open for migration |
| --- | --- | --- |
| Server authoring | The [mandatory scalar call](RT-33-VCG-MANDATORY-SCALAR-CALL.md) and [cold import](RT-33-VCG-SCALAR-COLD-IMPORT.md) replay match the first retained subjects and distinguish detached proof from ordinary publication. | Equivalent ordinary admission for the full authoring group and its catalogue, transport and compiler fixtures. |
| Server numeric | The [native route inventory](RT-33-NATIVE-VCG-ROUTE-INVENTORY.md) matches the state mutation fixture. The [deadline publication replay](../RT-36/RT-36-TOOLCHAIN-DEADLINE-PUBLICATION.md) tests the recovery subject. | The full selected conversions, square roots, numeric ABI and build controls. |
| Server ABI | The [managed matrix](RT-33-VCG-MANAGED-CI-COVERAGE.md) distinguishes dependent records that build under limited discovery from a layout proof requiring the archived managed verifier. | Target-dependent scalar layout proof with matching native refusal and complete retained group. |
| Server I/O | This study gives exact independent libc execution through normal publication, with eventual evidence class partial. | Hosted libc file, cancellation, TLS, export and pthread tests and the separate shared-errno scenario. Neither is executed here. |
| Server scheduling | The [native concurrency pilot](RT-33-VCG-CLEAN-CI-ACCEPTANCE.md) exercises related hosted-thread and atomics scenarios in a different selected job. | All nine exact scheduling callsites with their existing runtime, publication and refusal assertions. |
| Linux Rust | The [managed matrix](RT-33-VCG-MANAGED-CI-COVERAGE.md) identifies the two locked Cargo test sets. Existing exact focused runs are subsets. | Full required test commands and their current Binaries and proof-related environments. |
| Linux packages | The [clean CI pilot](RT-33-VCG-CLEAN-CI-ACCEPTANCE.md) reproduces the exact 358-entry syscall catalogue and the [native inventory](RT-33-NATIVE-VCG-ROUTE-INVENTORY.md) matches an initialized-storage fixture. | Equivalent preserved proof, build and publication evidence for the complete selected native package scenario set. |
| Linux migrations | The [managed matrix](RT-33-VCG-MANAGED-CI-COVERAGE.md) pins the v8, v9, v11 and archived alias migration sequence. | Execution of the exact archived inputs with the current converter, compilation, and preserved package identity and refusal checks. |

The study improves evidence for c4 by identifying an exact cell with normal publication, scoped proof assumptions and native behavior. Full mandatory workload equivalence remains unsupported. The alternative of inferring coverage from a successful standalone executable would assign stronger evidence than this fixture declares. Evidence that would change the c4 conclusion includes comparable ordinary route results, independent proof or explicitly compatible trusted assumptions, and preserved negative controls for the remaining workload cells.

## Reproduction and review

Use CPython 3.12.14, x86-64 Linux, the archived server executable and ordinary Toolchain compiler environment with the pinned archived Boogie, Z3 and .NET paths. The runner imports the maintained fixture functions from an exact reachable checkout, with package sources verified against Git. It executes only the selected independent leaf. No full required CI, clean no-managed rebuild or unexecuted I/O branches are inferred. The largest post-build sample of retained files was 1,755,869 bytes, below the approximately four MiB scratch target. This measurement samples the experiment tree after the builds and omits transient high-water disk and memory usage.

```sh
study=research/formal-verification/RT-33/VCG-MANDATORY-INDEPENDENT-IO-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$ROOT" "$LLMLANG_SERVER_RESEARCH" \
    > "$out/raw-$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/raw-37.json" "$out/raw-91.json" > "$out/evidence.json"
jq -S 'del(.raw_run_variants)' "$out/evidence.json" > "$out/new-stable.json"
jq -S 'del(.raw_run_variants)' "$study/evidence.json" > "$out/archived-stable.json"
cmp "$out/new-stable.json" "$out/archived-stable.json"
```

| Quality gate | Local review |
| --- | --- |
| Q1 traceability | Pass for named source revision, selector, package trees, tool fingerprints and exact scope. |
| Q2 checkable method | Pass for maintained MCP calls and independently decoded ELF and payload results. |
| Q3 classification | Pass for scope, assumptions, actual verification status and distinct post-import disposition. |
| Q4 falsifiers | Pass for the two malformed buffer controls per optimization and the actual partial-verification boundary. Full-current-workload equivalence remains unmeasured. |
| Q5 decision-safe conclusion | Pass for the bounded workload classification. No migration or c5 pass claimed. |

The independent payload oracle and ELF reader share the fixture's stated input/output and architecture assumptions, and consume the exact prepared executable bytes. The [receipt comparator](VCG-MANDATORY-INDEPENDENT-IO-01/compare.py) checks within-run publication, reimport and build identity before extracting the explicitly listed fresh fields. Any other replay difference fails comparison. Current applicability was reviewed at the pinned baseline. Hosted diagram rendering and separate human approval were outside this local replay.
