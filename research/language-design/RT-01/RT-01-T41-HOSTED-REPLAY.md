# RT-01 T41 — Independent hosted replay of archived proof inputs

- **Registry study** `optimization-preservation/c2`
- **Experiment** `T41-HOSTED-REPLAY-01`
- **Baseline** `7e6b6ab99bede36c710ffb13c01a624be11db7b1`
- **Evidence** Local reproduction and a successful independent hosted research job with checked archive bytes.
- **Decision status** Exploratory

The [archived native sum replay](RT-01-T41-BINARY-ARITHMETIC-PATHS.md) checks the actual linked O3 bytes against the source-prefix oracle, earlier loaded traces and separate Lean arithmetic and instruction-decoding facts. Running the same checks in an independent checkout tests whether those results depend on unrecorded local preparation. This follow-up makes the bounded reproduction runnable in hosted CI. The [protocol](T41-HOSTED-REPLAY-01/protocol.json) records its inputs, controls and acceptance criteria. Its earlier local ID `4227f480` is unavailable in the published history. The protocol and workflow first appear together at `023b7f5d`, so the order of the initial protocol freeze and local work remains unverified.

The [research workflow](../../../.github/workflows/rt01-t41-exact-replay.yml) checks both replay seeds against the exact archived evidence, three export projections, generated Lean input and recorded axiom lists. It uses read-only contents access and exact third-party action commits. The selected Lean release archive and executable are both pinned by byte digest. The original workflow fetched the full history. Current runs check the [archived input manifest](T41-BINARY-ARITHMETIC-PATHS-01/evidence.json) by digest and can use a depth-one checkout. The update selector skips unrelated pushes when both revisions are available and otherwise runs the comparison. Only a new qualifying replay for the same PR cancels a previous proof job. Existing required CI workflows retain their responsibilities.

~~~mermaid
flowchart LR
    G["Independent checkout with digest-bound inputs"] --> C["Rebuild byte and source correspondence receipt"]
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

For an independent metadata check, the [API projection](T41-HOSTED-REPLAY-01/associations.json) retains selected fields from the [run](https://api.github.com/repos/aivibeflow/LLMLang/actions/runs/50586057803), [job](https://api.github.com/repos/aivibeflow/LLMLang/actions/jobs/156089461483), [artifact](https://api.github.com/repos/aivibeflow/LLMLang/actions/artifacts/17349846694) and [merge commit](https://api.github.com/repos/aivibeflow/LLMLang/git/commits/3cac16d35526678ced6c640d65433a72615360a5) endpoints. Its pinned digest protects the comparison with the original metadata. The verifier checks the workflow, repository, PR, attempt, job, successful proof and upload steps, artifact identity and recorded merge parents. Trust in the GitHub API remains an assumption. This independent projection establishes consistency with the recorded run and does not attest the runner itself.

The job checks archived finite cases and the existing selected proof lemmas. It does not execute the retained binaries or rebuild the original compiler. General source extraction, compiler correspondence, native loaded state and external panic scope remain open. Under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) the independently checked facts keep their declared premises and subjects.

The [current comparison](T41-HOSTED-REPLAY-01/verify_hosted.py) verifies the original ZIP and all six historical files. For a fresh replay it requires the reviewed reader digest and permits only that reader hash and its dependent capture hash to differ from the historical receipts. The [offline controls](../../../tools/test_research_hosted.py) reject a changed input, an unrelated checkout, a changed API projection, a missing or skipped proof step and mismatched job, workflow or artifact identities.

Run the [same entry](T41-HOSTED-REPLAY-01/replay.sh) from the repository root with CPython 3.12.14 and the exact Lean 4.36.0 executable. It writes the checked checkout, tool versions, matched receipts and named refusals to the selected output directory.

~~~sh
out=$(mktemp -d)
bash research/language-design/RT-01/T41-HOSTED-REPLAY-01/replay.sh "$LEAN" "$out"
python3 -B research/language-design/RT-01/T41-HOSTED-REPLAY-01/verify_hosted.py | \
  cmp research/language-design/RT-01/T41-HOSTED-REPLAY-01/hosted-verification.json -
~~~
