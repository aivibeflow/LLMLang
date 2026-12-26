# RT-04: static managed publication and typed provider compatibility

- **Criterion:** `type-provider-composition/c2` remains **open**.
- **Experiment:** `MANAGED-COMPATIBILITY-BOUNDARY-01`.
- **Integration baseline:** `3057e584ee90167d2aa3ad9b9bd0ea0306dc16b8`, which contains the earlier `e963c29017154c23a1f2b66e566d5404dc58b615` matrix.
- **Prospective [protocol](protocol.json):** `d485eeb65b2f9b31a7a3adaaf8da9fabcaa2c18e`; [runner](run.py) `5c65265c7724fcbb97fbd577138d9f1184956db4`. [Proof-subject amendment](scope-amendment.json) `9c3f2d31497cd04c8f07d2665667a53ad267c740` precedes the two qualifying repeats.
- **Decision:** Scoped ordinary observations and cross-evidence blocker only; no production semantics or registry change.

## Question and existing evidence

The [criterion](../../../research-management/registry/stage-5.json) requires comparison of an owned record with an explicit receiver and invariant across representations and provider changes. The question here is narrower: **can the very same typed managed receiver be authored in the mode that gives the closed managed transaction a static proof?**

- [Owned receiver r3](../RT-04-OWNED-RECEIVER-PROVIDERS.md), [static layouts r7](../RT-04-STATIC-OWNED-PROVIDERS.md), [exact receiver r8](../RT-04-EXACT-OWNED-RECEIVER.md), and [static rebinding r10](../RT-04-OWNED-PROVIDER-REBIND.md) separate retained exact provider pins, verified borrowed proofs and native nominal or move checks from the missing verified direct ownership transfer. The integrated [e963c290 matrix r11](../OWNED-HANDOFF-CONTRACT-MATRIX-01/findings.md) already isolates source/destination contract attachment and matched valid versus invalid nullary constructors. None is repeated here.
- [Runtime managed handoff r5](../RT-04-MANAGED-RECEIVER-HANDOFF.md), [nominal re-admission r6](../RT-04-NOMINAL-MANAGED-HANDOFF.md), and [prepare-and-retain r9](../RT-04-MANAGED-PREPARE-RETAIN.md) cover the opaque runtime owner, same-descriptor forwarding and distinct caller-side admissions. They are not the closed static publication proof used here. Their native ownership observations are not claimed for the new fixture.
- No admissible combined proof-bearing typed provider path was found on the inspected maintained surface. This follow-up tests the compatibility split directly rather than retrying the previously refused direct by-value or crossed nominal cases.

## Matched experiment

The backing record is copyable in both modes; its opaque managed handle carries ownership. The compact layout stores `left`, then `right`. The padded layout stores a marker, credit, then debit and reverses the declaration order of the mapped roles. Within each layout the exact record and Account pins, role mappings, invariant (total = 13) and transition (destination does not decrease) are fixed. Only the domain compatibility value is changed. The ordinary closed probes start from `(8,5)`; each new public provider preserves the interface and performs the exact replacement binding: v1 writes `(7,6)`, v2 writes `(6,7)`. In v3 the in-scope negative writes `(6,6)`. That preserves the transition but fails the total invariant.

```mermaid
flowchart LR
    A["Same backing record, role map and domain predicate"] --> S["Static compatibility"]
    A --> R["Runtime compatibility"]
    S --> V["Closed local v1/v2 proof and native Bool"]
    S --> X["Typed shared read and owned forward refused"]
    R --> B["Closed local v1/v2 true, invalid edit false"]
    R --> T["Matching typed shared/owned declarations publish"]
    V --> N["Invalid static v3 publication fails"]
    T -. not a static handoff proof .-> N
```

The [initial compact receipt](raw/initial-scope-diagnostic.json.gz) reached native v1 and ordinary v2 proof. It falsified the runner's prediction that a whole-workspace v2 verify would report only the active subject: the retained v1 proof rows still appear beside the replacement's rows. The published amendment requires a strict subject partition. Both complete repeats use the original fixtures, including the same expected old public implementations on rebind. The independent audit was later corrected to require the exact extra marker in padded witnesses, not discard it.

## Observations

Both repeats contain 21 retained structured Toolchain frames **per layout**, in addition to graph record reads. The [seed 37](raw/seed37.json.gz) and [seed 91](raw/seed91.json.gz) receipts carry exact inputs, structured Toolchain responses, implementation/snapshot IDs and the native artifact digest; disposable paths are represented relative to an isolated placeholder. The [independent audit](audit.py) reconstructs exact numeric predicates, the scoped old/new proof subjects, mode substitution and the unchanged revision. It also refuses a changed proof subject, a changed padded marker and a forged revision change. [Audit output](raw/audit.json)

| Observation | Compact and padded, each repeat | Boundary |
|---|---|---|
| Static typed shared read and typed owned forwarding | Both ordinary authoring attempts refused: `managed reads require runtime domain compatibility`. The full workspace inspection was unchanged after each. | Neither static typed candidate became an executable or ownership result. |
| Same typed declarations with runtime descriptor | Both authored and published, retaining their exact implementation identities across versions. Their bodies match the refused static requests; the substituted domain descriptor is the discriminator. | The fresh native harness did not execute these typed providers. Previously measured runtime transfer belongs to r5/r9, not to the new control. |
| Matched closed static v1/v2 | Both verify and publish. One invariant-at-admission proof and two at-publication proofs per current implementation; whole-workspace v2 additionally reports the retained v1's three rows. | No extra proof rows for runtime probe, read or forwarder. The managed proof rows are not inferred general callable effects. |
| Native control | All four O0 executable builds per repeat exit 0 after checking both allowed local transactions are true and the wrong runtime edit is false. The artifact build status is `unchecked`, separate from source proof. | Only the Boolean results are observed natively; no native balance, cleanup, or native nominal transfer claim. Import is checked in the disposable catalog, not presented as a cold cross-process measurement. |
| Static invalid v3 | Ordinary commit returns `VerificationFailed`; publication witness changes total 13 to 12, with padded marker unchanged at 29. All prior v2 files compare byte-identical. | The witness is a static proof failure, not execution of a refused function. |

The compatible static closed route thus verifies an invariant and a state transition, but the same domain cannot be carried across a typed read/forwarding provider in this edition. The runtime branch has exactly such typed boundary operations and a dynamic check, not this static proof. Neither a Boolean closed transaction nor a runtime same-descriptor forwarder establishes a **verified** transfer into a new nominal state.

## Why neither layout nor cleanup results close c2

The [pinned source receipt](raw/source-boundary.json) independently anchors the relevant guards at the integration commit. The entire `draft` tree is byte-identical to main `153976c60f209f761da543f3a8b7e3e3760287f9`, so the prepared ordinary binary is compatible with this exact experimental baseline. The legacy managed provider check in [native_region.rs](https://github.com/aivibeflow/LLMLang/blob/3057e584ee90167d2aa3ad9b9bd0ea0306dc16b8/draft/src/server/native_region.rs#L498) first requires a runtime domain. Its backing carrier check requires copyable records without attached state contracts; the domain invariant is separate. The [signature rule](https://github.com/aivibeflow/LLMLang/blob/3057e584ee90167d2aa3ad9b9bd0ea0306dc16b8/draft/src/library/signature.rs#L633) further requires an identical exact owned descriptor for a managed result. These are separate restrictions. The r11 direct structural path instead depends on [the ordinary structure extractor](https://github.com/aivibeflow/LLMLang/blob/3057e584ee90167d2aa3ad9b9bd0ea0306dc16b8/draft/src/server/state_verification.rs#L260), not either compatibility choice.

There are narrow native cleanup proof routes; they are **not** absent. The ordinary [planner's cleanup condition](https://github.com/aivibeflow/LLMLang/blob/3057e584ee90167d2aa3ad9b9bd0ea0306dc16b8/draft/src/server/lib.rs#L1805) still produces a separate cleanup requirement when an attached structure state check is present. An [emitted cleanup proof row](https://github.com/aivibeflow/LLMLang/blob/3057e584ee90167d2aa3ad9b9bd0ea0306dc16b8/draft/src/server/native/cleanup_verification.rs#L132) can remove only matching cleanup refusals; the specialized [provider proof filter](https://github.com/aivibeflow/LLMLang/blob/3057e584ee90167d2aa3ad9b9bd0ea0306dc16b8/draft/src/server/native/provider_cleanup.rs#L24) covers the exact cleanup/body/refinement rows listed there, not an arbitrary state-contract or cross-type transfer row. This is a source boundary analysis; no new cleanup execution is attributed to these fixtures. It neither proves impossibility under a future profile nor combines the prior native lifecycle successes with the new static check.

The smallest remaining composed test requires an ordinary admitted profile that can attach the exact invariant **and** preserve the exact owned receiver and post-handoff type through a provider return, with a checked cleanup and effect relationship to that same transition. Separate independence is needed for rejection of invalid state and nominally incorrect transfer. This work does not propose weakening any existing gate.

## Reproduction

Offline from a clean study checkout with Python 3.12 and both Git revisions available:

```sh
d=research/language-design/RT-04/MANAGED-COMPATIBILITY-BOUNDARY-01
out=$(mktemp -d)
for seed in 37 91; do
  gzip -dc "$d/raw/seed$seed.json.gz" > "$out/seed$seed.json"
done
python3 -B "$d/audit.py" "$out/seed37.json" "$out/seed91.json" | cmp "$d/raw/audit.json" -
python3 -B "$d/source_boundary.py" --repo . | cmp "$d/raw/source-boundary.json" -
```

For a fresh run use the exact baseline source, Rust/Cargo 1.85.1, ordinary Boogie 3.5.5.0/.NET 8.0.22 and Z3 4.13.3. The prepared server was built with a locked Cargo invocation and `CARGO_PROFILE_DEV_DEBUG=0`; the [runner](run.py) checks executable SHA-256 `4db46b163b456f0af4154825b237afbb8225e19a2f7f2b74482ddfa4d59e3eaf`. Keep each repeat's disposable state and receipt separate. Workspaces and artifact digests are intentionally retained per run and need not be byte-identical across fresh runs.

```sh
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$d/run.py" --source "$BASE_SOURCE" --server "$SERVER" \
    --out "$out/replay$seed.json"
done
python3 -B "$d/audit.py" "$out/replay37.json" "$out/replay91.json"
```
