# T06 sealed provider replacement with frozen callers

- **Registry study** `sealed-assignment-calibration/c2,c3`
- **Experiment** `T06-SEALED-NATIVE-PREFLIGHT-01`
- **Status** Organizer-side native preflight completed for the stated T06 cohort
- **Outcome** Supported within scope
- **Evidence type** Exact provider conformance, published caller identities, bounded native replays and independent policy audit
- **Baseline** `0bbb18f085bb698f70aa097c48a192b5d7f0ee54`
- **Updated** 2026-12-20
- **Decision status** No architecture decision requested

## Research question and prior evidence

When two existing clients are frozen, can the ordinary Toolchain distinguish a provider that verifies its own public contract from a provider that is usable by those clients and is the exact implementation they select? Can it demonstrate a real cold native activation without rewriting calls when the new version preserves exact identities? These questions matter for [T06](../../../agent-test-tasks/examples/T06-replace-the-pricing-provider.md), which requires both clients to keep their preexisting bodies and promises.

The [public T05–T06 study](RT-01-T05-T06-PROVIDER-REPLAY.md) collected 1,280,180 native calls. Its qualified-name path failed on the integer contracts, and its positive alternative-body replacement explicitly rewrote exact callee and contract pins. That public evidence remains unchanged. The current preflight uses the five [T06 variant axes](../../../agent-test-tasks/VARIANTS.md) in two client graphs, with private coordinates outside the entire published quote and receipt/provider domains. The [preregistered protocol](T06-SEALED-NATIVE-PREFLIGHT-01/protocol.json) and [body templates](T06-SEALED-NATIVE-PREFLIGHT-01/bodies.json) were frozen at `63f992b3`. A silently substituted implementation, wrong application of conformance evidence, incompatibility accepted by commit, or a claimed frozen positive with changed source would falsify the intended checks.

## Separate observations

The baseline consists of pricing, checkout and a receipt consumer. In one layout both clients call pricing directly. In the other checkout calls pricing, a relay calls pricing, and receipt calls the frozen relay. The runner publishes each baseline, reimports the exact packages into a new catalog and cold-builds its native entries.

Every candidate v2 provider is checked against its own exact declared scope, then published independently of consumer testing. Each direct dependent tries a version-only edit with unchanged source. A separate diagnostic workspace deliberately rebinds the implementation and contract operands for v2 and verifies against the original caller's contract. For an indirect receipt the immediate applicability question is observed at the relay, and the untouched consumer remains bound to its previously admitted graph. The diagnostic workspace is never activated merely because a modified body verifies.

Two same-identity positives use a separate provider v3 whose exact implementation, contract and export identifiers match v1 while the selected package version and snapshot differ. In the relay profile the runner first updates the relay's selected pricing dependency, then updates receipt to the selected relay version. It checks unchanged canonical body bytes, exact original caller contract IDs, matching edges, and correct updated dependency versions. A cold native replay compares the resulting graph to its exact baseline outputs.

```mermaid
flowchart LR
    A["Original provider and two frozen clients"] --> B["Verify v2 against its own contract"]
    B --> C["Dependency-only edit on frozen caller"]
    B --> D["Rebind on a separate diagnostic workspace"]
    C --> E["Reject a distinct exact identity"]
    D --> F["Observe applicability without activating a rewritten caller"]
    A --> G["Publish v3 with unchanged exact provider identity"]
    G --> H["Activate with unchanged source and contracts, then cold-build"]
```

The four incompatible variants deliberately change a precondition, weaken a result guarantee, introduce a named error or shift the admitted successful result. The source-level error control uses the checked arithmetic label `DivisionByZero`. The audit keeps admitted error behavior separate from C ABI observations. It does not call a provider's declared error coordinate through the scalar ABI.

## Results

| Observable | Aggregate result |
| --- | ---: |
| v2 providers that verify their own exact declarations | 10 of 10 |
| Frozen dependent edits to a distinct provider identity refused before mutation | 20 of 20 |
| Fresh diagnostic rebinds, checked against unchanged public caller contracts | 4 VERIFIED, 12 REJECTED, 4 UNKNOWN |
| Incompatible diagnostic commits refused | 16 of 16 |
| Rebuilt reference, candidate-provider, and metadata-only positive native calls | 1,100 / 356 / 234 |
| Verified same-identity activations with unchanged bodies and contracts | 2 graphs, 5 client or relay activations |
| Named-error providers built / actual error inputs kept outside the scalar ABI | 2 / 2 |

The stronger precondition, named error and changed successful-result relation each caused four source-confirmed rejections across the two layouts. The two error providers built and ran on their successful coordinates. The corresponding rejected caller proofs confirmed the named `DivisionByZero` outcomes independently of the scalar native return path. The weakened guarantee produced four inconclusive results whose proposed counterexamples did not reproduce on the provider's actual body. That is evidence of an insufficient modular guarantee and strict refusal, without treating UNKNOWN as a source failure.

The two equivalent-body candidates have the same guarantee as the original provider but a distinct implementation identity. A successful diagnostic verifies the source after explicit rebind, which demonstrates applicability. The dependency-only attempt still refuses. The metadata-only v3 control preserves what the frozen call actually names and can therefore complete a genuine unchanged-source activation. This does not establish the qualified-name path for changing to another implementation, nor an atomic multi-package cutover.

| Criterion | Bounded result | Remaining |
| --- | --- | --- |
| c2 · Calibrate each assignment on disjoint development cases and prepare 10–20 sealed variants per task outside participant workspaces. | Prior public evidence retained. Ten distinct organizer case records with no public quote or provider/receipt coordinate overlap. | Durable restricted custody and independent reviewer approval before any confirmation release, plus remaining assignments. |
| c3 · Review each starter and independently exercise reference solutions and negative controls before admitting the sealed variants. | Independently audited baseline and compatible activation rebuilds, separate provider-slot conformance and diagnostic refusions, and unchanged-source checks through a relay. | No participant workspace admission. Distinct-identity and atomic activation remain separate Toolchain capability questions. |

## Custody and reproducibility

The [public receipt](T06-SEALED-NATIVE-PREFLIGHT-01/private-commitments.json) contains only opaque case IDs, salted commitments and coverage. The [sanitized organizer audit](T06-SEALED-NATIVE-PREFLIGHT-01/organizer-audit.json) contains aggregate quantities and verdict classes. Case manifests, native observations and commitment openings were confined to an organizer-owned mode-`0700` temporary directory outside repository and participant trees. The manifest had mode `0600`. That custody may expire with the executor and is not a durable restricted archive. No participant used the organizer account.

The [runner](T06-SEALED-NATIVE-PREFLIGHT-01/check.py) uses the maintained server built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`, CPython 3.12.14, and the maintained Linux x86-64 verifier and linker environment. Compared server and library inputs match the baseline except for the server README. The [public ancestry audit](T06-SEALED-NATIVE-PREFLIGHT-01/audit.py) can be rerun without case openings.

```sh
study=research/language-design/RT-01/T06-SEALED-NATIVE-PREFLIGHT-01
python3 -B "$study/audit.py"
```

An authorized custodian with the openings can run the same native checker and audit with `--private-root`, keeping `TMPDIR` and logs in that restricted directory. The independent audit uses repeated addition for checkout gross and basic pricing arithmetic to reproduce native result digests while checking selected identifiers and the limited error ABI claims. Diagram source was inspected against the described route. Hosted rendering was not tested. The categorical observations do not require a chart and supply no participant, timing, cost, or cross-language results.
