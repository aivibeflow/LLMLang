# RT-35 provider selection across contract edits and binding

- **Registry study ID:** `provider-selection-races`
- **Criterion:** `c2` · `RT-35-PROVIDER-REVISION-BINDING-01`
- **Research item:** RT-35 / PLAN §6.4
- **Status:** Completed for the controlled MCP schedules.
- **Outcome:** Supported within the tested workspace, snapshot and Linux build policies.
- **Decision status:** Existing [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) and [ADR-036](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md) decisions.
- **Baseline:** LLMLang `bd7f6cf381af991ed3a581e63bd2b18b12bad3f0`. Prepared Toolchain source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`.
- **Evidence type:** Executable and exhaustive reference over the active rows of one fixture.
- **Updated:** 2026-12-19
- **Normative boundary:** Research evidence for existing policies and open semantic discovery work.

## Problem and hypotheses

An author may choose a provider from a discovery response, then submit a binding edit after a second author changes its public contract or target rows. The original provider can still satisfy the revised contract while a new provider makes the target selection ambiguous. Checking the old candidate's contract in isolation would miss that change. This study runs the normal discovery, authoring, verification and native-build entry points on a prepared LLMLang server. It asks when a result remains valid for an explicitly retained snapshot and when current authoring must reject it.

The [preregistered protocol](PROVIDER-REVISION-BINDING-01/protocol.json) records the question, exact scope and falsifying outcomes. A stale edit succeeding, a blind choice between equal-priority rows, a published incompatible binding or a changed native result from the old snapshot would falsify the corresponding expectation.

## Completion criteria and evidence

The registry asks for interleavings of selection, contract edits and binding under the compared policies, with an exhaustive active-revision reference and recorded stale, ambiguous and incompatible outcomes.

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| revision · Interleave A's selection with B's contract and target edits. Retry against the old revision and against a fresh revision with an obsolete row expectation. | The old revision returns a diagnostic and the active table remains unchanged. A fresh revision also needs the correct expected row. | Old discovery and old authoring each returned `StaleRevision` with current revision 1. The later fresh-revision edit with a stale expected row returned `Conflict`. | [Machine receipt](PROVIDER-REVISION-BINDING-01/evidence.json). The checker reread the exact active table after each refusal. | Competing commits during multi-process publication and network failures were outside the schedule. |
| target · Resolve exact, equally specific and explicitly retained rows. | The resolver refuses to select between the overlapping partial rows. A compatible exact row wins. The retained snapshot preserves its original provider. | The ambiguous workspace query omitted the public match. A build of that published catalog reported both keys through `AmbiguousBinding`. Fresh exact selection and the original exact snapshot export returned 44 and 42 respectively. | [Exhaustive row sets and native outputs](PROVIDER-REVISION-BINDING-01/evidence.json). The checker ranks all authoritative fixture rows by explicit selector count and invokes both built C exports. | Assemble a policy suite for other targets and for future similarity-based discovery integrations. |
| contract · Check an exact provider selected by target whose provided guarantee fails the revised public contract. | Publication must fail and the diagnostic must refer to both exact contracts and the same candidate. | Draft discovery returned the exact candidate producing 41. Publication denied it with `VerificationFailed` and `provider-guarantee`. A corrected exact rebind was published with a new snapshot. | [Refinement refusal](PROVIDER-REVISION-BINDING-01/evidence.json). The exact implementation promises 41 while the public contract requires at least 42. The report includes both hashes and the confirmed source result. | Predicates with effects, errors, unknown evidence or external deployment policies require independent fixtures. |

## Prior art and alternatives

The [hard compatibility experiment](RT-35-HARD-COMPATIBILITY-AND-AMBIGUITY-2026-11-25.md) compares ambiguity and unavailable evidence across finite facets. The [SQLite index experiment](RT-35-PERSISTENT-INDEX-GENERATIONS-2026-11-25.md) checks complete generation keys for derived discovery and publication. The [native call fixture](RT-35-BOUND-NATIVE-CALL-2026-11-25.md) shows why a retained snapshot call should retain its exact implementation. The [response-gate model](RT-35-RESPONSE-AND-RESOLUTION-GATES-2026-11-25.md) studies automatic resolution with complete current evidence. The current experiment uses the live Toolchain's parameter discovery and target-binding policy with actual contract edits, checked publication and native output. The related semantic similarity model remains a research proposal.

| Selection policy | Observation or comparison |
| --- | --- |
| Current workspace and exact target priority | Two stale requests fail after the contract edit. Fresh exhaustive resolution finds a partial-row tie. A later exact row makes the target choice unique, with publication depending on contract refinement. |
| Retained immutable snapshot | The original public binding still points to its original implementation and contract. Rebuilding and invoking that old snapshot after the changes returns 42. |
| Candidate-only refresh | The former provider still exists and returns 42, satisfying the revised lower bound. The exhaustive table contains an equally specific provider returning 43. An existence-and-refinement test alone would wrongly allow automatic binding. This policy is checked against the observed table without enabling it in Toolchain. |

## Formal model and assumptions

The fixture contains one public zero-argument operation with integer output and five constant implementations. Each provider's own contract states its exact result. A target row is eligible if both wildcard-capable columns match the requested target. The reference enumerates every active row, counts explicit columns, and reports ambiguity when more than one row shares maximal specificity. It checks refinement separately by comparing the literal provider result with the active public lower bound. The requested target is `(x86_64, linux)`. The public operation is `provider_revision.get`.

```mermaid
sequenceDiagram
  participant A as Client A
  participant S as Local Toolchain
  participant B as Client B
  A->>S: Discover version 1 draft at revision 0
  S-->>A: Architecture-only provider returning 42
  B->>S: Tighten public bound, replace fallback, add OS row
  A->>S: Retry discovery and binding at revision 0
  S-->>A: StaleRevision for both
  A->>S: Resolve current version 2 target
  S-->>A: No discovery match, AmbiguousBinding on build
  B->>S: Draft exact target row with provider returning 41
  A->>S: Attempt publication against lower bound 42
  S-->>A: VerificationFailed
  A->>S: Rebind with current row expectation to provider returning 44
  S-->>A: Publish version 3, old snapshot still returns 42
```

Two independent HTTP sessions share one isolated daemon and catalog. The numbered requests fix the relative order of authoring and selection. The sequence exercises the externally visible revision boundary even when the server serializes operations.

## Experiments and method

- **Fixture:** [Runner and literal contracts](PROVIDER-REVISION-BINDING-01/check.py), [protocol](PROVIDER-REVISION-BINDING-01/protocol.json) and the archived Toolchain executable identified in the [receipt](PROVIDER-REVISION-BINDING-01/evidence.json).
- **Tool versions:** CPython 3.12.14, Rust 1.85.1, GCC 14.2.0, Boogie 3.5.5 and Z3 4.13.3 on Linux x86-64. Exact runtime-tool hashes and the prepared server hash are retained.
- **Expected output:** Exit 0. The retained and rebound versions return 42 and 44. The receipt preserves two stale revision refusals, one newer revision row conflict, one target ambiguity and one rejected incompatible publication.

The runner verifies the archived server identity and compares its source/build paths with the report baseline using Git. It uses the maintained MCP transport helpers and checks their exact bytes. A separate reference examines the server's raw SPG row table rather than using discovery output as its expected input. It matches exact implementation and contract hashes and checks the provider's literal body. The real `commit_workspace` path runs its existing verifier. An independent numeric comparison checks the reported source witness and the generated shared objects are loaded separately through their paths to invoke the public C symbol.

Run from the research checkout. Use `LLMLANG_SOURCE_CHECKOUT` containing the recorded maintained authoring paths and the exact server in `LLMLANG_SERVER_RESEARCH`. Set `BOOGIE`, `Z3`, `DOTNET_ROOT` and add the matching Rust 1.85.1 and .NET 8.0.419 installations to `PATH`. The pinned Z3 4.13.3 executable must be runnable directly.

```sh
study=research/semantic-representation/RT-35/PROVIDER-REVISION-BINDING-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    "$LLMLANG_SOURCE_CHECKOUT" "$LLMLANG_SERVER_RESEARCH" "$out" > "$out/raw-$seed.json"
done
python3 -B "$study/compare.py" "$out/raw-37.json" "$out/raw-91.json" > "$out/evidence.json"
jq -S 'del(.raw_run_variants)' "$out/evidence.json" > "$out/observed.json"
jq -S 'del(.raw_run_variants)' "$study/evidence.json" > "$out/archived.json"
cmp "$out/observed.json" "$out/archived.json"
```

## Results and evidence classification

| Claim ID | Result | Evidence class and scope | Falsifier |
| --- | --- | --- | --- |
| PR-01 | Current revision check and row-level optimistic expectation both block their corresponding obsolete requests. | Observation from two stale revision requests and one fresh-revision row conflict. [Machine receipt](PROVIDER-REVISION-BINDING-01/evidence.json) | Any accepted stale write or altered active table after refusal. |
| PR-02 | Two individually compatible equally specific partial rows produce ambiguity. An exact compatible provider can resolve it. | Observation compared with an exhaustive row reference on the finite fixture. [Ranked active tables](PROVIDER-REVISION-BINDING-01/evidence.json) | Omission of a compatible tied row by the reference or a native build selecting a partial provider. |
| PR-03 | A provisional exact selection can appear in draft discovery before verification refuses it. | Observation from opening, authoring and trying to publish version 3 with the result of 41. [Exact witness](PROVIDER-REVISION-BINDING-01/evidence.json) | Published binding despite observed refinement failure, or successful fallback without a new binding. |
| PR-04 | Pinned version 1 and corrected version 3 have different provider and contract identities and distinct native observations. | Executable Linux x86-64 shared-library calls. [Exact ELF hashes and outputs](PROVIDER-REVISION-BINDING-01/evidence.json) | A fresh build of the old snapshot changes output or a fresh build of the new snapshot preserves the old value. |

Version 2 contains three target rows. Both partial rows satisfy the new contract and outrank the universal fallback, so publishing the catalog and building a consumer for a particular target have distinct outcomes. Publication checked the existing refinement obligations and succeeded. Linux x86-64 native build rejected the unresolved tie. In the version 3 draft, architecture and OS exactly match the selected candidate that returns 41. Parameter discovery reports its identity under the public contract's hash. It supplies no evidence that this authoring state can publish. The failed publication records the exact provided/public pair and leaves the workspace open. A rebind with the current expected row selects the result of 44 and succeeds.

### Negative results, rejected options and UNKNOWN

The first pilot used the exact-layout edition for wildcard providers. The server required a target-specific source implementation for that edition. The completed runs use the supported callable-effects edition `2.5.8.1.1`. The native C symbol follows the required `llmlang_c_` naming convention. Removing current-revision or expected-row controls was unnecessary to reproduce the observed diagnostics. The candidate-only choice is a counterfactual against the recorded exhaustive current table.

## Limitations and threats to validity

This study uses one local daemon, two clients, one ordinary scalar contract change and one exercised native build target. It does not stress simultaneous writes, distributed publication, continuously changing provider indexes, revocation, rich predicates or uncontrolled scheduling. It uses exact parameter discovery, so ranking by embedding and a production automatic semantic binder remain open. The observed external verifier diagnostic is paired with a finite arithmetic oracle. This does not qualify the verifier for arbitrary obligations.

## Decision boundary and recommendation

Treat private or public draft discovery as advisory. A retained caller can keep its old implementation within that exact snapshot. A new binding needs an active revision check, exhaustive applicable target resolution and exact contract refinement. The result supports those conditions for the observed entry points. A reproduced stale acceptance, selection from a tie or publication despite the checked incompatible result would reverse that conclusion.

## Draft impact and traceability

The experiment follows [PLAN §6.4](../../../PLAN.md#64-implementation-discovery-selection-and-optimization) and [the registry's provider-selection-races criterion](../../research-management/registry/stage-6.json). It uses the exact-identity and target-specificity boundaries in ADR-020 and ADR-036. The verified behavior remains one bounded case of those rules. No language or resolver policy decision is requested.

## Reproduction and quality-gate review

The [seed 37](PROVIDER-REVISION-BINDING-01/raw-37.json) and [seed 91](PROVIDER-REVISION-BINDING-01/raw-91.json) receipts retain the exact publication identities. The three snapshot IDs vary across the independent runs. Each native result binds to the correct exact version within its own run. Provider, contract and output identities, diagnostics and both native ELF digests agree across runs. Both generated shared libraries contain 3,550,608 bytes. The replay enforces a 12 MiB bound at the retained catalog/build checkpoint. It does not measure transient disk allocation.

Q1 pass for preregistered scope and pinned implementation paths. Q2 pass for replayable contract and revision edits. Q3 pass for separating draft suggestions, external proof disposition, exhaustive reference and native calls. Q4 pass for stale revisions, outdated row expectations, tie and refinement controls. Q5 pass for the stated Toolchain policies and retained scope limits. Hosted diagram rendering and separate human review remain pending.
