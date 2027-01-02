# Checked read composition: arithmetic, effects, ownership and logical quota

**Study:** `synthesis-vector-compatibility/c2` · **Outcome:** Bounded integration evidence, criterion remains open  
**Baseline:** `f19868791f96dbc7644676b61c80bc19450e851b` · **Research tree:** `040bb1e051ba3b6693e1968532c515033042ed58`  
**Protocol:** [CHECKED-READ-VECTOR-JOINS-01](CHECKED-READ-VECTOR-JOINS-01/preregister.json), published and verified at `409d56eb532bc600fe26e325ac749fd64833c2b6` before execution  
**Evidence:** Exhaustive scoped join matrix, real disposable Linux pipe reads, independent declarative oracle. No maintained LLMLang admission or implementation change.

## Question and relation to the prior vectors

A caller derives a maximum read size by adding two byte quantities, needs the exact selected provider for its declared `ReadUpTo` interface, and releases an affine reader. Both the leaf and an ancestor must reserve the requested maximum. Settlement uses the API-delivered bytes, not the requested maximum or the provider's physical consumption. When can an independently validated source result survive across those boundaries? In this fixture a model label denotes the invocation and a distinct case label denotes the selected provider. Provider offers are finite guard cases, not independently authenticated invocation identities or tests of stale or duplicate receipts. The experiment is about preserving scopes and effects, not implementing a policy, runtime or general proof.

| Existing criterion evidence | Preserved boundary |
| --- | --- |
| [r3 typed caller/publication](TYPED-CALLER-PUBLICATION-COMPATIBILITY.md) | Structural keep/rebind outcomes, prior caller/proof/graph joins; no authority or publication tested here. An explicitly different offered provider is refused in the new same-invocation join. |
| [r4 rollback](OWNED-EFFECT-ROLLBACK-COMPATIBILITY.md) | Distinct synchronous owned/handler outcomes under failed release; this study checks successful exact close and leaves failure/unwinding open. It is not another release-failure fixture. |
| [r5 backend joins](MATCHED-BACKEND-VECTOR-JOINS.md) | Existing arithmetic/callback scopes and physical target receipts; new checked conversion governs reachability of one concrete effect. This is not a backend comparison or target-artifact proof. |
| [r6 renumber](DESCRIPTOR-RENUMBER-INTERACTIONS.md) and [r7 typed provider](TYPED-DESCRIPTOR-PROVIDER.md) | Existing live/self/vacant descriptor permutations and maintained typed Linux counterpart remain separate. Here an opaque, freshly acquired reader is closed once; there is no move/alias number, ABI comparison or maintained typed source. |
| [f1d75c dependency appendix](SAME-WORKLOAD-ASPECT-COMPOSITION.md#synthesis-vector-compatibilityc2), [residual specification vectors](RESIDUAL-LANGUAGE-VECTORS.md) | A fixed checked arithmetic rule and a finite budget are joined at the provider, including real read and observed post-read remainder. This is not an independent repeat of numeric or budget-policy enumeration, nor does any archived candidate label provide a general bridge. |

The [dependency map](../RESEARCH-DEPENDENCY-MAP.md) is read at its pinned blob. DEP-004 and DEP-019 require the same source evaluation, effect and lifetime premises. DEP-007/016 distinguish overflow without an effect from a lowered wrapped value that reaches the provider and distinguish public and private observations. DEP-012 and DEP-039 require binding and ordered effect identity for the requested extent. DEP-024 stays restricted to the Linux host software primitive and does not establish standardized cross-target or LLMLang lowering behavior. That scope is consistent with the precise logical-read metric in [ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md#reservations-leases-and-settlement); its authority, concurrency and terminal retry guarantees are **not** satisfied by this local analog. [ADR-065](../../../draft/adr/065-affine-resource-contracts.md) motivates fresh acquisition identity; the wrapper's private runner is not implementation evidence for the adopted contract.

## Method and observations

Four capacity pairs include leaf-only and ancestor-only refusal. Ten input pairs straddle exact-width overflow and include zero and maximum representable sums. Three providers admit the same public prefix interface but differ operationally: full, short and overread. The short provider physically consumes only the prefix; the overread provider consumes more privately, delivering the same exact prefix. Three receipt states distinguish exact, different and missing offered identity. Direct owned and synchronous-handler rows actually run a plain Linux pipe; model-only plan and unimplemented actor rows stay separately unresolved.

```mermaid
flowchart LR
    C["Checked request size"] --> R["Reserve leaf and ancestor"]
    R --> I["Match named provider"]
    I --> P["Read with one owned endpoint"]
    P --> D["Observe API-delivered prefix"]
    P --> X["Inspect private bytes / remainder"]
    D --> S["Charge delivered bytes and refund remainder"]
    S --> O["Release the owned endpoint"]
```

The producer uses explicit `int.to_bytes` conversion and disposable `os.pipe`/read, observes the exact payload and private remainder, and tests endpoint release by verifying `EBADF` before any next allocation. The untimed harness drains the remaining fixture bytes only as an observation after the selected provider, not as part of the metered API. An independently written oracle derives expected phases, precise prefix, remainder, owner count and budgets from integer coordinates. It checks every positive and alternate candidate before comparing it to the named exact demand. Two same-configuration replays with different hash seeds returned identical summaries.

| Disposition | Cells | Bound |
| --- | ---: | --- |
| Compatible | **2,484** | 432 were exact terminal observations; 864 exact pre-effect overflow and 1,188 exact leaf/ancestor capacity refusals. A wrong global policy can appear compatible on a specific cell where its projected charge coincides. |
| Conflicting | **1,368** | 864 known domain/effect changes from wrapping; 468 known wrong provider combinations refused before the effect; 36 incorrect terminal settlement cells, despite matching delivered bytes and owner release. |
| Unresolved | **4,788** | 4,320 plan/actor cells without an integrated observed profile; another 468 lacking exact provider receipt. These are not proof of semantic conflict. |
| **Labelled finite cells** | **8,640** | **684** selected provider calls ran on fresh pipes and **684** owned endpoints were verified released. The rest must not be counted as native execution. |

With request 11 and both limits 255, the selected short implementation reads and delivers three bytes; the overread implementation privately consumes eleven bytes and returns the same first three. Both correct rows charge `(3,3)` across leaf and ancestor, while their private remainders differ (252 and 244 bytes). A requested-byte charge violates the short case and a physical-byte charge violates the overread case. With `255+1`, checked requested size refuses before any reservation; wrapped zero can incorrectly reach a real zero-length provider call. A distinct legitimately zero request does start and settle with exact zero and exact release. The three traces distinguish «no call», «exact empty delivery» and «amount hidden by projection». Results and refusal witnesses are in [evidence.json](CHECKED-READ-VECTOR-JOINS-01/evidence.json); the complete row ledger is [archived](CHECKED-READ-VECTOR-JOINS-01/cells.json.gz).

No broader C1–C4 compatibility is inferred. A pure plan's arithmetic can be compared without calling a provider, but it is unresolved for the requested integrated effect. Actor scheduling, effects removed/reordered by real compilation, simultaneous reservation/audit, partial error, cancellation, missing terminal outcome after effect, and maintained source/ABI correspondence all need separate tests. The smallest useful extension is an ordinary typed caller with exact pinned Linux providers that can independently return a short prefix with identical external API shape, alongside a contrasting terminal receipt, verified by real platform admission. Keep unavailable actor and foreign-target bridges open.

## Reproduction

Use the exact baseline checkout with these research files available, from repository root. This uses Python 3.12.16 and local Linux disposable pipes, no filesystem writes.

```sh
study=research/research-management/planning-and-synthesis/CHECKED-READ-VECTOR-JOINS-01
PYTHONHASHSEED=37 python3 -B "$study/check.py"
PYTHONHASHSEED=91 python3 -B "$study/check.py"
python3 -B "$study/check.py" --ledger
```

The archive ledger hash covers deterministic JSON rows excluding the final newline. For every terminal row the observed and expected counts, effects and close count survive compression; exact payload equality and independently observed remainder were checked before producing that projection. No global c2 transition or architecture decision is requested.
