# RT-00 — Exact baseline pins and executable study revisions

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) requires tracing gaps to exact revisions. After a malformed reference was recovered in the [ADR status study](RT-00-ADR-STATUS-REFERENCES.md), this audit checks research baseline fields at branch revision `fdc0c642d4c8f37252906ffa4d41b28b02063ecd`. It distinguishes the base used for a study from the later revision that contains the runnable experiment. A valid Git object alone cannot establish that the recorded code ran at that revision.

~~~mermaid
flowchart LR
    P["Extract internal and upstream baseline references"] --> G["Resolve exact objects or pinned upstream source"]
    G --> T["Resolve the revision that contains the executable study"]
    T --> C["Replay exact fixture or compare the pinned tree"]
    C --> R["Retain the reference, observations and remaining limitations"]
~~~

## Reference census

The scanner finds 209 metadata occurrences of 133 distinct full commit strings across 1,347 research Markdown and MDX files. Of these pins, 130 resolve to internal commit objects after fetching the named public history, two identify exact upstream seL4 release sources, and one is a malformed internal reference. Links and short IDs in arbitrary prose, incomplete record fields, and the semantic claims in those documents remain outside the census.

| Initially unresolved | Outcome |
| --- | --- |
| RT-11 measurement study | The stated hash did not resolve. The original timing ledger names the actual PR #411 merge, whose subject independently confirms the PR. The published timing runner is in PR #420. |
| RT-24 merge-tree source completeness | The full hash resolves when fetched from the repository. Its parent matches the named main baseline. The test fixture was added at the later publication commit. |
| Scenario 16 historical research | Fetching `research/all` supplies the exact recorded commit. This checks the search input's availability. The prior search still supplies the topic findings. |
| RT-05 public interface proposal | The original PR #433 head resolves after fetching the public pull ref. The original and integrated commits have the same tree, matching the report's claim. |
| seL4 and l4v | Both explicit revisions match the pinned release manifest and supply the retrieved upstream source files. The availability check does not rebuild Isabelle or validate the implementation. |

The same exact archive check at Python hash seeds 37 and 91 produces identical evidence. The [ledger](RESEARCH-BASELINE-PINS-01/evidence.json) includes every counted field with source path, line and digest. It also preserves the two upstream file digests and immutable manifest revision.

## Executed checks

The [RT-11 report](../../toolchain-and-collaboration/RT-11/RT-11-ACTION-TIMING-INSTRUMENTATION-2026-11-24.md) now separates the PR #411 base from the version of `binding_build_benchmark.py` published in PR #420. The base driver lacks the timing switch. Two runs of the published driver match all 24 archived linkage and phase action counts and the witness distinguishing compilation from behavioral proof reuse. Clean-build semantics agree in both runs. The original timing samples and their interpretation remain in the original ledger. The new evidence is the categorical projection, with no pooled timing numbers.

The exact [RT-24 publication](../../toolchain-and-collaboration/RT-24/RT-24-MERGED-TREE-SOURCE-COMPLETENESS.md) contains the seven-test fixture absent from its valid earlier base. All seven tests pass from the published archive. They check missing exact call targets, reconstruction with retained history, missing source occurrences, slot identity and same-semantics replay at a different physical tree. This is a new run with Git 2.56.1. The original report names Git 2.52.0. The result provides a version-separated reproduction within the fixture's closed declaration schema.

## Reproduce

Use Git 2.56.1, CPython 3.12.14, Debian GCC 14.2.0-19 and Linux x86-64. The [checker](RESEARCH-BASELINE-PINS-01/check.py) independently checks Git metadata, exact source outputs, executable chronology and the numeric action-count projection. The flow diagram was checked against the process. Hosted rendering was not tested.

~~~sh
fixture=$PWD/research/research-management/RT-00/RESEARCH-BASELINE-PINS-01
work=$(mktemp -d)
git fetch --no-tags origin refs/heads/research/all refs/pull/433/head 66863d1684fa366425c36961d60c57395c0511d0
curl -fsS https://raw.githubusercontent.com/seL4/verification-manifest/769124de60692b1ad9f52596a1db439f4fccd8f6/17.0.0.xml -o "$work/sel4-release17-pinned.xml"
curl -fsS https://raw.githubusercontent.com/seL4/l4v/12c300e75bb0ca0c82f76496fafacd7e614c0aba/README.md -o "$work/revision-l4v.txt"
curl -fsS https://raw.githubusercontent.com/seL4/seL4/62e345c240a15671484530b4e6e069ce266c28d7/CMakeLists.txt -o "$work/revision-seL4.txt"
mkdir -p "$work/rt11" "$work/rt24"
source=research/PROTOTYPES/DEPENDENCY-GRAPH-01
git archive e8a197a84262eca430b4549ee1d28c1cfdd8fbdd "$source" | tar -xf - -C "$work/rt11"
git archive 017e64b87c87371309197a392165258b8b088dd1 "$source" | tar -xf - -C "$work/rt24"
(cd "$work/rt11/$source" && python3 -B -m src.binding_build_benchmark --timings --repeat 2 --output "$work/rt11-baseline-replay.json")
(cd "$work/rt24/$source" && python3 -B -m unittest -v tests.test_rt24_merge_tree_gate) > "$work/rt24-publication-tests.log" 2>&1
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" "$work" > "$work/results.json"
cmp "$fixture/evidence.json" "$work/results.json"
~~~

## Registration history in PR 1090

At `880badf2bbc31db96039658d7b6e9729ae80011e`, 735 Markdown and MDX files under `research/` had been added since `6cde2554`. A review of hexadecimal identifiers in those files found 116 internal revision references in 87 documents without a matching commit in that tip's ancestry. The table records the original references even if a report has since been corrected. **Published** identifies a reachable commit containing the exact document at the audit tip. It lets a reader retrieve the reported method and results. It establishes neither the order of acquisition and registration nor the identity of an unavailable working tree.

The scan found 263 distinct lowercase hexadecimal tokens of 7 to 40 characters without a matching ancestor prefix. Reading the surrounding text identified references to an internal protocol, addendum, selection, input freeze, experiment baseline or early result. The other 147 tokens included external revisions, digests, blobs, numbers, machine bytes, generated Git fixtures, synthetic merges and references in earlier historical investigations. The script repeats the scan and checks the reviewed selections against Git history and the historical registry. It cannot classify new identifiers by meaning. Unavailability in this history leaves open the possibility of a surviving copy elsewhere.

The [POB-040 route census](../../formal-verification/PROOF-OBLIGATION-BENCHMARK/CURRENT-ROUTE-CENSUS.md) already documents a file-based fallback for `32123db4`. The [ADR audit](RT-00-ADR-STATUS-REFERENCES.md) covers the original transcription error `4b253db6`. The [Scenario 16 archive](RT-00-SCENARIO-16-ARCHIVE-2026-12-18.md) requires a separate historical `research/all` tip `da4e6554` outside this ancestry. These remain separate from the registration count.

Of 31 studies newly marked complete since `f65b79c8`, nine had a criterion citing one or more affected reports. This is an evidence dependency. The consequences depend on what each criterion requires.

- For `source-blind-reconstruction/c2`, `context-recovery-trials/c2` and `syntax-profile-trials/c2`, check the packet, prompt, judge and diagnostic boundaries before using the results as prospective trials.
- For `guidance-dependent-fields/c2`, `lmql-operation-constraints/c2`, `outlines-typed-schemas/c2` and `xgrammar-conformance/c3`, separate archived runs from claims that tasks, constraints or controls were set before acquisition or replay.
- For `dspy-instruction-optimization/c2`, the published selection and test outputs allow a retrospective calculation. The development decision needs an independent timestamp or a new held-out run to establish selection before testing.
- For `backend-mode-alternatives/c3`, the ORC scope's ordering is unverified. The separate guest AOT scope explicitly supplies `f89651be` for the four receipt blobs. That substitution addresses content recovery only.

Two scope files and the original reports for POB-039, Alethe mixed-state premises, shared-function LIA, the PC99 M1 census, tracked-import restart and tracked-package sync cost are preserved as inputs for later checks. This audit qualifies their revision claims without changing those inputs. The RT-11 metadata consumer's earlier replay can be read at `d2f666da`. The PC99 passive-quantum baseline and combined-manifest detached rerun each require a separately verified tree to recover their original execution environment.

Where timing matters, recover the original registration and result with verifiable ordering or register a new protocol before collecting fresh data. Retain the protocol, inputs, scoring rules and any development selection in a published ancestor of the result. Before a squash or rebase, archive that history under a durable reference or preserve independently timestamped receipts binding the original bytes. Check the resulting history again after integration. Replaying an archived package alone cannot recover the original chronology.

### Reviewed references

| Document at audit tip | References absent from ancestry | Published |
| --- | --- | --- |
| [research/compiler-and-translation/RT-13/MODE-COMPARISON-COMPLETION-01/scope.md](../../compiler-and-translation/RT-13/MODE-COMPARISON-COMPLETION-01/scope.md) | `c6f5106adf9a0a1c35f70a5f9787c838c4ce9337` | `489f4f22` |
| [research/compiler-and-translation/RT-13/PIPE-EOF-PORTABILITY-01/REPORT.md](../../compiler-and-translation/RT-13/PIPE-EOF-PORTABILITY-01/REPORT.md) | `8088b993fc11322eb3023d26b358d114ee1f71b6` | `8b162e75` |
| [research/compiler-and-translation/RT-13/RT-13-MODE-ORC-REGISTERED-ORIGINS.md](../../compiler-and-translation/RT-13/RT-13-MODE-ORC-REGISTERED-ORIGINS.md) | `71f4a241` | `dcfbc668` |
| [research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-039-ORDINARY-JOINT-GATE.md](../../formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-039-ORDINARY-JOINT-GATE.md) | `947d5dc2`, `6adeeef7` | `489f4f22` |
| [research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-DIRECT-SOURCE-MODEL.md](../../formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-DIRECT-SOURCE-MODEL.md) | `e84c75e3509c` | `010724e9` |
| [research/formal-verification/RT-07/RT-07-ALETHE-MIXED-STATE-PREMISES.md](../../formal-verification/RT-07/RT-07-ALETHE-MIXED-STATE-PREMISES.md) | `b1fae830` | `c884fbba` |
| [research/formal-verification/RT-07/RT-07-MUTABLE-CURSOR-CERTIFICATE-BOUNDARY.md](../../formal-verification/RT-07/RT-07-MUTABLE-CURSOR-CERTIFICATE-BOUNDARY.md) | `d79616f0` | `51c6cc70` |
| [research/formal-verification/RT-32/RT-32-ORDINARY-PORTABLE-PREMISE-LIFECYCLE.md](../../formal-verification/RT-32/RT-32-ORDINARY-PORTABLE-PREMISE-LIFECYCLE.md) | `84aab65b` | `4c68f734` |
| [research/formal-verification/RT-32/RT-32-TWO-EDGE-PREMISE-AUTHORITY.md](../../formal-verification/RT-32/RT-32-TWO-EDGE-PREMISE-AUTHORITY.md) | `71f679bd` | `b4e986e7` |
| [research/formal-verification/RT-33/RT-33-F16-ZERO-CLAIM-BOUNDARY.md](../../formal-verification/RT-33/RT-33-F16-ZERO-CLAIM-BOUNDARY.md) | `4255e137` | `51c6cc70` |
| [research/formal-verification/RT-33/RT-33-F32-VERIFIER-CATALOG-RESTART.md](../../formal-verification/RT-33/RT-33-F32-VERIFIER-CATALOG-RESTART.md) | `c5b23bdb`, `42502f63` | `4139b8bb` |
| [research/formal-verification/RT-33/RT-33-F80-COPYSIGN-CORRESPONDENCE.md](../../formal-verification/RT-33/RT-33-F80-COPYSIGN-CORRESPONDENCE.md) | `c02355bd`, `6977cf7e` | `6a87c588` |
| [research/formal-verification/RT-33/RT-33-SMT-LRAT-CLEAN-SEED.md](../../formal-verification/RT-33/RT-33-SMT-LRAT-CLEAN-SEED.md) | `741891de`, `218126bf` | `0bbb18f0` |
| [research/formal-verification/RT-33/RT-33-SMT-SHARED-FUNCTION-LIA.md](../../formal-verification/RT-33/RT-33-SMT-SHARED-FUNCTION-LIA.md) | `696cabd4`, `0fb8d051`, `64d19bed` | `ee8451e2` |
| [research/formal-verification/RT-33/RT-33-SMT-STATE-CERTIFICATE-REVISION.md](../../formal-verification/RT-33/RT-33-SMT-STATE-CERTIFICATE-REVISION.md) | `3fb9d700` | `abe59a43` |
| [research/formal-verification/RT-33/RT-33-SMT-STATE-POLARITY.md](../../formal-verification/RT-33/RT-33-SMT-STATE-POLARITY.md) | `6cf220bc` | `8f7fe567` |
| [research/formal-verification/RT-33/RT-33-SMT-TYPED-CANCEL-NOTICE.md](../../formal-verification/RT-33/RT-33-SMT-TYPED-CANCEL-NOTICE.md) | `fb036cbb` | `b4e986e7` |
| [research/formal-verification/RT-33/RT-33-VCG-CROSS-PARENT-WRITES.md](../../formal-verification/RT-33/RT-33-VCG-CROSS-PARENT-WRITES.md) | `44c90a9e` | `1a8ac740` |
| [research/formal-verification/RT-33/RT-33-VCG-FILTER-BUDGET.md](../../formal-verification/RT-33/RT-33-VCG-FILTER-BUDGET.md) | `58511745` | `880badf2` |
| [research/formal-verification/RT-33/RT-33-VCG-REPEATED-OBSERVATION.md](../../formal-verification/RT-33/RT-33-VCG-REPEATED-OBSERVATION.md) | `fe56fa4a` | `b5b2906b` |
| [research/formal-verification/RT-33/RT-33-VCG-REQUIRED-F16-SQRT.md](../../formal-verification/RT-33/RT-33-VCG-REQUIRED-F16-SQRT.md) | `e01ea41f` | `7e6b6ab9` |
| [research/formal-verification/RT-33/RT-33-VCG-REQUIRED-FFI-LEAVES.md](../../formal-verification/RT-33/RT-33-VCG-REQUIRED-FFI-LEAVES.md) | `ced938c5` | `c16e99a3` |
| [research/formal-verification/RT-33/RT-33-VCG-REQUIRED-SCHEDULING-LEAVES.md](../../formal-verification/RT-33/RT-33-VCG-REQUIRED-SCHEDULING-LEAVES.md) | `e8c3f7c9` | `af25f0f7` |
| [research/formal-verification/RT-33/RT-33-VCG-SPLIT-LOOP-RANK.md](../../formal-verification/RT-33/RT-33-VCG-SPLIT-LOOP-RANK.md) | `131f4aaa` | `8b162e75` |
| [research/language-design/RT-01/RT-01-CONTRACT-FEEDBACK-LIVE.md](../../language-design/RT-01/RT-01-CONTRACT-FEEDBACK-LIVE.md) | `090ea86a`, `f5102276` | `a660d4b2` |
| [research/language-design/RT-01/RT-01-CONTRACT-ROLE-PINNED.md](../../language-design/RT-01/RT-01-CONTRACT-ROLE-PINNED.md) | `a6980758`, `f698b8be` | `abe59a43` |
| [research/language-design/RT-01/RT-01-DSPY-INHERITED-LIVE.md](../../language-design/RT-01/RT-01-DSPY-INHERITED-LIVE.md) | `3a776ffe`, `89eaa8dc` | `b4e986e7` |
| [research/language-design/RT-01/RT-01-DSPY-PINNED-LOCAL.md](../../language-design/RT-01/RT-01-DSPY-PINNED-LOCAL.md) | `90ebe0fa`, `e4fae045` | `010724e9` |
| [research/language-design/RT-01/RT-01-GUIDANCE-INHERITED-LIVE.md](../../language-design/RT-01/RT-01-GUIDANCE-INHERITED-LIVE.md) | `09b16809` | `8b162e75` |
| [research/language-design/RT-01/RT-01-GUIDANCE-PINNED-DEPENDENT.md](../../language-design/RT-01/RT-01-GUIDANCE-PINNED-DEPENDENT.md) | `4e63f4b9` | `4139b8bb` |
| [research/language-design/RT-01/RT-01-LMQL-PINNED-ROSTER.md](../../language-design/RT-01/RT-01-LMQL-PINNED-ROSTER.md) | `e267a969` | `010724e9` |
| [research/language-design/RT-01/RT-01-OUTLINES-STAGED-TOKENIZER.md](../../language-design/RT-01/RT-01-OUTLINES-STAGED-TOKENIZER.md) | `0ba9919b` | `7e6b6ab9` |
| [research/language-design/RT-01/RT-01-PINNED-PROVIDER-WORKFLOW.md](../../language-design/RT-01/RT-01-PINNED-PROVIDER-WORKFLOW.md) | `3384d9c7`, `a1d5cf9d` | `b5b2906b` |
| [research/language-design/RT-01/RT-01-PINNED-TOOLCHAIN-WORKFLOW.md](../../language-design/RT-01/RT-01-PINNED-TOOLCHAIN-WORKFLOW.md) | `2d726ff9`, `65a185e6`, `f036eaa5` | `6a87c588` |
| [research/language-design/RT-01/RT-01-T01-NATIVE-SPLIT-CALIBRATION.md](../../language-design/RT-01/RT-01-T01-NATIVE-SPLIT-CALIBRATION.md) | `4dc27880`, `118bbaa2` | `1a8ac740` |
| [research/language-design/RT-01/RT-01-T02-SEALED-NATIVE-PREFLIGHT.md](../../language-design/RT-01/RT-01-T02-SEALED-NATIVE-PREFLIGHT.md) | `f83de5d6` | `ee8451e2` |
| [research/language-design/RT-01/RT-01-T03-SEALED-NATIVE-PREFLIGHT.md](../../language-design/RT-01/RT-01-T03-SEALED-NATIVE-PREFLIGHT.md) | `5757a69f` | `0bbb18f0` |
| [research/language-design/RT-01/RT-01-T04-SEALED-NATIVE-PREFLIGHT.md](../../language-design/RT-01/RT-01-T04-SEALED-NATIVE-PREFLIGHT.md) | `d6eb4585` | `ad8b3581` |
| [research/language-design/RT-01/RT-01-T05-SEALED-NATIVE-PREFLIGHT.md](../../language-design/RT-01/RT-01-T05-SEALED-NATIVE-PREFLIGHT.md) | `3bf2d46f` | `ad8b3581` |
| [research/language-design/RT-01/RT-01-T06-SEALED-NATIVE-PREFLIGHT.md](../../language-design/RT-01/RT-01-T06-SEALED-NATIVE-PREFLIGHT.md) | `63f992b3` | `8b162e75` |
| [research/language-design/RT-01/RT-01-T41-BINARY-ARITHMETIC-PATHS.md](../../language-design/RT-01/RT-01-T41-BINARY-ARITHMETIC-PATHS.md) | `0b76e78d` | `ad8b3581` |
| [research/language-design/RT-01/RT-01-T41-HOSTED-REPLAY.md](../../language-design/RT-01/RT-01-T41-HOSTED-REPLAY.md) | `4227f480` | `b4e986e7` |
| [research/language-design/RT-01/RT-01-XGRAMMAR-PINNED-INFERENCE.md](../../language-design/RT-01/RT-01-XGRAMMAR-PINNED-INFERENCE.md) | `fcfe2613` | `b7613b22` |
| [research/language-design/RT-01/RT-01-XGRAMMAR-STAGED-MASK.md](../../language-design/RT-01/RT-01-XGRAMMAR-STAGED-MASK.md) | `347fa37c` | `023b7f5d` |
| [research/language-design/RT-02/RT-02-INHERITED-SOURCE-BLIND.md](../../language-design/RT-02/RT-02-INHERITED-SOURCE-BLIND.md) | `673c234f` | `51c6cc70` |
| [research/language-design/RT-02/RT-02-PINNED-SOURCE-BLIND.md](../../language-design/RT-02/RT-02-PINNED-SOURCE-BLIND.md) | `29d39f43`, `c4aa687a` | `b7613b22` |
| [research/language-design/RT-03/RT-03-PARSED-CLEANUP-TERMINATION.md](../../language-design/RT-03/RT-03-PARSED-CLEANUP-TERMINATION.md) | `64b101d6` | `7e6b6ab9` |
| [research/language-design/RT-31/RT-31-INHERITED-SYNTAX-PROFILES.md](../../language-design/RT-31/RT-31-INHERITED-SYNTAX-PROFILES.md) | `8d66d819` | `51c6cc70` |
| [research/language-design/RT-31/RT-31-PINNED-PROFILE-TRIALS.md](../../language-design/RT-31/RT-31-PINNED-PROFILE-TRIALS.md) | `efef04f8`, `4709efe4` | `af25f0f7` |
| [research/research-management/RT-00/RT-00-ESP32-APP-IMAGE-CLAIM.md](RT-00-ESP32-APP-IMAGE-CLAIM.md) | `d6892185` | `f26265f0` |
| [research/research-management/RT-00/RT-00-OWNED-PROVIDER-PROFILE.md](RT-00-OWNED-PROVIDER-PROFILE.md) | `a596a3e4` | `3db116db` |
| [research/research-management/RT-00/RT-00-PUBLISHED-CLAIM-DELTA.md](RT-00-PUBLISHED-CLAIM-DELTA.md) | `9b861fa3` | `ad8b3581` |
| [research/research-management/RT-00/RT-00-SPLIT-DEBUG-CONSUMER-CLAIM.md](RT-00-SPLIT-DEBUG-CONSUMER-CLAIM.md) | `f0ea2e4b` | `3db116db` |
| [research/research-management/planning-and-synthesis/DESCRIPTOR-RENUMBER-INTERACTIONS.md](../planning-and-synthesis/DESCRIPTOR-RENUMBER-INTERACTIONS.md) | `53ca42f9` | `7e6b6ab9` |
| [research/research-management/planning-and-synthesis/END-TO-END-FIXED-ORDER-PUBLICATION.md](../planning-and-synthesis/END-TO-END-FIXED-ORDER-PUBLICATION.md) | `2238b282`, `20088427` | `51c6cc70` |
| [research/research-management/planning-and-synthesis/MATCHED-BACKEND-DECISION-COMPARISON.md](../planning-and-synthesis/MATCHED-BACKEND-DECISION-COMPARISON.md) | `f217395264090cf1cd3453487876152f60804df2` | `0bbb18f0` |
| [research/research-management/planning-and-synthesis/ORDINARY-STDOUT-DELIVERY-COMPARISON.md](../planning-and-synthesis/ORDINARY-STDOUT-DELIVERY-COMPARISON.md) | `4a252cd0e487882121914338d39dcf4b8aaf8b34` | `880badf2` |
| [research/research-management/planning-and-synthesis/OWNED-PROVIDER-SPECIFICATION-SPACE.md](../planning-and-synthesis/OWNED-PROVIDER-SPECIFICATION-SPACE.md) | `831f7c3ca107e0eac3634eee74cb6bf8ffdac8e3`, `59911e702bf27a2da1b4d3886d4438376665d4de` | `1a8ac740` |
| [research/research-management/planning-and-synthesis/VERSIONED-OWNED-WIRE-SPECIFICATION.md](../planning-and-synthesis/VERSIONED-OWNED-WIRE-SPECIFICATION.md) | `b79ec8bd`, `fd13dfbb` | `b4e986e7` |
| [research/runtime-and-systems/RT-38/PC99-APIC-OBSERVER-01/REPORT.md](../../runtime-and-systems/RT-38/PC99-APIC-OBSERVER-01/REPORT.md) | `2a2cde5dfd993778a7eb2b7cd4c7b1d0d8d9700f`, `ef496e9b269281a345eb4c1e2bed6ba9450fff42`, `517d7e7c` | `0bbb18f0` |
| [research/runtime-and-systems/RT-38/PC99-BOOT-CONTROL-REGISTERS-01/REPORT.md](../../runtime-and-systems/RT-38/PC99-BOOT-CONTROL-REGISTERS-01/REPORT.md) | `5f1123a8fa917f89c1d036104727047ec24a8189` | `63332860` |
| [research/runtime-and-systems/RT-38/PC99-COMBINED-MANIFEST-01/REPORT.md](../../runtime-and-systems/RT-38/PC99-COMBINED-MANIFEST-01/REPORT.md) | `1caae273f4f6133d565f3fdc5bd3b0418fdf6e86`, `8e92853f6a6b569ef106431f3f6c4095bf396733` | `ee8451e2` |
| [research/runtime-and-systems/RT-38/PC99-DESCRIPTOR-LOADS-01/REPORT.md](../../runtime-and-systems/RT-38/PC99-DESCRIPTOR-LOADS-01/REPORT.md) | `a8a01b3535c34a1607d44fc35f183199bf47689a`, `2917350c` | `51c6cc70` |
| [research/runtime-and-systems/RT-38/PC99-IRQ-FS-CONTEXT-01/REPORT.md](../../runtime-and-systems/RT-38/PC99-IRQ-FS-CONTEXT-01/REPORT.md) | `80769061` | `1a8ac740` |
| [research/runtime-and-systems/RT-38/PC99-M1-TRANSITION-CENSUS-01/REPORT.md](../../runtime-and-systems/RT-38/PC99-M1-TRANSITION-CENSUS-01/REPORT.md) | `068b70a6f0b03861b4d79ec6ad62194e902a7e24` | `ad8b3581` |
| [research/runtime-and-systems/RT-38/PC99-OWN-CNODE-GUARD-01/REPORT.md](../../runtime-and-systems/RT-38/PC99-OWN-CNODE-GUARD-01/REPORT.md) | `2faa9bb734b188f28c99e7bda3592137131898f6` | `010724e9` |
| [research/runtime-and-systems/RT-38/PC99-PASSIVE-QUANTUM-01/REPORT.md](../../runtime-and-systems/RT-38/PC99-PASSIVE-QUANTUM-01/REPORT.md) | `3446af59972681b9e9c8ee0e8d88e68a8a03d87d`, `c09a624245ebfb7f23d9b55755838e61c313fa15` | `a24fdf26` |
| [research/runtime-and-systems/RT-38/PC99-PAT-INITIALIZATION-01/REPORT.md](../../runtime-and-systems/RT-38/PC99-PAT-INITIALIZATION-01/REPORT.md) | `0bc551e8c561bb30598cf31cab73737f84b17a21` | `526c21d5` |
| [research/runtime-and-systems/RT-38/PC99-RUNTIME-IMAGE-01/REPORT.md](../../runtime-and-systems/RT-38/PC99-RUNTIME-IMAGE-01/REPORT.md) | `2924a906438ddf6ecdae9f72b95e556ad74c1cb6` | `51c6cc70` |
| [research/runtime-and-systems/RT-38/PC99-SELF-PRIORITY-01/REPORT.md](../../runtime-and-systems/RT-38/PC99-SELF-PRIORITY-01/REPORT.md) | `0d7e447d14ea349666b5d3869b2bd2fc0b747e33` | `7e6b6ab9` |
| [research/runtime-and-systems/RT-38/PC99-SMP-AFFINITY-MIGRATION-01/REPORT.md](../../runtime-and-systems/RT-38/PC99-SMP-AFFINITY-MIGRATION-01/REPORT.md) | `d621c44911f3d2be59d354b5700474d81ef9da17` | `b4e986e7` |
| [research/runtime-and-systems/RT-38/RT-38-SEL4-X64-OFFICIAL-JOB-LOGS.md](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-OFFICIAL-JOB-LOGS.md) | `1f676638` | `a24fdf26` |
| [research/runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01/HOSTED.md](../../runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01/HOSTED.md) | `f36d7b885a457c91942c92f2dfae465fdbfedef1` | `b5b2906b` |
| [research/runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01/REPORT.md](../../runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01/REPORT.md) | `3b748863aec15dd4726e6cbe57e92661739ffe60` | `ef8dd373` |
| [research/runtime-and-systems/RT-38/X64-ISABELLE-HOSTED-SMOKE-01/REPORT.md](../../runtime-and-systems/RT-38/X64-ISABELLE-HOSTED-SMOKE-01/REPORT.md) | `f08ffbf8a0f25cd5a42cc6050168ca157196793e`, `eea5bf78d95a4bca35e490da5847fa92bba31025`, `52ac2f4a017bf845ae45c8a075a06eaa6e26f822` | `6a87c588` |
| [research/runtime-and-systems/RT-38/X64-PROOF-ADMISSION-CENSUS-01/REPORT.md](../../runtime-and-systems/RT-38/X64-PROOF-ADMISSION-CENSUS-01/REPORT.md) | `94a52523701934b042ff89192b0f3364f35ba22b` | `baec4d49` |
| [research/toolchain-and-collaboration/RT-11/ORDINARY-RUSTC-METADATA-CONSUMER-01/scope.md](../../toolchain-and-collaboration/RT-11/ORDINARY-RUSTC-METADATA-CONSUMER-01/scope.md) | `86796bcb5b543364166a4c2ff49eac21bb42ef6d` | `c884fbba` |
| [research/toolchain-and-collaboration/RT-11/RT-11-UNOPTIMIZED-SHARED-ELF.md](../../toolchain-and-collaboration/RT-11/RT-11-UNOPTIMIZED-SHARED-ELF.md) | `d5aba719` | `51c6cc70` |
| [research/toolchain-and-collaboration/RT-14/RT-14-PINNED-LIVE-CONTEXT.md](../../toolchain-and-collaboration/RT-14/RT-14-PINNED-LIVE-CONTEXT.md) | `f0229f33`, `27b0b055` | `526c21d5` |
| [research/toolchain-and-collaboration/RT-19/RT-19-DIRTY-IMPORT-VIEWS.md](../../toolchain-and-collaboration/RT-19/RT-19-DIRTY-IMPORT-VIEWS.md) | `a2372b8d92ee45645533dc787eb9939072df1153`, `c2d44d04` | `af25f0f7` |
| [research/toolchain-and-collaboration/RT-19/RT-19-TRACKED-IMPORT-RESTART.md](../../toolchain-and-collaboration/RT-19/RT-19-TRACKED-IMPORT-RESTART.md) | `16c604c1`, `6fcb7be4` | `c884fbba` |
| [research/toolchain-and-collaboration/RT-19/RT-19-TRACKED-PACKAGE-SYNC-COST.md](../../toolchain-and-collaboration/RT-19/RT-19-TRACKED-PACKAGE-SYNC-COST.md) | `6fbcc215` | `e021792c` |
| [research/toolchain-and-collaboration/RT-20/RT-20-BRANCH-LOCAL-BOUND-MIGRATION.md](../../toolchain-and-collaboration/RT-20/RT-20-BRANCH-LOCAL-BOUND-MIGRATION.md) | `06924acd0c07e4fe029b6553b3c0a257453a9d29` | `8f7fe567` |
| [research/toolchain-and-collaboration/RT-20/RT-20-ORDINARY-CALLER-OMISSIONS.md](../../toolchain-and-collaboration/RT-20/RT-20-ORDINARY-CALLER-OMISSIONS.md) | `a181fc94a19c3ee3b1e239b3bad0cb75a2c5b121` | `abe59a43` |
| [research/toolchain-and-collaboration/RT-20/RT-20-ORDINARY-CALLER-REVISION-COMMIT.md](../../toolchain-and-collaboration/RT-20/RT-20-ORDINARY-CALLER-REVISION-COMMIT.md) | `15efe0fc` | `1a8ac740` |
| [research/toolchain-and-collaboration/RT-24/RT-24-DIVERGENT-ORDINARY-PACKAGE.md](../../toolchain-and-collaboration/RT-24/RT-24-DIVERGENT-ORDINARY-PACKAGE.md) | `702d2e04` | `bca03c57` |
| [research/toolchain-and-collaboration/RT-24/RT-24-ORDINARY-COMPOSITION-CUTS.md](../../toolchain-and-collaboration/RT-24/RT-24-ORDINARY-COMPOSITION-CUTS.md) | `04f17f99` | `341e984f` |

### Verify the reviewed references

Run from the repository root with the full history of the audit tip and this version of the table. The JSON maps paths to missing references. The final lines count new completions and print the affected criterion identifiers.

~~~sh
python3 -B - <<'PY'
from pathlib import Path
import json, re, subprocess

def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()

base = "6cde2554e638bd9cd9027eb991c2488b218580ee"
pin = "880badf2bbc31db96039658d7b6e9729ae80011e"
prior = "f65b79c82e9399439205ff004d5fdf6b956442cc"
assert git("rev-parse", "--is-shallow-repository") == "false"
history = git("rev-list", pin).splitlines()
added = {p for p in git("diff", "--name-only", "--diff-filter=A", base, pin,
                        "--", "research").splitlines() if p.endswith((".md", ".mdx"))}
audit = Path("research/research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md")
rows = audit.read_text().split("## Registration history in PR 1090\n", 1)[1]
pattern = re.compile(r"(?<![A-Za-z0-9])[a-f0-9]{7,40}(?![A-Za-z0-9])")
unmatched = {}
for path in sorted(added):
    tokens = set(pattern.findall(git("show", pin + ":" + path)))
    unmatched[path] = {k for k in tokens if not any(h.startswith(k) for h in history)}
candidates = set().union(*unmatched.values())
missing = {}
for line in rows.splitlines():
    if not line.startswith("| [research/"):
        continue
    _, link, ids, published, _ = line.split("|")
    path = link.strip().split("](", 1)[0][1:]
    assert path in added and path not in missing
    sha = published.strip(" `")
    assert sum(h.startswith(sha) for h in history) == 1
    assert git("rev-parse", sha + ":" + path) == git("rev-parse", pin + ":" + path)
    missing[path] = ids.replace("`", "").strip().split(", ")
    for key in missing[path]:
        assert key in unmatched[path], (path, key)
selected = {key for keys in missing.values() for key in keys}
assert (len(added), len(missing), len(selected)) == (735, 87, 116)
assert len(candidates - selected) == 147
print(json.dumps(missing, indent=2))

def studies(ref):
    paths = git("ls-tree", "-r", "--name-only", ref, "--",
                "research/research-management/registry").splitlines()
    return {r["id"]: r for p in paths if p.endswith(".json")
            for r in json.loads(git("show", ref + ":" + p))["studies"]}

old = studies(prior)
closed = [s for key, s in studies(pin).items() if s["status"] == "completed"
          and old.get(key, {}).get("status") != "completed"]
affected = sorted(s["id"] + "/" + c["id"] for s in closed for c in s["criteria"]
                  if any(s["reports"][e] in missing for e in c["evidence"]))
print(len(closed), len(affected), *affected, sep="\n")
PY
~~~
