# RT-33 — Migration coverage of the eight managed required CI instances

[VCG-10](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) keeps the existing verification coverage and admission policy in force until a separately reviewed native route can pass clean required CI. The [public clean CI audit](RT-33-VCG-CLEAN-CI-ACCEPTANCE.md) identified eight jobs that successfully installed .NET and Boogie on both selected hosted runs. This matrix follows the exact command selection of those jobs. Its purpose is to tell which previously observed checks match a maintained entry point, and where a separate native replay or production implementation remains necessary.

## Completion criteria and evidence

**Study ID:** `VCG-MANAGED-CI-COVERAGE-01`

| Criterion | Falsifying outcome | Result and exact evidence | Remaining scope |
| --- | --- | --- | --- |
| CI-01 · Recover the exact maintained selections of all eight observed jobs | A workflow expression or observed hosted job has no matching selection. | The [receipt](VCG-MANAGED-CI-COVERAGE-01/evidence.json) matches the hosted names and expands the pinned entry points into 158 scenario and 21 literal MCP callsites. | Qualify each maintained subject under the unchanged required policy. |
| CI-02 · Distinguish adjacent ABI fixtures under controlled tool discovery | Source or first solver input changes across the compared layout-scalar route, making its outcome incomparable. | The dependent-record fixture passes without managed discovery. Exact layout-scalar input produces `ERROR` without Boogie and verifies with it. Independent C and Rust probes agree on eight bytes. | Supply matching native proof for the layout-scalar claim and rerun its positive and refusal cases. |
| CI-03 · Qualify equivalent clean required CI | One mandatory job lacks a clean run or equivalent evidence. | Open. The matrix retains the uncovered test and build surfaces. | Complete and independently review the normal build, install, verification, publication and migration lanes without the managed dependency. |

## Selection and evidence levels

The audit reads workflow and test inputs at main revision `6cde2554e638bd9cd9027eb991c2488b218580ee`. It matches each expanded job to the actual hosted job names from runs [49629777508](https://github.com/aivibeflow/LLMLang/actions/runs/49629777508) and [50543767009](https://github.com/aivibeflow/LLMLang/actions/runs/50543767009). For the five server groups it reads the workflow's matrix argument and mechanically resolves the maintained `SUITE_GROUPS` map. For the Linux package step it evaluates literal `suite` branches for `packages` and retains other branch and loop conditions. The ledger records 158 selected scenario callsites and 21 literal MCP callsites across those six Python dispatches, with module, definition line and exact source digest for each scenario. Loops may visit a callsite more than once, branches may skip a callsite, and helpers contain checks beyond the listed callsites.

```mermaid
flowchart LR
  A["Hosted Required CI and exact workflow source"] --> B["Five server group selectors"]
  A --> C["Linux Rust, packages and migrations selection"]
  B --> D["Maintained scenarios and literal MCP calls"]
  C --> D
  P["Pinned source and receipts"] --> E["Exact subroute, related fixture or outstanding gap"]
  D --> E
  E --> F["Equivalent normal CI and admission checks before migration"]
```

An **exact subroute** matches a selected maintained fixture or function. Its observed environment and evidence strength still matter. A **related fixture** tests the same type, state family or runtime feature with a different source subject or harness. A **detached comparison** verifies a scoped claim outside the ordinary production admission path. The worklist distinguishes those forms so a related numerical, native-build or historical compatibility result cannot stand in for a whole selected job.

## Coverage matrix

| Managed job instance | Exact maintained selection | Available evidence and remaining coverage |
| --- | --- | --- |
| Server `authoring` | Three conditional ancillary steps cover binding catalogs and publishers, Python tooling and memory-model checks, then MCP transport plus the package-certificate scenario. The group invokes `exercise_authoring`. | [Mandatory scalar call comparison](RT-33-VCG-MANDATORY-SCALAR-CALL.md) and [cold import](RT-33-VCG-SCALAR-COLD-IMPORT.md) cover the first exact legacy fixture's semantic roles and import lifecycle. The detached Lean route checks those roles. A clean production commit still fails without Boogie. The [sequence reuse replay](RT-33-VCG-MIGRATION-GATE.md) matches the local-run scenario inside the ancillary package-certificate command. The other scenarios and complete native scalar/cache/publication coverage remain to be qualified. |
| Server `numeric` | `exercise_numeric` starts with integer narrowing and solver recovery, then float conversions, wide arithmetic, floating calls, state, export and build controls. | The [state baseline](RT-33-NATIVE-VCG-ROUTE-INVENTORY.md) matches the maintained state mutation scenario. The [deadline replay](../RT-36/RT-36-TOOLCHAIN-DEADLINE-PUBLICATION.md) uses the recovery subject with a first commit. The [FP8 classification](RT-33-FP8-CLASSIFICATION-CORRESPONDENCE.md) checks a different outcome from the widening fixture. It does not cover the selected conversions, all square-root widths or the numeric export/build cases. |
| Server `abi` | `exercise_abi` selects state/record, C ABI, region and layout fixtures in one shard. It contains both `check_dependent_records` and `check_record_layout_size`. | The new pilot below checks the ordinary dependent-record build without managed discovery and isolates an actual managed requirement in the neighboring layout-size fixture. The [state baseline](RT-33-NATIVE-VCG-ROUTE-INVENTORY.md) also matches several selected state calls. The [dual-ABI study](RT-33-EXACT-LAYOUT-DUAL-ABI.md) has its own exact shapes and leaves the full ABI shard open. |
| Server `io` | `exercise_io` selects `check_libc_io` and `check_shared_errno`. | The available publication and syscall examples do not cover the maintained libc wrapper and linked shared-errno scenarios. The worklist keeps both exact entry points outstanding for a qualified clean replay. |
| Server `scheduling` | `exercise_scheduling` selects nine fixture callsites for blocking, movement, local tasks, a semaphore, a serialized executor and pinned fibers. | The [clean native concurrency pilot](RT-33-VCG-CLEAN-CI-ACCEPTANCE.md) exercised atomics and hosted-thread subsets in the separate `llmlang-native-concurrency` job. That workflow selects a different suite. The nine exact scheduling fixtures still need a qualified clean run with their own build/refusal/runtime oracles. |
| Linux `rust` | Two locked Cargo test commands select the SPG library and the server manifests. The ledger binds both library roots, the three explicit server binaries and the automatically discovered integration target paths. | Existing focused Rust and native runs cover only subsets of these target collections. A clean rebuild and execution of both full commands is outstanding. |
| Linux `packages` | The standalone syscall-catalogue audit precedes `native_build_e2e.py --suite packages`. Literal suite selection excludes the all-only SIMD and concurrency calls as well as the distinct balance-transfer deployment command. | The [clean CI pilot](RT-33-VCG-CLEAN-CI-ACCEPTANCE.md) replays the exact catalogue command with 358 of 358 entries. The [state and native route inventory](RT-33-NATIVE-VCG-ROUTE-INVENTORY.md) matches the initialized-byte-prefix scenario. The retained package path still selects syscall, source, stateful, managed-type and ABI fixtures whose complete native proof/build/publication coverage is open. |
| Linux `migrations` | Separate old v8 and v9 builds feed the offline migration tool. v11 daemon/offline conversion and archived f64/f80 alias migration and compilation use the current server path. Two checkout commits and six fetched archive commits are pinned in the ledger. | Related floating and dual-ABI experiments establish bounded current behavior. They leave all exact historical identity, migrated source, refusal and generated alias/build observations from these four migration check steps to be matched. |

## Two neighboring ABI cases

The pilot invokes the exact fixture functions from the ordinary ABI selector, through a fresh daemon and the prepared server. In the clean profiles the process inherits no environment by default, uses only an explicit basic compiler and utility allowlist, and receives the paths of Rust and Z3. Boogie, .NET, Java and Why3 are outside discovery. The managed comparison restores only the existing explicit Boogie and .NET paths.

- `check_dependent_records` passes under limited discovery. It authors the exact parent-record dependency, resolves both owned parent subobjects through the pinned package, imports the same snapshots and runs the legal dependent artifact at O0 and O3. The use-after-move consumer reaches the expected native build refusal. The maintained oracle checks concrete fields and result 735, and both positive artifacts exit successfully. This qualifies a small exact ownership and native-build surface.
- `check_record_layout_size` stops at its first exact Linux x86-64 `size_of` proof with `ERROR` and the missing-Boogie diagnostic. Its body lowers to a scalar obligation even though C and Rust can compute the size. With the archived Boogie and .NET supplied, the same obligation verifies. Partial platform scopes remain `UNSUPPORTED`, the wrong size is `REJECTED`, and the ordinary verified Rust and independent C probes both report eight bytes. The emitted first obligation has the same digest in both tool profiles.

This distinction makes a concrete migration task for the ABI group. Preserve the explicit platform premise and negative publication controls while replacing the Boogie-dependent scalar layout guarantee. A native compile result alone cannot authorize the current source claim when the verifier is unavailable. The dependent-record fixture can already be checked under limited discovery for its selected build and ownership behavior.

## Closure boundary

The retained coverage unit is the exact workflow selection and its applicable fixture contract or runtime oracle. For a cutover, bind each migrated maintained subject to its native proof or explicitly trusted result, check the original negative and stale-evidence outcomes, and repeat the normal verify, commit and build calls at the same feature scope. Preserve unconditional proof, checked evidence, conditional assumptions and bounded execution observations at their existing evidence levels. Fixtures that are transport, catalogue or compilation checks should retain those assertions. Public check-policy and external approval obligations remain distinct from verifier migration.

The two active blocker classes are implementation coverage, including the ordinary scalar authoring and target-dependent layout verifiers, and execution capacity for the full locked build, install, migration and test graph. A complete required CI run and independent acceptance remain open. No existing workflow, production implementation or proof gate was changed.

## Reproduce

Use CPython 3.12.14, PyYAML 6.0.3, Rust 1.85.1, the prepared Toolchain server, Z3 4.13.3-1, Boogie 3.5.5, .NET SDK 8.0.419 and a C17 compiler on Linux x86-64. The [matrix runner](VCG-MANAGED-CI-COVERAGE-01/check.py) compares the pinned sources and receipt identities and writes the [selection and observation ledger](VCG-MANAGED-CI-COVERAGE-01/evidence.json). It retains managed and limited-discovery observations from unchanged maintained fixtures. Hash seeds 37 and 91 reproduce the same ledger. No latency is measured. The diagram was checked against the selector graph. Hosted rendering was not exercised.

```sh
study=research/formal-verification/RT-33/VCG-MANAGED-CI-COVERAGE-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" \
  --server "$LLMLANG_SERVER_RESEARCH" --z3 "$Z3" --boogie "$BOOGIE" \
  --dotnet-root "$DOTNET_ROOT" --output /tmp/vcg-managed-ci-coverage.json
cmp "$study/evidence.json" /tmp/vcg-managed-ci-coverage.json
```
