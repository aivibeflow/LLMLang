# RT-33 — Required CI migration gate and the existing sequence route

[VCG-10](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) requires the default Toolchain and its required build, install, verification and publication CI to operate without managed verification dependencies after equivalent or stronger evidence covers the supported obligations. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) accepts that architecture and preserves the current gate during migration. The [limited-discovery replay](RT-33-NATIVE-VCG-CLEAN.md) established the scalar verifier dependency on seven subjects. This study asks where that dependency is declared in required CI, what the actual aggregate commands do with failed or skipped results, and whether the production initialized-byte route passes or refuses publication when the managed tools are outside command discovery.

## CI dependency and gate audit

The source pin is `8e56c4b1868c2d12cc3ea59edb40cf824d22fb34`. The runner follows local reusable workflow references from [Required CI](../../../.github/workflows/ci-required.yml). Full mode has eleven required reusable suites. The shared server workflow builds and uploads one server executable for that run. The five server matrix instances and the Linux `packages` and `migrations` jobs download it. The Linux `rust` job runs library and server cargo tests on its own build. The Linux `require-linux-checks` job requires `rust`, `packages` and `migrations` to succeed.

```mermaid
flowchart LR
    Scope["Scope classifier selects full or docs"] --> Build["Full: shared server build"]
    Scope --> Rust["Full: Linux Rust tests with .NET and Boogie"]
    Build --> Server["Five MCP matrix jobs with .NET and Boogie"]
    Build --> Packages["Linux packages with .NET and Boogie"]
    Build --> Migrations["Linux migrations with .NET and Boogie"]
    Rust --> Linux["Require all three Linux results"]
    Packages --> Linux
    Migrations --> Linux
    Server --> Required["Aggregate ci-required result"]
    Linux --> Required
    Scope --> Others["Other required suites and scope checks"]
    Others --> Required
```

The diagram shows where the managed dependencies reach the full-mode gate. Workflows can also run separately. Direct server and Linux workflow dispatches have conditional local build jobs. Required CI already supplies the same-run artifact and selects the shared-binary path. In documentation mode the gate instead expects the reusable suites to report `skipped` after successful scope checks. The docs path grants no evidence about a full-mode build, verification or publication.

| Observation | Bounded result |
| --- | --- |
| Reusable CI graph | Eleven suites lead to 14 declared leaf jobs and 18 instances after matrix expansion. Counts include the reusable Linux aggregate and exclude the outer scope and aggregate jobs. Conditional nested builds are excluded from this full-mode shared-binary path. |
| Explicit managed provisioning | All five server matrix jobs and all three Linux jobs install .NET `8.0.x` and Boogie `3.5.5`. The shared build, direct-Z3 native concurrency suite, and Lean CPC parser-state binding suite sit on distinct job branches. |
| Required aggregate command | The verbatim shell and Python block accepted both expected outputs for full and docs modes. It refused all 96 single-result variations, including failed, cancelled, wrongly skipped, wrongly successful, and missing result fields. |
| Linux aggregate command | The verbatim shell block accepted one of the 64 combinations of the four job dispositions across its three jobs. Success required all three results to be `success`. |
| Fixture entry points | The source audit binds all five matrix labels to the actual Python dispatch functions. Five of the earlier VCG-01 fixture functions occur in the ABI and numeric entry points, and two occur in the Linux packages dispatch. |
| Optional comparisons | The process-case and SIMD workflows also provision Boogie. They are outside the audited required reusable workflow graph. Their ordinary Toolchain proof and publication checks retain their own semantics. |

The aggregate replays execute the extracted commands with synthetic workflow-result environments. They check the local acceptance predicates. They neither schedule runner jobs nor infer a CI result from edited workflow text. The source projection examines local workflow definitions. It leaves the dependency closures of hosted images and third-party actions unaudited. The AST crosswalk binds designated fixture call sites rather than asserting full control-flow or proof coverage of a suite.

## Selected production evidence path

The independent runtime check invokes the maintained `check_local_run` scenario from the authoring CI [package evidence test](../../../draft/build/server/tests/package_certificates_target.py) through the existing MCP server. It reuses the exact binary and solver from the earlier limited-discovery study. The runner checks both executable digests, the pinned test source and the absence of Boogie, .NET, Java and Why3 from the fresh daemon's command discovery path. The temporary path contains only Git. Z3 and its library directory are specified explicitly. This bounds the environment experiment to discovery and does not establish host isolation.

The server source shows the sequence check calling direct Z3 within `check_plan` before the branch for jobs with no further solver requirements. Scalar jobs with functions call the Boogie route. A separate portable-call path can use provider evidence and still has Boogie-based lowering for caller preparation. Ordinary commit verifies the revision and can refuse it before preparing package publication. These source anchors describe the selected routes. They do not prove that all server entry points produce equivalent evidence.

```mermaid
flowchart LR
    Body["Initialized byte-prefix body"] --> Query["Direct Z3 sequence obligation"]
    Query --> Run["Local solver-only run with exact query identity"]
    Run --> Repeat["Same subject reuses its local run"]
    Repeat --> Publish["Commit publishes the original subject"]
    Body --> Mutation["Changed write index"]
    Mutation --> Fresh["New query reaches Z3"]
    Fresh --> Unknown["UNKNOWN blocks commit"]
    Publish --> Import["Fresh daemon imports verdict without a certificate"]
    Import --> Recheck["Required sequence query reaches Z3 again"]
```

| MCP stage | Observed disposition |
| --- | --- |
| Fresh initialized-byte-prefix verification | `VERIFIED`, with a direct solver check and no checked certificate. |
| Changed write-index commit | The changed implementation has a different query digest and undergoes a fresh solver check. The server reports `UNKNOWN` and refuses publication with `VerificationFailed`. The previous body's verified row remains present without covering the changed body. |
| Exact repeat after the receipt cache is removed | The current subject reuses one local run, avoids one solver check and rechecks no certificate. |
| Commit and fresh import of the original subject | The commit publishes with one local row and one avoided solver check. After import into a new daemon the exported solver verdict cannot supply local reuse, so the sequence check runs the solver again. |

The [earlier scalar receipt](NATIVE-VCG-CLEAN-01/evidence.json) has seven exact matched input identities across its two profiles. With managed discovery limited, it recorded seven `ERROR` results and zero publications. With the explicit legacy verifier, it recorded four verified publications and three rejections. The detached Lean results are a separately checked research route. This follow-up identifies one already working production path around bounded sequence obligations, including stale-evidence and publication controls. It leaves independently checked sequence certificate admission outside this selected runtime case. The existing package-certificate test has a separate path for checked imported certificates.

## Migration disposition

**VCG-10 remains open.** The actual required workflow still declares managed setup, and the selected sequence evidence does not cover the scalar and modular scopes currently requiring Boogie. The two audit halves serve different purposes. Exact workflow analysis locates the runner prerequisites. The live sequence experiment establishes an admission result only for the maintained bounded case. Removing the managed setup at this point would break the existing workflow's tool inputs. A complete cutover requires source-to-VIR-to-query correspondence and equivalent or stronger verified evidence across the formerly supported obligations, independent review of the candidate cutover, and a clean required build, install, verification and publication run without .NET, JVM, Boogie or Why3. No workflow or production verification setting was changed.

## Reproduction

The [runner](VCG-MIGRATION-GATE-01/check.py) reads workflow definitions and server source at the audit pin and checks the existing server built at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. Use CPython 3.12.14, PyYAML 6.0.3, Bash, Z3 4.13.3-1 and the pinned Git executable. The [receipt](VCG-MIGRATION-GATE-01/evidence.json) retains exact source and tool hashes, all status cases with exit codes, fixture entry points and live RPC dispositions. It measures no timings. Renderable Mermaid was checked against the declared edges and observed calls. Hosted diagrams and full hosted CI were outside the validation run.

```sh
study=research/formal-verification/RT-33/VCG-MIGRATION-GATE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    "$LLMLANG_SERVER_RESEARCH" "$Z3" "$Z3_LIBRARIES" "$(command -v git)" \
    > "$out/migration-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/migration-$seed.json" || exit 1
done
```
