# T03 sealed native preflight for exact private helper calls

- **Registry study** `sealed-assignment-calibration/c2,c3`
- **Experiment** `T03-SEALED-NATIVE-PREFLIGHT-01`
- **Status** Organizer-side native preflight completed for ten T03 cases
- **Outcome** Supported within scope
- **Evidence type** Ordinary verified, published and compiled LLMLang with independent output and exact-call checks
- **Baseline** `ee8451e2919dfa917ed6f3fb5e605456544cc9e3`
- **Updated** 2026-12-20
- **Decision status** No architecture decision requested

## Question and comparison

Can the ordinary Toolchain verify and publish the two [T03](../../../agent-test-tasks/examples/T03-extract-the-pricing-rule.md) starter routes and detect the omission of each private-helper policy change? Does the admitted public quote actually name the required helper and contract, and does its stored source pass computed gross and, for the quantity variant, the unchanged quantity? A quote may return the right amount on a bounded domain while omitting the helper or calling it with an otherwise indistinguishable argument.

The [T03 development calibration](RT-01-T03-DEVELOPMENT-STARTER.md) used public modeled starter variants and archived exact production ancestor bindings. Its instrumented C fixture separated public pricing values from helper admission and included equal-price structural controls. The present preflight uses the [same five published axes and starter conditions](../../../agent-test-tasks/VARIANTS.md) on an independent ten-case sealed preparation. It preserves the public measurements without rerunning them or consulting the organizer answer key. The [protocol](T03-SEALED-NATIVE-PREFLIGHT-01/protocol.json) and [body templates](T03-SEALED-NATIVE-PREFLIGHT-01/bodies.json) were preregistered at `5757a69f`. The falsifiers cover published-domain overlap, native disagreement, vacuous controls, inexact bindings or caller expressions, and admission of the wrong operand.

## Ordinary Toolchain route

The runner verifies and publishes either a gross-only quote or a quote with the prior verified helper, then opens that exact snapshot in a separate workspace. It adds the variant helper and a localized omission and publishes a new exact quote binding with two test probes. The probes call the relevant private helper under its own exact contract to test gross values beyond public quote projections. Only the quotes and test probes have exported native interfaces. The prior closed snapshot is checked after publication.

Each of the two quotes and two probes has a single resolved call. The verifier report and SPG agree on caller implementation, helper implementation, and required contract. The independent reader checks the stored caller expression against the exact expected call and the intended gross and quantity arguments. Ordinary native output checks separately exercise both quotes on the complete declared rectangle and both helpers across their admitted domains via probes. For a domain-narrow omission the prior probe is left uncalled where its exact precondition excludes the input.

```mermaid
flowchart LR
    A["Publish and reopen exact starter"] --> B["Verify and publish reference and omission"]
    B --> C["Confirm selected quote and exact private helper edges"]
    B --> D["Run ordinary native quote and direct-helper probes"]
    C --> E["Check operand source separately from result coverage"]
    D --> E
    E --> F["Keep raw evidence and openings under organizer custody"]
```

The evaluator compares native results against arbitrary-precision scalar arithmetic and exact domain checks. The separate restricted audit reconstructs each discrepancy digest using repeated addition for gross and a direct rebate decision. It parses observed call source to check identities and operand order independently. Native output and static operand correspondence supply separate evidence. Runtime argument tracing is outside scope.

## Observations

| Organizer-only observation | Result |
| --- | ---: |
| Cells with an exact verified and published native reference and omission | 10 of 10 |
| Exact caller, helper and required-contract edges across quote and probe exports | 40 of 40 |
| Policy omissions visible through ordinary quote outputs | 8 of 10 |
| Domain extensions visible only through direct helper admission | 2 of 10 |
| Separate wrong-operand control | 1 verification refusal and 1 commit refusal |
| Salted case commitments checked against retained openings | 10 of 10 |

The separate negative workspace retains the valid helper and public quote contract but substitutes unit price for gross at the private call. Ordinary verification rejects that `callee-precondition`, and `commit_workspace` returns `VerificationFailed`. None of the private quote coordinates overlap the full public base or development quote rectangle. Neither helper's audited direct gross domain overlaps the earlier public helper inputs, including the extended development slice through 45,000. The table gives the categorical results without a chart.

| Criterion | Bounded result | Remaining |
| --- | --- | --- |
| c2 · Calibrate each assignment on disjoint development cases and prepare 10–20 sealed variants per task outside participant workspaces. | Ten T03 public cells retained and ten disjoint organizer case records with exact opaque commitments. | Durable restricted custody and separate review for any confirmation release, plus work on the remaining assignments. |
| c3 · Review each starter and independently exercise reference solutions and negative controls before admitting the sealed variants. | Native starters, authoritative call identities, operands in stored source, reference and omissions were checked, with a separate ordinary commit refusal for a wrong argument. | Separate reviewer sign-off and participant workspace release are still open. |

## Custody and reproduction

The [public receipt](T03-SEALED-NATIVE-PREFLIGHT-01/private-commitments.json) contains opaque case IDs, salted SHA-256 commitments and aggregate coverage. The [organizer audit](T03-SEALED-NATIVE-PREFLIGHT-01/organizer-audit.json) reports opening checks and covered scopes using aggregate counts. Case records, salts, compiled observations, native scratch and diagnostics remained in a mode-`0700` organizer directory outside the repository and participant trees. The manifest is mode `0600`. Custody is ephemeral and can disappear when the executor expires. Filesystem modes isolate users, and no participant operated under the organizer's account. The commitments can verify retained openings. No signatures or durable restricted archive were produced.

The [native runner](T03-SEALED-NATIVE-PREFLIGHT-01/check.py) used the prepared server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`, the maintained Linux x86-64 verifier and linker environment, and CPython 3.12.14. Compared server and library inputs match the baseline except for the server README. The [independent audit](T03-SEALED-NATIVE-PREFLIGHT-01/audit.py) supports a public mode to inspect the archived development roster and a restricted mode to open commitments and independently check the policy and exact bindings.

```sh
study=research/language-design/RT-01/T03-SEALED-NATIVE-PREFLIGHT-01
python3 -B "$study/audit.py"
```

For restricted reproduction, a custodian with the retained openings invokes `check.py` against the pinned server and passes `--private-root` to both programs from an authorized organizer process with `TMPDIR` inside the restricted directory. The diagram source was inspected against the executed call sequence. Hosted rendering was unverified. No live participant, model performance, cost, or cross-language finding follows from this preflight.
