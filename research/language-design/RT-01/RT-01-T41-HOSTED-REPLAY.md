# RT-01 T41 — Independent hosted replay of archived proof inputs

- **Registry study** `optimization-preservation/c2`
- **Experiment** `T41-HOSTED-REPLAY-01`
- **Baseline** `7e6b6ab99bede36c710ffb13c01a624be11db7b1`
- **Evidence** Local reproduction of an independent research job. Hosted execution pending at protocol publication.
- **Decision status** Exploratory

The [archived native sum replay](RT-01-T41-BINARY-ARITHMETIC-PATHS.md) checks the actual linked O3 bytes against the source-prefix oracle, earlier loaded traces and separate Lean arithmetic and instruction-decoding facts. Running the same checks in an independent checkout tests whether those results depend on unrecorded local preparation. This follow-up makes the bounded reproduction runnable in hosted CI. The [preregistration](T41-HOSTED-REPLAY-01/protocol.json) at `4227f480` fixes its inputs, controls and acceptance criteria.

The [research workflow](../../../.github/workflows/rt01-t41-exact-replay.yml) checks both replay seeds against the exact archived evidence, three export projections, generated Lean input and recorded axiom lists. It uses read-only contents access and exact third-party action commits. The selected Lean release archive and executable are both pinned by byte digest. The workflow obtains the exact input history and keeps the research receipts on the run. Existing required CI workflows retain their responsibilities.

~~~mermaid
flowchart LR
    G["Independent checkout with exact archival history"] --> C["Rebuild byte and source correspondence receipt"]
    L["Pinned Lean distribution and executable"] --> K["Check arithmetic, source model and extracted encodings"]
    C --> K
    C --> V["Compare both seeds with archived receipts"]
    K --> V
    X["Changed generated input and changed checker"] --> R["Verify identity rejection"]
    V --> O["Archive check outputs tied to the checkout"]
    R --> O
~~~

| Check | Local result | Hosted completion condition |
| --- | --- | --- |
| Exact replay of original bytes and normalized observations | Both Python seeds reproduced the archived receipt and generated proof inputs byte for byte. Each exact retained ELF has 2,586 checked calls and 11,181 observed reads across projections. | The exact PR workflow run reproduces the same receipts. |
| Lean replay and selected property refusals | Both seeds reproduced the same Lean receipt. The altered generated input and fake checker path failed their expected identity assertions. The three byte-model controls also reproduced from the existing study. | The run retains both the Lean receipts and the two identity-refusal outcomes. |
| Existing gate scope | Local YAML validation confirms exact action pins, read-only permissions and nonpersistent checkout credentials. | A separate job is listed on the PR while existing required CI retains its criteria. |

The job checks archived finite cases and the existing selected proof lemmas. It does not execute the retained binaries or rebuild the original compiler. General source extraction, compiler correspondence, native loaded state and external panic scope remain open. Under [ADR-082](../../../draft/adr/082-native-verification-ir-and-vcg.md) the independently checked facts keep their declared premises and subjects.

Run the [same entry](T41-HOSTED-REPLAY-01/replay.sh) from the repository root with CPython 3.12.14 and the exact Lean 4.36.0 executable. It writes the checked checkout, tool versions, matched receipts and named refusals to the selected output directory.

~~~sh
out=$(mktemp -d)
bash research/language-design/RT-01/T41-HOSTED-REPLAY-01/replay.sh "$LEAN" "$out"
~~~
