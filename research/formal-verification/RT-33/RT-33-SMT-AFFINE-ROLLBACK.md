# RT-33 — Clean rollback to the retained affine proof package

- **Registry study** `smt-38-40-bootstrap`, c4.
- **Experiment** SMT-AFFINE-ROLLBACK-01.
- **Baseline** `15e18a3b` (full revision in the [protocol](SMT-AFFINE-ROLLBACK-01/protocol.json)).
- **Evidence** Exact archive member comparisons, isolated clean builds, serialized module replay and independent theorem checking.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and prior evidence

Can a clean build recover the exact retained affine proof package after
rebuilding the same sources under a different Lean release? The
[independent kernel study](RT-33-SMT-KERNEL-EXPORT-RECHECK.md) recorded
`Qualification.checked`, which proves unsatisfiability of one
three-row affine query. Nanoda validated that root under the fixed
strict axiom policy. This checked root and its original artifact
record supply the independent evidence for the retained Lean 4.36
profile. The [native artifact study](RT-33-SMT-AFFINE-NATIVE.md)
separately measures native checker behavior. The current experiment
tests module and proof provenance through clean profile selection
and recovery.

A **build profile** here selects the release, its installed library
and matching compiled package members. The **retained profile** is
Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. Lean
4.34.0 at `293d5d0c0c3f3dded4688b3ccd6a33939ac5102b` is an alternate
profile with different compiled module identities. The exact
[preregistered protocol](SMT-AFFINE-ROLLBACK-01/protocol.json) requires
the same checked sources in empty working directories for both
profiles and for the return to the retained one. It keeps the compiler
import decision, profile matching and strict proof recheck separate.

~~~mermaid
flowchart LR
    A["Compare named runtime and compiler bytes against cached archives"] --> B["Clean retained build"]
    A --> C["Clean alternate build"]
    B --> D["Independently check retained proof root"]
    C --> E["Test compatibility of alternate dependency with retained package"]
    B --> E
    E --> F["Rebuild retained profile in an empty directory"]
    F --> G["Require exact module and proof recovery"]
    G --> H["Independently recheck recovered root"]
~~~

The mixed package combines the retained `Qualification.olean` with the
alternate `LinearCertificate.olean`. Neither complete manifest has
that pair. The stock retained compiler independently attempts to
import the alternate dependency by checking the original
`Qualification.lean` against it. Each result has its own receipt.

## Tests and observations

| c4 check | Falsifying outcome | Observed result | Boundary |
| --- | --- | --- | --- |
| Bind selected installed components to cached releases. | A compiler, serialized checker, direct Std object or Lean runtime library differs from its corresponding archive member. | All four selected members in each of two release archives matched the corresponding installed files. The archives were read without extracting their trees. | This compares local cached bytes. Publisher authentication, source construction and the full imported-library closure remain unverified. |
| Cleanly build and replay both exact sources in each profile. | An admitted build starts from existing package objects, disagrees with the pinned source, or fails serialized replay. | The retained, alternate and rollback directories each produced and replayed both modules. The alternate build produced two different module digests. The tool also recorded and hashed four direct dependency entries per directory. | The alternate profile receives its own compiler and serialized kernel checks. It has no independent Nanoda evidence in this experiment. |
| Discriminate a mixed profile from clean rollback. | The mixed pair satisfies a complete manifest, or clean rollback does not recover the retained module pair. | The mixed pair failed both manifest comparisons. In the separate compiler check, Lean 4.36 exited 1 with `incompatible header` on the alternate dependency. Clean rollback reproduced both retained object hashes. | The mixed release check concerns this exact archived package and loader pair. |
| Recover independently checked proof evidence. | A changed exported root, changed policy, wrong exact checker tool or failed independent replay on retained or rollback. | Both retained builds reproduced the prior 5,428,035-byte `Qualification.checked` export with identical digest. Nanoda checked 1,992 declarations on each run with zero typechecker errors and reported the existing separate pretty-printer diagnostic `Unable to print axioms`. The original axiom allowlist and rejection policy were preserved. | Two checks of the same exact root. No general theorem transport or production bootstrap qualification. |

The full [machine receipt](SMT-AFFINE-ROLLBACK-01/evidence.json) records
the two archive digests, exact members, dependencies returned by the
compiler, checked module manifests, incompatibility diagnostic and
strict proof replay. Hash matching correlates the current objects with
the already validated root without elevating unchanged dependency bytes
to a trusted build from source. The package-selection check compares
the named modules as one pair. Retaining only the top-level module
identity would discard the demonstrated profile distinction.

## Reproduction and remaining work

Use CPython 3.12.14, Python zstandard 0.25.0 and the two cached
Lean distributions and their `lean-<version>-linux.tar.zst` archives
on Linux x86-64. The retained profile also needs the exact
`leanexport` and `nanoda_bin` tools recorded in the previous study.
The [runner](SMT-AFFINE-ROLLBACK-01/check.py) isolates three package
directories, checks that they begin empty and streams the selected
archive members. No complete release extraction or fresh tool install
is needed. The comparisons are categorical, so the workflow and
result table suffice without a timing chart.

~~~sh
study=research/formal-verification/RT-33/SMT-AFFINE-ROLLBACK-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LEAN_TOOL_CACHE"     > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
~~~

The [Stage 2 criterion](../../research-management/registry/stage-2.json)
remains open. A full bootstrap still needs independently justified
and reproducible compiler/checker tool builds, a complete transitive
trusted dependency inventory, and preserved native and publication
gates through a maintained rollback route. The selected data cover
package identity and proof revalidation under fixed tools. Q1–Q4
apply only to that scoped comparison and its incompatible object
control. Q5 retains the wider trust boundary. Hosted Mermaid rendering
and separate human review remain pending.
