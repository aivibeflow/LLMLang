# Verification migration review against current required CI

**Study** `vcg-10-migration/c4` · **Experiment** `VCG-MIGRATION-EVIDENCE-REVIEW-01` · **Current source** `c884fbbabf09a6c7c5369a1b102600d2fe0a5e13` · **Acceptance** Open.

## Scope and conclusion

[VCG-10](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) requires independent qualification against the maintained workloads before changing verification technologies. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md#migration-and-acceptance) requires preservation of source obligations, refusal behavior and admitted evidence strength. This review compares all eight current managed job instances to the archived hosted matrix and exercises six unmodified maintained scenarios. Five selected cases pass under restricted discovery. The sixth exposes a managed scalar obligation when the actual authoring scenario verifies the full `stdlib` package. None of the eight complete candidate jobs is qualified for cutover. The independent workload-group review meets c4 with a negative qualification result. Exact replacement evidence for individual uncovered workloads and the complete clean migration remain part of c5. [Preregistration](VCG-MIGRATION-EVIDENCE-REVIEW-01/scope.md)

| Criterion | Independent result and supporting evidence | Remaining scope |
| --- | --- | --- |
| `c4` · Independently review coverage and evidence strength against the mandatory legacy workloads. | Current workflow source and selections match the archived eight-instance managed matrix. A separate replay records exact proof, assumption, runtime and failure evidence in six selected scenarios. [Current review matrix](VCG-MIGRATION-EVIDENCE-REVIEW-01/coverage.json) · [restricted receipts](VCG-MIGRATION-EVIDENCE-REVIEW-01/live-37.json.gz) | Each row below identifies remaining candidate workloads. The group review does not establish preserved proof admission for those subjects. |
| `c5` · Demonstrate clean required build, installation, verification and publication without managed verifier tooling. | The selected local fixtures and current predicate replays do not build or install a fresh full required environment. An ordinary `stdlib` verification still requires Boogie. | The complete locked build/install and required job graph, including current publication and historical migrations, must pass before moving the legacy route out of required CI. |

## Which jobs are required

Current Required CI selects 11 reusable suites. The workflow closure has 14 leaf definitions, expanding to 18 matrix instances before conditional skip evaluation. The archived runs show the shared Rust build passed, the duplicate build wrappers skipped in shared-artifact mode, and all eight managed groups installed .NET and Boogie and ran their selected tests. The archive receipt proves that managed-enabled runs completed. Per-scenario solver invocations are only established by the separately observed local or archived proof receipts. [Managed hosted receipts](VCG-CLEAN-CI-ACCEPTANCE-01/public.json) · [historical selection ledger](VCG-MANAGED-CI-COVERAGE-01/evidence.json)

~~~mermaid
flowchart LR
  A["Current Required CI<br/>docs or full aggregate"] --> B["Shared server build"]
  B --> C["Five managed MCP groups"]
  B --> D["Linux packages and migrations"]
  A --> E["Linux locked Rust tests"]
  A --> F["Separate native concurrency"]
  C --> G["Independent scope and evidence review"]
  D --> G
  E --> G
  F --> G
  G --> H["Full candidate gate remains open"]
~~~

The current root adds two documentation-scope registry checks since the archived workflow source `6cde2554e638bd9cd9027eb991c2488b218580ee`. Its status script and the reusable managed workflows retain identical bytes. The managed matrix and Linux selectors still match all 158 selected named scenario callsites and 21 literal MCP callsites. The two current aggregate scripts accept 2 of 98 outer inputs, corresponding to valid docs and full profiles, and one of 64 Linux status combinations. These are synthetic predicate controls on exact executable bodies. They are distinct from hosted outcomes. The historical public protection receipt also includes `ci-policy` and the external contribution approval policy. Those contexts still govern their own independent conditions.

| Required legacy workload | Strongest checked candidate evidence for this review | Outstanding |
| --- | --- | --- |
| Server authoring | The exact read-prefix scenario observes conditional syscall evidence and a managed scalar blocker. The published local-run certificate subroute uses direct Z3 and retains stale-query controls. The first mandatory scalar call's detached proof and cold-import history cover its exact four roles. | Qualify normal scalar and modular publication and every ancillary authoring transport/certificate command. Detached proof and historical receipts do not authorize the ordinary current commit. |
| Server numeric | Restricted `check_state_composition` reproduces five variants and real admission. Restricted `check_native_records` exercises ownership, lowering and maintained native consumers. The state baseline retains the mutation oracles. | Narrowing, floating conversions, wide square roots, numeric exports, and unproved build guards still need exact native parity. |
| Server ABI | Exact managed-region static, symbolic and checked transfer workflows pass restricted discovery. The previous matrix checks dependent-record movement under the same constraints. The neighboring exact scalar layout proof refused without Boogie. | Qualify size-dependent scalar verification, full ABI and callbacks, remaining layout and cleanup checks. |
| Server I/O | The published independent I/O leaf passes restricted discovery with explicit syscall and primitive assumptions. The movable errno leaf has exact runtime evidence and a retained checked-libc dependency under restricted discovery. | Qualify the complete libc and shared errno workloads, preserving linked errno and publication/refusal scope. |
| Server scheduling | The separate required native-concurrency pilot has actual bounded atomic and hosted-thread execution. | That job selects a different workload from the nine server scheduling callsites. Those exact blocking, movement, executor and fiber cases still need matched clean candidate evidence. |
| Linux Rust | Related local build and native baseline receipts exist. | Both complete locked SPG library and server Cargo target collections remain unqualified under a clean candidate. |
| Linux packages | The prior clean command covers the exact 358-entry syscall catalogue. The retained byte-prefix comparison supplies a separate exact maintained native subroute. | Full source wrapper, managed/resource, scalar, stateful, ABI and ordinary package publication workloads remain unqualified. |
| Linux migrations | Related dual-ABI and floating observations provide comparisons for narrower current fixtures. | Exact v8/v9 historical builds and migrations, v11 daemon/offline conversion and the exact archived floating alias migration/compile controls remain unqualified. |

## What the maintained fixtures establish

Each case runs with a fresh scratch catalog and an explicit command-discovery allowlist. The prepared server's source, locked manifest and verification sources match the current baseline. The harness records ordinary RPC results, native exec roles and actual direct Z3 counts. The executable identity and local environment are distinct from hosted artifacts. A native build receipt supplies the observed execution or refusal at its own boundary.

| Selected scenario | Ordinary result | Evidence strength |
| --- | --- | --- |
| `check_stdlib_read_prefix` | Four prerequisite exact package imports succeed. The first whole-`stdlib` verification reports a missing-Boogie `ERROR` after 21 direct Z3 checks. The restricted scenario stops before its own forwarder publication and suffix-write refusal. | Six `PROVED_UNDER_ASSUMPTION` rows record body, public and caller roles with named syscall contracts. They survive as conditional evidence while the package-level scalar result fails. |
| `check_state_composition` | Ten paired verifies across five variants, three promotions and two publication refusals. Eleven direct Z3 checks. | Two static joint checks verify, two conflict and one explicitly schedules no joint check under runtime mode. Its publication retains that deferral. |
| `check_native_records` | Six commits, three successful builds with three native executions and four expected build refusals. No observed direct Z3 work. | The maintained record field/value and ownership/lowering observations survive. These builds cannot establish the separate scalar layout guarantee. |
| `check_region_static_proof` | One publication and three refused commits. Both optimized and unoptimized native runs succeed. A build with unavailable Z3 correctly returns `ToolError`. Nineteen direct Z3 checks. | Constant admission/publication, counterexample and unsupported cases retain their distinct ordinary boundaries. |
| `check_region_symbolic_proof` | One publication and four refused commits, two native executions and fourteen direct Z3 checks. | Valid range, weaker failing witness and unsupported symbolic scopes stay distinct. |
| `check_region_checked_transfer` | Two published transfer variants and seven refused commits, four native executions and eighty-three direct Z3 checks. | Operation-level bounds, chained arithmetic, unsupported shape and publication checks remain distinct. Cold checks on imported proofs and repeated local builds retain the native execution oracle. |

The first read-prefix pilot invoked the maintained function before the usual imports and stopped on missing snapshot. The corrected run uses the four exact imports preceding the function in the normal authoring shard and binds their returned snapshot IDs to the fixture manifests. [Setup control](VCG-MIGRATION-EVIDENCE-REVIEW-01/authoring-setup-pilot.json)

An explicit managed comparison then runs the same maintained read-prefix fixture. The first verification's emitted Boogie source SHA-256 matches the restricted attempt. The package status becomes `PARTIALLY_VERIFIED` and the six read-prefix syscall rows are identical. The complete maintained scenario publishes the forwarder and its shadow fixture and refuses the edited suffix write. The independently checked counterexample reads one byte into a two-byte destination and changes index 1 from 0 to 90. Tracing records four Boogie executions and loaded .NET runtime libraries. The gap is the ordinary package's scalar dependency under required authoring, even though the sequence theorem's conditional evidence is present. [Managed control](VCG-MIGRATION-EVIDENCE-REVIEW-01/managed-prefix.json.gz)

The maintained composition fixture and the [paired composition benchmark](RT-33-VCG-COMPOSITION-PHASE.md) have different structure implementation hashes. Their component paths, rule and contract identities, admitted witness, conflicts and runtime deferral match. Both inequalities depend only on the sign of one I64 field, so the full sign quotient supplies an independent consistency oracle. It gives two consistent static combinations and two contradictions, matching both native records and the archived separately encoded Boogie consistency checks. The benchmark's identity and timing cannot be attributed to these maintained publications. Checked certificates for its narrower detached contradiction profile do not automatically attach to the ordinary RPC verdict. [Matched composition observations](VCG-MIGRATION-EVIDENCE-REVIEW-01/coverage.json)

## Reproduce

Use CPython 3.12, PyYAML 6.0.3, Linux x86-64 `strace`, Rust 1.85.1, the prepared server and Z3 4.13.3. The paired authoring control uses Boogie 3.5.5 and the previously pinned .NET runtime. Run from a checkout containing the maintained packages, tests and pinned prior research.

```sh
study=research/formal-verification/RT-33/VCG-MIGRATION-EVIDENCE-REVIEW-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$study/live.py" --server "$LLMLANG_SERVER_RESEARCH" \
  --z3 "$Z3" --rustc "$RUSTC_RESEARCH" > "$out/live-37.json"
PYTHONHASHSEED=37 python3 -B "$study/live.py" --server "$LLMLANG_SERVER_RESEARCH" \
  --z3 "$Z3" --rustc "$RUSTC_RESEARCH" --only check_stdlib_read_prefix \
  --managed-boogie "$BOOGIE" --dotnet-root "$DOTNET_ROOT" > "$out/managed-prefix.json"
python3 -B "$study/audit.py" --live "$out/live-37.json" \
  --managed-prefix "$out/managed-prefix.json" > "$out/coverage.json"
```

The independent audit can also recompute the committed coverage ledger from both archived machine-readable inputs. Fresh publication IDs may vary. Compare exact fixture oracles, evidence statuses and counts. GitHub Mermaid rendering and a new full hosted workflow run were outside this review.
