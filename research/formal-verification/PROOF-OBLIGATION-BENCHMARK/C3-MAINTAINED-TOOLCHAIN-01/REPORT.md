# Fresh ordinary Toolchain run for the three open c3 obligations

- **Study and criterion** `contract-corpus-routing/c3`
- **Experiment** `C3-MAINTAINED-TOOLCHAIN-01`
- **Status** Current-build feasibility established. The three generated obligations remain open.
- **Baseline** Maintained `main` at `153976c60f209f761da543f3a8b7e3e3760287f9`
- **Evidence** Locked builds, live Toolchain responses, backend input captures and finite independent expectations
- **Decision status** Exploratory. No change to the benchmark or verification policy.

## Question and method

The prior study at `21b170c6e80e0a70e34e486adcee0990559fdbc4` left current executable availability unresolved. This study asks whether a fresh build of the maintained source can generate and check the outstanding assertions through the ordinary Toolchain.

The [protocol](protocol.md) was published and read back from the isolated remote branch at `c028e34d4b3a1e0539e3adeed6335a2f8de1c0c4` before building or probing. The [runner](probe.py) uses the already committed canonical bodies, contract authoring helpers, and the ordinary MCP `apply_change_set`, readback, `verify_workspace`, and `commit_workspace` operations against one fresh loopback daemon per candidate. Both cleanup candidates use the identical strict process contract. All three direct slice candidates use the identical explicit typed contract. The original fixtures are bound by the baseline and the [raw evidence](observations.json) includes their SHA-256 hashes and the returned subject identities.

```mermaid
flowchart LR
  A["Frozen typed fixtures"] --> B["Ordinary Toolchain authoring and readback"]
  B --> C["Verify workspace"]
  C --> D["Cleanup process cases pending"]
  C --> E["Direct slice roles unsupported"]
  C --> F["Capture generated backend input"]
  F --> G["No proof input emitted for these candidates"]
  D --> H["Publication refused"]
  E --> H
  A --> I["Independent finite expectations"]
```

The independent oracle evaluates benchmark inputs without using the ordinary responses to set its expected results. The backend capture records Boolean/SMT and Boogie inputs reaching the configured tools. A role listed under `unsupported`, a recorded foreign assumption, or a pending process case provides no checked assertion for these obligations.

## Results

| Required obligation | Independent bounded expectation | Fresh ordinary observation |
| --- | --- | --- |
| POB-006 O1, one post-acquisition release per owner by the inner boundary | Reference 8/8. Deferred 5/8, missing the newest owner on each nonempty failure. | Both candidates report `ASSUMPTIONS_RECORDED` formally and `PROCESS_CASES_PENDING` overall. Each lists eight pending process cases and the C observer boundary. Neither generates a multi-owner cleanup assertion. |
| POB-025 O1, computed selected index stays in bounds | Reference and decrement-from-end alternative 6/6 each. Guarded shift 3/6, with an out-of-range computed index at the last position of every nonempty slice. | All three exact typed subjects report `UNSUPPORTED` for body conformance and public refinement. They emit no computed-index bounds assertion. |
| POB-025 O2, exact requested slot and byte | Reference and alternative 6/6 each. Guarded shift 0/6, returning a wrong packed value at three interior positions and −2 at three last positions. | The same unsupported roles emit no selected-slot and result relation or dependency on O1. |

All five publication probes returned `VerificationFailed` at the tested revision. There were zero Boogie proof inputs and zero Z3 solver inputs across the five verifications and five publication probes. No certificates or direct Z3 checks were reported. Cleanup process execution was left pending under the preregistered stop rule. Accordingly, zero of three exact obligations reached an assertion check, and there is no checked positive/refusal pair.

The three direct subjects have two distinct unsupported history IDs per request. Each cleanup request has nine history IDs corresponding to eight process cases and the foreign primitive boundary. A run ID alone supplies no proof verdict. The [history implementation](../../../../draft/src/server/verification_runs.rs#L488) records process-case rows with `NOT_RUN` when the case has no execution status.

The [oracle](oracle.py) independently enumerates 8 ownership cases per body and 20 requested indices per typed body, of which 6 are admitted and 14 are outside the contract. The [evidence checker](check_observations.py) binds ordinary observations to those profiles, checks paired contract and subject identities, and rejects omitted profiles, duplicate cases, stale revisions, wrong subjects and changed verdicts. The [summary](summary.json) is computed from the captured evidence and the oracle. The oracle counts are expectations for the unexecuted assertion controls.

## Implementation prerequisites

- **POB-006 O1.** The ordinary [behavioral planner](../../../../draft/src/server/verification_report.rs#L66) excludes process rules before gathering formal body obligations. The [revision verifier](../../../../draft/src/server/lib.rs#L2336) adds process cases afterward. The supplemental [own-provider proof](../../../../draft/src/server/native/provider_cleanup.rs#L61) requires a `stdlib` library with no selected entry point, begins with a single eligible cleanup subject, and binds a [direct acquisition exit](../../../../draft/src/server/native_resource.rs#L149). The fixture requires ordinary generation of a source-bound lifecycle obligation for multiple distinct owners, with acquisition, ownership transfer, the selected lexical boundary, and exact release identity and multiplicity represented across both exits. The ordinary entry point must route and check that obligation on the reference/deferred pair. The archived process experiment already answers a distinct execution question.
- **POB-025 O1.** The [sequence dispatcher](../../../../draft/src/server/sequence_proof.rs#L2408) generates jobs only for recognized contracts and signatures. Its nearby two-argument byte lookup expects [a single first-byte rule, a U8 needle and an Option<Usize> result](../../../../draft/src/server/sequence_proof.rs#L2541). The ordinary [fallback](../../../../draft/src/server/lib.rs#L2016) marks these three exact ByteSlice/I64 sources unsupported. The required capability is a source-bound typed direct-index model and ordinary lowering of the admitted signed request and computed-index expression. It must generate a bounds assertion *before* the second guard redirects out-of-bounds offsets. Checking only the guarded physical load cannot distinguish the required control at the boundary.
- **POB-025 O2.** The same typed model must bind the requested slot, the selected slot and the loaded U8, and relate them to the I64 encoding on all admitted paths, including the guarded failure result. The generated result obligation needs its O1 premise and exact body and contract identity. Both positive typed bodies and the original guarded shift can then exercise the same ordinary role.

These prerequisites describe the missing generation capability under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and the checking boundary under [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md). The study stops at the current gates. Criterion c3 stays open.

## Reproduction and review

The [build tool ledger](build-tools.log) records Rust and Cargo 1.85.1, GNU ld 2.44, GCC 14.2.0, Python 3.12.14, Boogie 3.5.5, .NET 8.0.428, Z3 4.13.3, and the lockfile digest. The research branch has the baseline's exact tracked build and fixture files. The [first build log](build-1.log) and [second build log](build-2.log) record locked builds into fresh target trees at the same absolute path. The two server binaries were byte-for-byte identical with SHA-256 `10b781797224ff386a210d75db63a60959f41a437a856889a74b74f189908f87`. The first build took 2m 33s and the second 2m 38s. [Binary digests](binaries.sha256). Both logs retain the baseline's seven compiler warnings.

From the root of a clean checkout of the evidence revision on the maintained Cloud image, use new scratch directories. A single build suffices to reproduce the probes. For the digest comparison, rename the first target tree aside and repeat the locked build at the same target pathname. Match the captured dispositions and the checker output. Workspace and run IDs can vary between live runs.

```sh
source /workspace/.llmlang-tools/server-session.sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/C3-MAINTAINED-TOOLCHAIN-01
scratch=$(mktemp -d /workspace/scratch/c3-replay.XXXXXX)
export TMPDIR="$scratch"
export CARGO_TARGET_DIR="$scratch/target"
cargo +1.85.1 build --locked --manifest-path draft/build/server/Cargo.toml
PYTHONHASHSEED=37 python3 -B "$study/probe.py" "$CARGO_TARGET_DIR/debug/llmlang-server" \
  "$scratch/ordinary" > "$scratch/observations.json"
python3 -B "$study/check_observations.py" "$scratch/observations.json" | diff -u "$study/summary.json" -
```

The checker also runs directly on the committed observation file. The five mutation checks assess evidence binding and are distinct from the three unavailable functional assertion controls. The branch is prepared for independent review. Hosted rendering and registry transition checks were outside this branch-only evidence task.
