# RT-07 — Provenance of the pinned Logos verdict's native axioms

- **Registry study** `certificate-source-correspondence`, c4, SCW-34.
- **Experiment** LOGOS-NATIVE-AXIOM-ORIGINS-01.
- **Baseline** `483a4ab718fda7327cca3f417e373c83caf65a1a`.
- **Evidence** Exact compiled Lean environment, independently matched source and artifact identities, and offline policy controls.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and prior evidence

Which native computation dependencies does the exact pinned Logos
verdict theorem require, and can we attribute their declarations
to the compiled modules from which Lean loads them? The
[full upstream build and composition](RT-07-LOGOS-VERDICT-PROOF-2026-11-25.md)
records the successful 614-rule build and complete transitive axiom
names. That study distinguishes the runtime's reported verdict
from the soundness theorem relative to its declared axioms.
This follow-up derives the native declarations' origin from the
compiled Lean environment and compares it independently with the
prior names and pinned upstream source files.

A native computation axiom here is an imported private axiom
introduced by Lean's `native_decide` route. Its logical
declaration lets the proof term depend on a proposition established
by native evaluation. The runtime route separately checks the
refutation and its translations for actual parsed proof input.
The [runtime trust study](RT-07-LOGOS-CHECKER-TRUST-BOUNDARY.md)
describes which checks the runtime executes. The present audit
inspects the semantic theorem's imported axiom declarations.
It does not infer the rules needed by one particular proof run
from the whole-verdict theorem's reachable declarations.

~~~mermaid
flowchart LR
    B["Exact cached Cpc.ApiCorrect object"] --> K["Pinned Lean environment"]
    K --> A["Collect both roots' transitive axiom declarations"]
    A --> O["Read each imported defining module and proposition shape"]
    N["Prior full-name roster"] --> C["Check origin and archive identity"]
    O --> C
    P["Pinned upstream source and compiled module members"] --> C
    C --> S["Compare standard-only policy with archival identity"]
~~~

The environment reports actual module indices for declarations.
The independent reader uses the full names from the historical
ledger to check those origins. It compares each originating
source file against its upstream Git blob and hashes its selected
compiled public and private module members. This binds the
observed cache to exact identities at the time of the audit.

## Tests and results

| SCW-34 check | Falsifying outcome | Observation and remaining scope |
| --- | --- | --- |
| Exact proof artifact and roots | Changed source or compiled API identity, or a different closure. | The selected `Cpc.ApiCorrect.olean` and source digests match the prior full-build receipt. The verdict and proof-file theorem roots expose the same 3 standard and 2,118 native declarations. Their names exactly match the prior roster. |
| Actual declaration origin and shape | An axiom has the wrong defining module, lacks a pinned source/object, or has an unexpected declaration class. | All 2,118 are axiom declarations in the loaded Lean environment. Each is a Boolean equality to true. None is flagged as unsafe in its declaration metadata. The 194 native origin modules all match their independently parsed full-name prefixes and pinned source blobs. The ledger retains identities of each public and private compiled module file. |
| Standard-only comparison | A root with undeclared native trust appears eligible. | A policy allowing just `Classical.choice`, `Quot.sound` and `propext` refuses the whole-verdict closure for both roots. The axiom declaration's safety flag supplies no authorization under that comparison. |
| Exact archive identity | An altered proof object or incomplete or reattributed axiom roster still matches the archive identity. | The exact recorded roster matches. Withholding one native declaration, changing its attributed module or changing the compiled API digest each refuses the offline identity comparison. An archive match supplies provenance for a trust review. It confers no release authority. |

| Largest native origin modules | Distinct axiom declarations |
| --- | ---: |
| `Cpc.Proofs.Rules.Bool_not_ite_elim` | 601 |
| `Cpc.Proofs.Closed.IsClosedRec` | 169 |
| `Cpc.Proofs.Rules.String_length_pos` | 49 |
| `Cpc.Proofs.RuleSupport.Evaluate.SoundBitVec` | 39 |
| `Cpc.Proofs.Rules.Bv_smulo_elim` | 35 |

The counts are declarations in the reachable whole-verdict closure.
These differ from proof-step counts in any source certificate and from
the number of independent normative decisions. The
[complete compressed ledger](LOGOS-NATIVE-AXIOM-ORIGINS-01/origins.json.gz)
retains exact names, actual modules, declaration shapes, flags and
module identities. The [summary](LOGOS-NATIVE-AXIOM-ORIGINS-01/summary.json)
records the checks and the distribution's largest origins. A table
shows the categorical result without a timing chart.

## Trust boundary and reproduction

The [preregistered audit](LOGOS-NATIVE-AXIOM-ORIGINS-01/protocol.json)
uses the prebuilt pinned Logos checkout and verification Mathlib
revision, Lean 4.34.0 at `293d5d0c0c3f3dded4688b3ccd6a33939ac5102b`,
and CPython 3.12.14. The [Lean audit](LOGOS-NATIVE-AXIOM-ORIGINS-01/Origins.lean)
uses the actual environment's axiom-declaration variant and module
index. The [replay](LOGOS-NATIVE-AXIOM-ORIGINS-01/check.py) pins the
earlier repository and tool inputs. It uses symlinks in a separate
temporary directory to assemble the runtime and verification object
namespaces without changing the caches. The data streams and summary
both reproduced byte-for-byte in the two runs.

~~~sh
study=research/formal-verification/RT-07/LOGOS-NATIVE-AXIOM-ORIGINS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LOGOS_CHECKOUT"     "$LEAN_434_PREFIX" "$out/$seed" || exit 1
  cmp "$study/origins.json.gz" "$out/$seed/origins.json.gz" || exit 1
  cmp "$study/summary.json" "$out/$seed/summary.json" || exit 1
done
~~~

The observations attribute each declared assumption for these roots.
They do not re-evaluate the corresponding native computations or
certify that the cached artifacts were built independently from
source. The eligible fragment can still use a separately justified
route, as in the earlier [restricted affine comparison](RT-07-RESTRICTED-AFFINE-CERTIFICATES-2026-11-25.md).
Using the whole-verdict route as required evidence would need a
separate accepted native trust disposition or an independent proof
with the permitted dependency set. The
[Stage 2 criterion](../../research-management/registry/stage-2.json)
stays open for that decision and the outstanding SCW-35–41 source,
axiom and pinned CI controls. Q1–Q4 exercise the read-only provenance
and policy comparisons within this scope. Q5 retains the exact
authority boundary. Hosted Mermaid rendering and separate human review
remain pending.
