# RT-01 T41 — Independent hosted replay of archived proof inputs

- **Registry study** `optimization-preservation/c2`
- **Experiment** `T41-HOSTED-REPLAY-01`
- **Baseline** `7e6b6ab99bede36c710ffb13c01a624be11db7b1`
- **Evidence** Local reproduction and a successful independent hosted research job with checked archive bytes.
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

| Check | Local result | Independently checked hosted result |
| --- | --- | --- |
| Exact replay of original bytes and normalized observations | Both Python seeds reproduced the archived receipt and generated proof inputs byte for byte. Each exact retained ELF has 2,586 checked calls and 11,181 observed reads across projections. | Both hosted generated inputs and full replay receipts match the archive. |
| Lean replay and selected property refusals | Both seeds reproduced the same Lean receipt. The altered generated input and fake checker path failed their expected identity assertions. The three byte-model controls also reproduced from the existing study. | Both proof receipts match. The archive contains the two named input refusals. |
| Existing gate scope | Local YAML validation confirms exact action pins, read-only permissions and nonpersistent checkout credentials. | The separate job completed successfully on the PR with the existing required gate definition intact. |

[GitHub Actions run 50586057803](https://github.com/aivibeflow/LLMLang/actions/runs/50586057803) records PR head `023b7f5d98db3771dc1b29123c0821b8d3703c42`. The job receipt identifies the actual merge checkout `3cac16d35526678ced6c640d65433a72615360a5`, whose parents are main `6cde2554e638bd9cd9027eb991c2488b218580ee` and that PR head. The [run and artifact metadata](T41-HOSTED-REPLAY-01/hosted.json) identify artifact 17349846694. The ordinary CLI route did not deliver the ZIP. The GitHub connector supplied the [11,264-byte ZIP](T41-HOSTED-REPLAY-01/hosted-artifact.zip). Its SHA-256 agrees with the artifact API. The [independent archive check](T41-HOSTED-REPLAY-01/verify_hosted.py) compares six payloads byte for byte against the archived references and verifies the versions and identity-refusal receipt. [Archive verification record](T41-HOSTED-REPLAY-01/hosted-verification.json)

The job checks archived finite cases and the existing selected proof lemmas. It does not execute the retained binaries or rebuild the original compiler. General source extraction, compiler correspondence, native loaded state and external panic scope remain open. Under [ADR-082](../../../draft/adr/082-native-verification-ir-and-vcg.md) the independently checked facts keep their declared premises and subjects.

Run the [same entry](T41-HOSTED-REPLAY-01/replay.sh) from the repository root with CPython 3.12.14 and the exact Lean 4.36.0 executable. It writes the checked checkout, tool versions, matched receipts and named refusals to the selected output directory.

~~~sh
out=$(mktemp -d)
bash research/language-design/RT-01/T41-HOSTED-REPLAY-01/replay.sh "$LEAN" "$out"
python3 -B research/language-design/RT-01/T41-HOSTED-REPLAY-01/verify_hosted.py | \
  cmp research/language-design/RT-01/T41-HOSTED-REPLAY-01/hosted-verification.json -
~~~
