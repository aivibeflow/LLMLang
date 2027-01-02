# RT-32 ordinary portable premise lifecycle

**Study** `conditional-proof-authority/c2`. **Experiment** `ORDINARY-PORTABLE-PREMISE-LIFECYCLE-01`. **Baseline** `489f4f227125481d5ae194185a82c8ef04a6b109`. **Disposition** Partial. The [scope](ORDINARY-PORTABLE-PREMISE-LIFECYCLE-01/scope.md) documents the lifecycle checks published at `4c68f734`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the reported advance registration at `84aab65b`.

## Question and method

[Portable provider closure](RT-32-PORTABLE-PROVIDER-CLOSURE.md) compares three real provider versions in fresh consumer catalogs. The [local authority comparison](RT-32-CONDITIONAL-PROOF-PUBLICATION-AUTHORITY.md) checks exact mathematical premises and candidate revocation in a separate Lean and SQLite fixture. The current experiment checks what the ordinary gate does when one catalog and candidate workspace retain earlier exact proof history. It changes the selected dependency while fixing the caller, presents a genuinely different ordinary package at an occupied version, and attempts to publish using the earlier optimistic revision.

The consumer has the original no-argument scalar body and result contract. A **local proof** checks its body and public refinement given the published interface premise. The **terminal closure** checks the exact selected implementations under the maintained leaf profile for every registered target. The **publication** is a separate ordinary commit at the current workspace revision. The default implementation returns 37, and the actual macOS AArch64 selection returns 81 in every provider. The second version and the separate same-version candidate reach 81 through an exact local helper. The independently read export and declaration rows supply 56 selected target cases per replay across the four genuinely authored provider packages.

```mermaid
flowchart LR
    V1["Direct dependency and exact old proof"] --> P["Publish first version and retain history"]
    P --> A["Preview another version in same catalog"]
    A --> D["Repin to verified delegated provider"]
    D --> S["Refuse stale preview and commit"]
    D --> U["Current local proof checks; leaf closure refuses"]
    U --> R["Repin to restored direct provider"]
    R --> C["Check new exact contexts and publish"]
```

The missing dependency and conflicting same-version package are each refused before the gate could evaluate a new caller theorem. The two errors preserve the active ordinary binding. The earlier valid proof remains evidence about its own exact selection.

## Results

| Actual ordinary case | Local proof at that request | Terminal closure and publication |
| --- | --- | --- |
| Exact direct version 1 | Both ordinary roles verified | First consumer version publishes and its history remains readable. |
| Missing version 2 before import | The edit stops before a new proof | `MissingDependency`. The current workspace revision and selected version stay exact. |
| Different valid provider package at existing version 1 | The import stops before a new proof | `Conflict`. The conflicting snapshot lookup gives `MissingReference`. A fresh empty catalog accepts the separately published provider and its consumer has a verified local proof with an unsupported terminal closure. |
| Earlier request after repin | Both stale requests stop before a new proof | Preview and commit each return `StaleRevision`. |
| Current delegated version 2 | The same conditional Boogie query still verifies both procedures | `UnsupportedProfile` at both preview and commit. The candidate supplies no admitted context or new package. |
| Restored direct version 3 | The same local proof checks | The current consumer version publishes using two fresh exact obligation contexts. |

Both seeds retain the exact same local conditional query for versions 1–3. A detached repeat checks its two procedures with the pinned Boogie installation. The terminal claims use new context identities when the binding is restored. The experiment checked all 47 files and four proof-run rows from the old publication after the rejected and recovered cases. The actual historical ordinary package bytes remain equal through the experiment. The fixture's bounded independent source projection follows the exact delegated helper and agrees with the direct result. [Seed 37](ORDINARY-PORTABLE-PREMISE-LIFECYCLE-01/replay-37.json) · [Seed 91](ORDINARY-PORTABLE-PREMISE-LIFECYCLE-01/replay-91.json) · [Independent comparison](ORDINARY-PORTABLE-PREMISE-LIFECYCLE-01/evidence.json)

The older Lean/SQLite experiment independently reproduces byte-for-byte under both seeds. Its 32 candidate-policy cells distinguish closed-only visibility and conditional-draft visibility from a strict local publishing transaction. Each display policy publishes four cases and has three currently applicable histories at the end of its separate trials. It records a closed local theorem and mathematical composition with an inactive historical row after fixture revocation. The ordinary conflict in this report is a package-version identity conflict. The modeled provider dispute and candidate revocations come from that earlier fixture and have distinct evidence classes. A categorical table gives the material outcome comparisons without timing claims.

## Reproduction and remaining evidence

Run from the repository root with Git revision `489f4f22` available. The
historical Stage 2 registry supplies the question and criterion as they
stood before this report was added. Its recorded digest is independent
of subsequent registry updates. The runner still compares the other
17 inputs, including the earlier policies, provider fixture, server
sources and accepted decisions, with the checkout.

The following check compares those 18 source digests to the archived
first run without loading the server or the policy tools.

```sh
python3 -B - <<'PYTHON'
import json, runpy
from pathlib import Path
study = Path("research/formal-verification/RT-32/ORDINARY-PORTABLE-PREMISE-LIFECYCLE-01")
pins = runpy.run_path(str(study / "check.py"))["source_pins"](Path.cwd())
saved = json.loads((study / "replay-37.json").read_bytes())["sources_sha256"]
assert len(pins) == 18 and all(saved[path] == digest for path, digest in pins.items())
PYTHON
```

For the full replay use CPython 3.12.14, the ordinary server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with executable SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`, and the prepared Boogie 3.5.5.0 and Z3 4.13.3 environment. Use the exact Lean 4.36.0 installation for the prior fixture. The [runner](ORDINARY-PORTABLE-PREMISE-LIFECYCLE-01/check.py) validates the old conditional query, provider source, server and historical policy replay. The [comparator](ORDINARY-PORTABLE-PREMISE-LIFECYCLE-01/compare.py) independently checks observed phase boundaries and both candidate policy dispositions.

```sh
rt=research/formal-verification/RT-32
study="$rt/ORDINARY-PORTABLE-PREMISE-LIFECYCLE-01"
prior="$rt/CONDITIONAL-PROOF-PUBLICATION-AUTHORITY-01"
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$prior/check.py" --lean "$LEAN" > "$out/policy-$seed.json" || exit 1
  cmp "$prior/evidence.json" "$out/policy-$seed.json" || exit 1
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" \
    --policy-replay "$out/policy-$seed.json" > "$out/ordinary-$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/ordinary-37.json" "$out/ordinary-91.json" | cmp "$study/evidence.json" -
```

The observed ordinary schemas expose package path import and optimistic workspace revision checks. The [maintained provider gate](../../../draft/src/server/provider_admission.rs) recomputes provider admission for the exact imported binding. The public [Toolchain schema](../../../draft/src/server/main.rs) exposes no maintained premise issuer selection, retirement or competing publication-policy operation. The competing policy evidence here remains the genuine local SQLite fixture. Criterion c2 remains open for the ordinary authority edge already identified by the earlier reports. Its next test needs issued and retired authentic premise evidence on a fixed consumer, with separate current applicability, closure and publication outcomes under the supported policies. The evidence obligations and existing gates under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) remain in effect. [Stage 2 registry](../../research-management/registry/stage-2.json)
