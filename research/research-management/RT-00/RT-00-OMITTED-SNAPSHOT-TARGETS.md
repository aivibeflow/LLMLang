# RT-00 exact destinations missing from the OCI and Alive2 copies

- **Registry study ID** `corpus-reconciliation`, criterion c5.
- **Experiment** RT-00-OMITTED-SNAPSHOT-TARGETS-01.
- **Applicability baseline** `43719a62c5b5cff242d2fcdf4b929611cf0b4f87`.
- **Evidence** Pinned local blobs, GitHub Git tree projections, exact cited OCI Markdown bytes and local anchor checks.
- **Decision status** No change to the reference manifest or verification policy.

## Problem and scope

The [external snapshot audit](RT-00-D-EXTERNAL-SNAPSHOT-PROVENANCE-AUDIT-2026-11-20.md)
establishes the integrity of the contents selected for copying and
records 38 unresolved relative references in the OCI and Alive2 files.
The [historical link audit](RT-00-ATTRIBUTION-DISCREPANCY.md) identifies
separate measurements by run and checkout. For a reader following an
omitted reference, neither finding identifies the exact upstream target
bytes and anchor or establishes which LLVM validation evidence the
local README supports. The [scope](OMITTED-SNAPSHOT-TARGETS-01/scope.md)
fixes the complete relative-link cohort for these two source groups.

## Checks and outcomes

| Check and hypothesis | Falsifier | Observed result | Remaining scope |
| --- | --- | --- | --- |
| Pin every omission to its copied source and exact upstream tree. | Shifted occurrence population, wrong local Git identity, a target absent upstream or an accidentally copied target. | All six copied files and licences match the upstream manifest. All 38 original relative occurrences remain locally unresolved at the exact pin. They lead to 13 distinct Git blobs at the two declared upstream revisions. | The source copies stay partial. No missing file is installed in the reference tree. |
| Check fragments against the named target source. | A cited fragment fails against the exact target, or a deliberately absent fragment passes. | The 18 fragment-bearing occurrences refer to 12 distinct path/fragment pairs, all in OCI. Reading the pinned headings and an independent Lychee 0.24.2 run both locate all 12. A fabricated heading on a real target fails, exit 2. | Browser-specific behavior and transitive links from the recovered pages stay outside the cohort. |
| Identify the evidence supplied by the Alive2 README. | The README-only bytes identify the actual measured translation validator or include its source. | The actual RT-13 receipt names a separate source revision. Its README, CMake build file and `alive-tv` source have three different blob identities from the reference revision. Neither source file needed by the build is copied locally. | The previous exact build and five comparison cases retain their own evidence. This study re-executes no compiler or verifier. |

The result distinguishes an omitted local destination from an invalid
document reference. A later current upstream page would be a different
source. The pinned roster instead identifies the path and blob
at the same revision as the copied file.

~~~mermaid
flowchart LR
    S["Copied source and exact Git coordinate"] --> L["Resolve relative path in local tree"]
    L -->|Omitted| U["Look up same path at the pinned upstream commit"]
    U --> G["Bind exact upstream Git blob"]
    G --> H["Check cited fragment in exact Markdown"]
    G --> B["Record resource metadata or separate build scope"]
~~~

The graph separates local availability, upstream provenance, fragment
validation and evidence applicability. The [receipt](OMITTED-SNAPSHOT-TARGETS-01/evidence.json)
records the exact original link literal, source line and blob, normalized
local destination, upstream revision and target identity for each occurrence.

## Coverage and affected claims

| Family or source | Unresolved occurrences | Distinct omitted files | Exact scope |
| --- | ---: | ---: | --- |
| OCI descriptor | 6 | Included in the OCI subtotal | Rules for annotations, index descriptors and content descriptors |
| OCI image layout | 7 | Included in the OCI subtotal | References from layout to manifests, indexes, config and layers |
| OCI manifest | 19 | Included in the OCI subtotal | Layer application, descriptor constraints and media compatibility |
| OCI subtotal | 32 | 7 | All missing fragments are in this group |
| Alive2 README | 6 | 6 | Five media references and one bug-list file |

The exact OCI commit is `4feed4a6674e59d301b9294f187ac46acb2de99f`.
The seven destinations and their occurrence counts are `annotations.md`
(4), `config.md` (3), `considerations.md` (2), `conversion.md` (1),
`image-index.md` (6), `layer.md` (10) and `media-types.md` (6).
The recovered anchors include the OCI annotation rules, index property
descriptions, media compatibility matrix, image ID and layer application.
A report relying on such detail should cite the pinned original
destination instead of treating the locally copied subset as a complete
OCI specification. The RT-05/11/12 prior-art references retain their
version and exact copied bytes. [Reference register](../../references/README.md)

The Alive2 documentation commit is
`3bdd4f5e1cefa47057e93110e707acd11cfe08e4`.
Git tree metadata confirms each omitted asset and the bug-list path.
The asset bodies were not downloaded. No claim about the reported
bugs was assessed. The RT-13 validation experiment instead used
upstream source `84041960f183aec74d740ff881c95a4ce5234d3d` with
Debian LLVM 19.1.7 and a separate recorded CMake adjustment. Its
observations arise from the exact linked tool and module fixtures
and cannot transfer through a versioned documentation reference.
[RT-13 comparison](../../compiler-and-translation/RT-13/RT-13-ALIVE2-VELLVM-COVERAGE-2026-11-24.md)
· [Pinned build recipe](../../compiler-and-translation/RT-13/LLVM-VALIDATORS-01/BUILD.md)

## Reproduction and limits

Use Git and CPython 3.12.14 with Lychee 0.24.2 at the executable SHA-256
in the receipt. The [upstream record](OMITTED-SNAPSHOT-TARGETS-01/upstream.json)
preserves GitHub Git API projections captured on 2026-12-20. The
[OCI anchor source archive](OMITTED-SNAPSHOT-TARGETS-01/oci-fragment-sources.json)
contains the exact UTF-8 bytes of the six OCI pages used to check
fragments, with the [recorded Apache licence](../../references/snapshots/OCI/LICENSE-APACHE-2.0.txt).
They are kept as measurement inputs outside the copied reference
tree. The runner reconstructs all 38 local omissions, checks against
the prior incidence ledger and independently resolves unique anchors
using both rendered files and exact heading lines. Text and table
counts suffice because the experiment is categorical.

~~~sh
study=research/research-management/RT-00/OMITTED-SNAPSHOT-TARGETS-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --lychee "$LYCHEE" > "/tmp/omitted-targets-$seed.json" || exit 1
  cmp "$study/evidence.json" "/tmp/omitted-targets-$seed.json" || exit 1
done
~~~

A changed copied blob, a pinned upstream path mismatch or a missing
fragment would reopen that finding. Root-absolute MCP site paths,
the already separate REAPI import closure, links beyond one hop,
translation parity and unrelated source accessibility remain outside
this study. Criterion c5 stays open. Hosted Mermaid rendering and
independent human review were not repeated.
