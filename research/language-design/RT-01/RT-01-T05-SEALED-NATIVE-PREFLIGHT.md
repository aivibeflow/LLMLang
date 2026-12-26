# T05 sealed native preflight for exact provider changes and two clients

- **Registry study** `sealed-assignment-calibration/c2,c3`
- **Experiment** `T05-SEALED-NATIVE-PREFLIGHT-01`
- **Status** Organizer-side preflight completed for the stated T05 cohort
- **Outcome** Supported within scope
- **Evidence type** Published provider revisions, two admitted callers, cold native build and independent binding and result checks
- **Baseline** `0bbb18f085bb698f70aa097c48a192b5d7f0ee54`
- **Updated** 2026-12-20
- **Decision status** No architecture decision requested

## Question and prior scope

Can two compatible native clients independently adopt a changed exact published pricing contract, and does a sealed evaluator distinguish that path from stale provider pins, a missing dependency and a value-equivalent local copy? This matters to [T05](../../../agent-test-tasks/examples/T05-shared-pricing-package.md) because a correct quote amount alone does not establish that checkout moved its policy to the shared package.

The [public T05–T06 replay](RT-01-T05-T06-PROVIDER-REPLAY.md) already measured 1,280,180 public native calls across compatible and incompatible explicit-address graphs. It also documented the qualified-name integer-call limit and kept two-package atomic activation open. Its data are unchanged. This experiment uses the five [public T05 variation axes](../../../agent-test-tasks/VARIANTS.md), with sealed quote and direct gross coordinates outside the full public bounds. It uses explicit implementation and required-contract references through a declared package dependency. The [protocol](T05-SEALED-NATIVE-PREFLIGHT-01/protocol.json) and [exact source templates](T05-SEALED-NATIVE-PREFLIGHT-01/bodies.json) were frozen at `3bf2d46f`. A case would be falsified by accepting stale references or missing providers, losing the required call edge, disagreeing with independent native outcomes, or overlapping public coordinates.

## Exact provider and client routes

Each private cell publishes two different contract and implementation IDs under successive versions of the same pricing package. The revised provider extends its gross domain, changes its result form to Bool, publishes an explicit packed winner tag, changes member eligibility, or updates the cap. These are independent case dimensions. The Bool variant returns a typed decision over two exact monetary outcomes, which both clients decode explicitly. The packed tag variant keeps the scalar ABI and lets receipt retain the tagged result while checkout extracts the monetary amount. Both forms and domains are stated in the organizer record.

The client packages are checkout and a direct receipt consumer. The fresh starter introduces the first pricing dependency. The duplicate-policy starter first publishes each client as a standalone quote or receipt, then opens its exact snapshot. Migration replaces the selected exported body, removes the obsolete local function row, and selects pricing revision 2. Each final package has one local function. The oracle independently checks its selected function, exact external target, required contract, and direct package version. The provider and consumer proof clauses explicitly characterize each admitted result over the bounded inputs.

```mermaid
flowchart LR
    A["Pricing versions with distinct exact contracts"] --> B["Publish two compatible clients"]
    P["Fresh or duplicated-policy starter"] --> B
    B --> C["Refuse stale pins and import without pricing"]
    B --> D["Cold import exact graph and run native entries"]
    E["Independent arithmetic and ABI observations"] --> D
    B --> F["Value-equivalent local shadow lacks the required edge"]
```

The cold rebuild uses a new catalog per cell, importing the revised checkout and receipt only after observing pre-provider refusals and installing their exact dependency. Both provider versions and both changed clients run through the actual native C ABI. The evaluator constructs the bounded offered amount independently of the provider's executed division and branch expressions. A second audit recomputes native result digests directly with integer quotient, decoded forms, and repeated addition for checkout gross. It also parses call source and checks each exact edge against the published provider and its contract.

## Observations

| Organizer-side observation | Result |
| --- | ---: |
| Sealed two-client graphs verified, published, imported, and natively checked | 10 of 10 |
| Compatible external client call edges and exact contract identities | 20 of 20 |
| Absent revised dependency in empty catalog | 20 `MissingDependency` refusals |
| Stale v1 reference with v2 selected | 20 `ValidationFailed` refusals |
| Native Bool provider cells | 2 |
| Cold native calls across both provider versions, both clients, and the shadow | 1,646 |
| Equal-value local shadow controls | 1 |
| Organizer commitments opened and checked | 10 of 10 |

Both native provider versions agreed with their exact independent reference on the admitted domains. Both updated clients matched their respective expected outcomes. The shadow checkout deliberately lacks a pricing dependency and was verified, published, rebuilt, and run on the same input grid as the admitted checkout. All native values agree, while the exact dependency and external call requirements both fail. The change demonstrates why a value-only check would accept an incomplete migration. The public ancestry and supplemental organizer counts have separate denominators.

| Criterion | Bounded result | Remaining |
| --- | --- | --- |
| c2 · Calibrate each assignment on disjoint development cases and prepare 10–20 sealed variants per task outside participant workspaces. | Prior public T05–T06 data preserved. Ten prepared organizer cases have no quote or provider/receipt input overlap with the public calibration. | Confirm durable restricted custody and organizer review for a confirmation release, plus other assignments. |
| c3 · Review each starter and independently exercise reference solutions and negative controls before admitting the sealed variants. | Independent arithmetic and explicit call/dependency checks reconcile ten exact native graphs and the specified negative controls. | Separate reviewer sign-off and participant workspace release remain open. |

## Custody and reproduction

The [public receipt](T05-SEALED-NATIVE-PREFLIGHT-01/private-commitments.json) preserves opaque random IDs and salted SHA-256 commitments only. The [organizer audit](T05-SEALED-NATIVE-PREFLIGHT-01/organizer-audit.json) retains sanitized aggregate observations. Case records, salts, source, native scratch and diagnostics remained in a mode-`0700` ephemeral organizer directory outside Git and participant workspaces. The manifest was mode `0600`. This custody can expire with the executor and does not provide a durable restricted archive. No participant used the organizer account. Opening the commitments requires separately authorized access to the retained records and salts.

The [runner](T05-SEALED-NATIVE-PREFLIGHT-01/check.py) used the maintained server built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`, the declared Linux x86-64 C ABI and CPython 3.12.14. Compared server and library build files match the baseline except for the server README. The initial harness used body syntax for Boolean contract literals and contract syntax for body conjunction. After syntax correction the short-circuit member-rule source was parsed, but its exact verification returned `UNSUPPORTED`. The completed replay uses semantically identical nested guards with the same frozen policy and exact postconditions. The separate source-form control replays the short-circuit version with the identical exact contract, confirms `UNSUPPORTED`, and confirms `VerificationFailed` at commit. The [audit](T05-SEALED-NATIVE-PREFLIGHT-01/audit.py) can separately verify the public ancestry without opening the sealed cases.

```sh
study=research/language-design/RT-01/T05-SEALED-NATIVE-PREFLIGHT-01
python3 -B "$study/audit.py"
```

For restricted reproduction, run the pinned native runner and auditor with `--private-root` using the authorized custodian's private input directory, with `TMPDIR` and diagnostics under the same boundary. The additional `--short-circuit-control` runner flag reproduces the separately refused alternate source form. The diagram was reviewed against the runner route. Hosted rendering was not evaluated. The exact bounded results are categorical. There are no participant, timing, trial cost, or cross-language claims.
