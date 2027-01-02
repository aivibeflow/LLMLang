# RT-33 managed verifier discovery on the retained independent libc route

- **Registry study:** `vcg-10-migration`, criterion c5.
- **Experiment:** VCG-INDEPENDENT-IO-DISCOVERY-01.
- **Baseline:** `392073a00dc38b816ed86e3ba59c2dc0d38447de`.
- **Decision status:** Research under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

The [exact managed replay](RT-33-VCG-MANDATORY-INDEPENDENT-IO.md)
checks mandatory independent libc behavior and finds that the published
source still carries named assumptions. The [ABI shard comparison](RT-33-VCG-MANAGED-CI-COVERAGE.md)
finds a clean-discovery success on one neighboring fixture and a
Boogie-dependent proof on another. This experiment asks which behavior
the exact independent libc leaf exhibits when managed verifier tool
discovery is disabled. The independent runtime profile names the built
executable, and the experiment tests authoring and publication under
separate discovery environments.

## Preregistered tests

| Criterion | Expected comparison and falsifier |
| --- | --- |
| D1 · Equal fixture and tools | Two fresh local Toolchain catalogues use the exact maintained package inputs, body, archived server binary, Rust and Z3. The discovery PATH contains only explicitly named native tooling and exposes none of .NET, Boogie, Java or Why3. The managed run adds the exact archived Boogie and .NET paths. Tool or subject drift invalidates the comparison. |
| D2 · Ordinary admission | Observe package import, normal authoring verification and commit in each environment. Report a named refusal if the restricted route stops, with the same managed route as a positive control. Any claim that the restricted route passes requires the actual maintained authoring assertions and recorded publication. Do not override a failed check or substitute an older published artifact. |
| D3 · Native consequence | For each successfully published profile build O0 and O3 from that exact snapshot and run the four maintained payload assertions plus the earlier independent ELF and payload oracle. A behavior, assumption or phase discrepancy is a result. Replaying a prebuilt binary here does not qualify the required clean build and installation criterion. |

Use the previously archived managed observation as a separately pinned
positive expectation. Fresh snapshots contain run-specific proof history
identities. Retain raw identities and compare the stable verification,
build and runtime facts independently from those history IDs.

## Observed results

| Criterion | Restricted discovery | Restored managed discovery |
| --- | --- | --- |
| D1 · Same inputs | Exact maintained source, archived server, Rust and Z3. Explicit native PATH, with no managed tool on it. | Same inputs and PATH. Exact Boogie and .NET paths additionally configured through their environment variables. |
| D2 · Normal authoring and publication | Same authored implementation, `PARTIALLY_VERIFIED`, four primitive and 14 syscall assumptions, commit and exact reimport as `unchecked`. | Same observed verification, assumption and publication states. |
| D3 · Native build and test | Both static artifacts pass the four maintained payload checks. Sizes are 21,728 bytes at O0 and 13,376 bytes at O3. | Same sizes, payload outcomes and O3 text. O0 text identity differs between discovery profiles. |

The [three paired receipts](VCG-INDEPENDENT-IO-DISCOVERY-01/evidence.json)
report stable per-profile text digests and behavior. Every mode has eight
native executions per run, for 48 across the three comparisons. The same
four concrete payloads are interpreted by the fixture and separately
checked against the bounded byte oracle. Fresh package identities and
full ELF files differ, and their digests are retained per run. The
stable O0 difference limits claims about binary equivalence. Its cause
was outside this experiment. The restored profile matches the earlier
managed replay's O0 and O3 text and all payload outcomes.

A supplemental run with strace 6.13 records the `execve` calls of the
ordinary fixture and its child processes. Both profiles report two
attempts to launch `rustc` and four attempts to launch each generated
executable. Neither profile shows an `execve` of Boogie, .NET, Java,
Why3 or Z3. The extraction binds executable names to the exact fresh
snapshot and omits command arguments, live paths and process IDs.
This trace observes the exercised process route. It supplies no
general guarantee about dynamic libraries, all package shapes or other
system-call routes for executing a program.

```mermaid
flowchart LR
    S[Exact maintained source and dependency recipes] --> R[Restricted discovery]
    S --> M[Restored managed discovery]
    R --> C[Ordinary verification, publication and reimport]
    M --> C
    C --> T[Check scoped assumptions and exact native builds]
    T --> O[Compare payloads and executable sections]
```

The discovery profiles separate the engine setup required by a
server from tools actually executed for this leaf. The result adds one
concrete retained case that completes the ordinary route with restricted
discovery. The unchanged assumptions still need the established
admission policy. The criterion remains open for the other selected
subjects and a clean build and installation of the Toolchain.

## Reproduction and quality review

Use CPython 3.12.14 on Linux x86-64. The [runner](VCG-INDEPENDENT-IO-DISCOVERY-01/check.py)
binds the source, native tooling, managed archive and exact process
inputs. The [comparison](VCG-INDEPENDENT-IO-DISCOVERY-01/compare.py)
fails if the declared stable fields differ across the three paired runs
and audits the traced native invocations. It preserves the fresh
identity fields separately. The checked-in raw receipts retain the
paired verification and runtime facts for [seed 37](VCG-INDEPENDENT-IO-DISCOVERY-01/raw-37.json),
[seed 91](VCG-INDEPENDENT-IO-DISCOVERY-01/raw-91.json) and
[traced seed 113](VCG-INDEPENDENT-IO-DISCOVERY-01/raw-113.json).

```sh
study=research/formal-verification/RT-33/VCG-INDEPENDENT-IO-DISCOVERY-01
out=$(mktemp -d)
set -- "$ROOT" "$LLMLANG_SERVER_RESEARCH" "$RUSTC" "$Z3" "$BOOGIE" "$DOTNET_ROOT"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$@" > "$out/raw-$seed.json" || exit 1
done
PYTHONHASHSEED=113 strace -f -qq -s 192 -e trace=execve -o "$out/execve.txt" \
  python3 -B "$study/check.py" "$@" > "$out/raw-113.json" || exit 1
python3 -B "$study/compare.py" "$out/raw-37.json" "$out/raw-91.json" \
  "$out/raw-113.json" "$out/execve.txt" > "$out/evidence.json"
jq -S 'del(.fresh_identities)' "$out/evidence.json" > "$out/stable.json"
jq -S 'del(.fresh_identities)' "$study/evidence.json" > "$out/archived.json"
cmp "$out/stable.json" "$out/archived.json"
```

Q1–Q2 are covered by the pinned server, current fixture and archived
evidence comparison. Q3–Q4 are covered by the paired environments,
explicit assumptions, exact reimport check and independently predicted
native outcomes, including both payload refusals per optimization. Q5
retains the bounded claim and leaves production migration open. No
timing comparisons were taken. Hosted rendering and separate technical
review remain outstanding.
