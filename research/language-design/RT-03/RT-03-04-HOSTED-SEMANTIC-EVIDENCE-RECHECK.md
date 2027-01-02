# RT-03/04 hosted semantics, resource observations and evidence recheck

- **Scope** — [PLAN §§1.4 and 1.4.1](../../../PLAN.md#14-core-language-semantics-rt-03).
- **Baseline** — `9176a0144c43833b77511af6c1c71bdcea6d6797`, replayed from the research continuation after integrating PR #1090.
- **Status** — Completed for seven archived comparisons, the local prototype suite and the added native cancellation visibility control.
- **Decision status** — Evidence for scoped observation semantics. Production lowering, handler and trust policy remain separate.

## Evidence boundaries

Can one observation contract compare the four proposed execution profiles without collapsing outcomes that differ in resource retention, error causes, caller visibility or delivery order? A successful replay requires exact fixture results, and a valid observation policy must distinguish the intentional narrowed or stale variants. Scope is the [common semantic corpus](RT-03-04-SHARED-SEMANTICS-CORPUS.md) and the independent specialized fixtures below. Results from different fragment grammars do not establish a single compiled program covering all cases.

```mermaid
flowchart LR
  S["Closed profile workloads and restricted source"] --> O["Exact ordered observations and resource outcomes"]
  S --> G["Independent source occurrence and CFG checks"]
  G --> P["Route feasibility and authority checks"]
  P --> O
  O --> C["Separate correspondence and proof-reuse check"]
  A["Native reader and cancellation checkpoints"] --> O
```

Each lane has its own proof and scope inputs. Exact source binding supplies candidate call sites and control flow. Constraint witnesses establish facts about the modeled route. An authorized issuer and exact receipt are checked before external effects. The native visibility lane supplies concrete reader observations, which cannot be inferred from final state.

| Rechecked boundary | Observation and falsifier | Remaining scope |
| --- | --- | --- |
| [A–D common workload](RT-03-FOUR-RESOURCE-PROFILES-2026-11-25.md) | 36,864 observations agree within each fixed schedule. Changing actor delivery gives different full traces with equal balances on 17,880 schedule pairs. A one-trace or scalar projection hides those outcomes. | Pure descriptions, mutable owner, actor receiver and synchronous handlers are fixtures. Asynchronous progress and noncommuting deliveries stay separate obligations. |
| [Restricted source cleanup CFG](RT-03-SOURCE-CLEANUP-CFG-2026-11-25.md) | Full lowering agrees with the concrete reference. Eager guards, return bypass and error projection each cause a different observed discrepancy. | A Python-shaped fragment with two resources and controlled errors. No permission to infer the full LLMLang CFG from matching observations. |
| [Exact route gate](RT-03-SOURCE-ROUTE-RESOURCE-GATE-2026-11-25.md) | The 108 version-pinned solver outcomes produce 54 unresolved routes, 18 verified possible routes and 36 pruned routes. Exact checked certificates are required for pruning. Bare UNSAT or an unrelated receipt is insufficient. | Finite difference-logic families and solver resource limits. General SMT and source-to-formula correspondence need separate support. |
| [Source paths and authority](../RT-04/RT-04-SOURCE-OWNERSHIP-AND-GRANT-BOUNDARIES-2026-11-25.md) | All 64 admitted source paths agree with the independent interpreter. Exact source, CFG and granted ancestry remain distinct in the 32 admission checks. A valid-looking rehashed inventory missing a call fails. | General source call extraction, arbitrary borrows and real credential issuance remain open. |
| [Native local grant revocation](../RT-04/RT-04-CONCURRENT-GRANT-REVOCATION-2026-11-25.md) | All 45 paired process histories reproduce. Leaf-only freshness allows two stale effects. Checking a broad epoch withholds one unaffected case. | One SQLite WAL model and stipulated authority records. A platform-wide credential policy needs independently verified correspondence and timing. |
| [Proof field projection](../RT-04/RT-04-IDENTITY-AND-PROOF-BOUNDARIES-2026-11-25.md) | Fifteen single-field edits preserve or invalidate exact keys by role, and only three of 72 supplied receipts apply. A prior receipt with matching scalar output leaves ownership and later calls unresolved. | Modeled evidence applicability, with no fresh universal proof of the general projection rule. |
| [Profile crosswalk](RT-03-SEMANTIC-PROFILES-FOR-SYNTHESIS-2026-11-25.md) | The reproducible comparison preserves scope conditions for fixed order, handlers, actor traces and resource outcomes. | General row unification, handler coverage and one parsed corpus exercising all choices remain open. |
| [Native cancellation visibility](../RT-04/RT-04-CANCELLATION-VISIBILITY.md) | All 144 native cases agree with a separate algebraic account. In six cancelled compensated runs the final balances match but another connection observed the intermediate debit. | Actual durability and autonomous interleavings are untested. |

The full RT-04 prototype discovery suite passes 365 tests with Z3 on PATH. It covers separate typed calls, resource transfers and returns, cleanup composition, bounded recursion, finite actor and branch fixtures. This does not compose all eight evidence rows. For synthesis use exact typed observations and compare the same event vocabulary at the relevant effect boundary. Prefer proof reuse by checked observation implication or exact subjects. For sequential hosted cases, use an explicitly ordered effect model and expose cleanup failures independently. Actor or asynchronous availability requires explicit schedule and progress assumptions. A trace projection proven sufficient for a property could replace the full trace at that specific use site.

## Reproduce and review

All seven archived receipts match byte for byte under CPython 3.12.14, Git 2.56.1, locale C and hash seed 37. The route gate uses the exact cvc5 1.4.2 static release and Debian Z3 4.13.3 package revision `-1`. Supply the corresponding `libz3` beside a user-local extracted Z3, for example via `LD_LIBRARY_PATH`. The archived ledger records both executable hashes.

```sh
out=$(mktemp -d "$PWD/.rt03-replay.XXXXXX")
export LC_ALL=C PYTHONHASHSEED=37
for runner in \
  language-design/RT-03/SOURCE-CLEANUP-CFG-01/run.py \
  language-design/RT-03/PROFILE-SYNTHESIS-01/check.py \
  language-design/RT-04/SOURCE-OWNERSHIP-GRANT-01/check.py \
  language-design/RT-04/IDENTITY-PROOF-BOUNDARY-01/check.py \
  language-design/RT-04/GRANT-REVOCATION-01/run.py; do
  python3 -B "research/$runner" > "$out/receipt.json" || exit
  cmp "research/${runner%/*}/evidence.json" "$out/receipt.json" || exit
done
fixture=research/language-design/RT-03/COMMON-RESOURCE-PROFILES-01
python3 -B "$fixture/check.py" --out "$out/common.json"
cmp "$fixture/evidence.json" "$out/common.json"
fixture=research/language-design/RT-03/ROUTE-RESOURCE-GATE-01
python3 -B "$fixture/check.py" --cvc5 "$CVC5" --z3 "$Z3" > "$out/route.json"
cmp "$fixture/evidence.json" "$out/route.json"
(cd research/PROTOTYPES/RT-04-01 && PATH="$(dirname "$Z3"):$PATH" python3 -B -m unittest discover -q)
```

Q1–Q3 pass for the named scopes and archival inputs. Q4 passes for these finite experiments through the negative controls and independent oracles recorded in each study. Replaying existing interpreters establishes reproducibility. The new native cancellation fixture adds a separate independent comparison. Q5 passes for the bounded recommendations. Mermaid source was inspected. This evidence makes no normative change. A common parsed LLMLang corpus with end-to-end delivery, source-derived capability extraction, real handler coverage and effect-row unification remains open.
