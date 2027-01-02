# RT-07 — Which assumptions connect the Logos verdict to the source?

**Study** `certificate-source-correspondence/c4` · Scenario 34 · LOGOS-RULE-TRUST-01 · 2026-12-25

**Outcome** Conditional. The [registry](../../research-management/registry/stage-2.json) criterion remains open. This research changes no verifier, admission policy, workflow, draft rule or earlier c2 verdict.

## Question and scope

Can the exact upstream rule proof establish the source claim under just `propext`, `Classical.choice` and `Quot.sound`? Can the binding reject a correct proof of the wrong problem? The [SCW checklist](RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md) requires the actual rule closure and a pinned CI run. A single unexpected premise, a mismatched proof accepted for the source, or disagreement with independently evaluated expressions defeats the corresponding check. This is the experimental three-axiom comparison under [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md). No broader trust decision was requested.

Baseline `5d2fe19c1433871d7af561740d404745362a355d` on `work-1098-certificate-source-dec25`. Remote branch heads were checked after publication before the corresponding observations. The source inventory informed the selection of the two projections. These are targeted diagnostics with no held-out population or statistical extrapolation.

| Published protocol | Commit | Scope |
|---|---|---|
| [Original](LOGOS-RULE-TRUST-01/protocol.md) | `ca51ff2c314723b6c75f4085e6a36ad188d0f0b9` | Pinned build, source attribution, semantics and resource limits |
| [Additional controls](LOGOS-RULE-TRUST-01/semantic-protocol.md) | `33d10734c1bc3a46ae00e9139eae1c7cbc5702bd` | All expression constructors, observed state, altered evidence |
| [Largest owner](LOGOS-RULE-TRUST-01/projection-protocol.md) | `61f7540b9649db51750fbcea5971ef1e5fc4abd1` | First projection and alternative proof |
| [Second owner](LOGOS-RULE-TRUST-01/second-protocol.md) | `eab3cb06bebdaf3f2204041527a26cc745b1864f`, amended at `df1beee2114447d28f50c34a0191c80b5df9bf36` | Added a separate universally quantified diagnostic after source inspection revealed a missing prerequisite, before either variant ran |

## SCW-34 — Verdict trust

The proof needs both semantic correspondence and a sound refutation. Arrows show required inputs. The dashed edge marks the outstanding trust disposition.

```mermaid
flowchart TD
  S["Program, scope, factor and observation contract"] --> W["Recomputed canonical wire"]
  W --> B["Exact parser bindings and assumption order"]
  P["CPC text"] --> B
  P --> V["Actual Logos verdict"]
  B --> C["CheckedRefutation and successful valuation lift"]
  V --> C
  C --> T["Conditional source nondependence theorem"]
  M["Well-formed base model"] --> T
  R["Full rule proofs and checker invariants"] --> A["correct___logos_verdict"]
  A -. "2,118 native premises in archive" .-> T
```

The [eight compiled statements](LOGOS-RULE-TRUST-01/roots.jsonl) run from `translateExpr_preserves_eval` through `CheckedRefutation.ordinaryVerdict`. The [binding](../../PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/SourceWireRefutation.lean) ties the compiled source to canonical bytes, parsed terms and the actual result. The [4.34 bridge](LOGOS-RULE-TRUST-01/bridge.json.gz) and [refutation receipt](LOGOS-RULE-TRUST-01/refutation.json.gz) compile the maintained program and source proofs. `evaluation_matches_upstream`, `acceptedAssumptions_upstreamSourcePair`, `acceptedAssumptions_forConcretePair` and `checkedRefutation_noDependence` report only the three comparison axioms. The [last theorem](../../PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/upstream-model/LogosSourceRefutation.lean) **explicitly takes** successful relational compilation, a source-bound checked refutation, validated valuation lifting, a well-formed base model and soundness of the parsed verdict. Then every admitted pair runs and different selected inputs imply equal observations. Counting axioms cannot eliminate those hypotheses.

[ApiCorrect](https://github.com/cvc5/logos/blob/cf18742973861b3718d04c5f25775448098ff474/Cpc/ApiCorrect.lean) derives assumption and command translatability and refutation from the three runtime checks. It uses `correct___eo_is_refutation` for semantic unsatisfiability. `correct___logos_check_proof` also requires the parser result. There is no general proof of parser correctness against intended input text. The separate source binding matters even for valid proof files. A solver can propose a proof without being trusted to identify the right source query.

The [historical build](LOGOS-VERDICT-PROOF-01/build-provenance.json) completed 614 rule batches. The [recorded five roots](LOGOS-VERDICT-PROOF-01/evidence.json) give the same 2,118 native names for verdict, file and both source compositions. The model witness's one native name is already in that set. [Independent checks](LOGOS-RULE-TRUST-01/receipts.py) recompute each set hash, then [refuse all five](LOGOS-RULE-TRUST-01/strict.py) under the comparison policy. Replacing the witness alone leaves the verdict set unchanged.

### What the native names mean

In Lean 4.34, [Decide.lean lines 57–68](https://github.com/leanprover/lean4/blob/293d5d0c0c3f3dded4688b3ccd6a33939ac5102b/src/Lean/Elab/Tactic/Decide.lean#L57-L68) constructs a Boolean decision and uses `of_decide_eq_true`. [Native.lean lines 37–84](https://github.com/leanprover/lean4/blob/293d5d0c0c3f3dded4688b3ccd6a33939ac5102b/src/Lean/Meta/Native.lean#L37-L84) compiles the closed expression, runs it with `unsafe evalConst`, and on success inserts an axiom asserting that it equals true. The declaration's `isUnsafe = false` permits its logical use. It supplies no kernel derivation of that computation. Trust extends to the native evaluation path, compiler, runtime and the implementations used by the decision.

The [family inventory](LOGOS-RULE-TRUST-01/families.json.gz) matches all 2,118 [archived declaration names](LOGOS-NATIVE-AXIOM-ORIGINS-01/origins.json.gz) to 370 enclosing declarations with 557 textual tactic sites in 194 source modules. The [reader](LOGOS-RULE-TRUST-01/audit.py) verifies source hashes, owner, line, syntax and exact names. Case splits and `all_goals` explain how one site can yield many assumptions. All 194 modules occur on literal import paths from ApiCorrect and depend on Mathlib via the SMT model. Import reachability alone cannot establish theorem dependencies.

| Evidence | Observation | Limit |
|---|---|---|
| [Lexical grouping](LOGOS-RULE-TRUST-01/summary.json) | 1,696 names under owners with one recognized site shape, including 1,414 for the stuck term's type and 195 for a negative integer comparison. 353 unclassified and 69 mixed. | These counts describe source association. Generated names do not encode individual proposition bodies. |
| [Detached equalities](LOGOS-RULE-TRUST-01/kernel.json.gz) | All 15 selected propositions produced a native Boolean equality checkable by the kernel with reflexivity at true. [All 15 false replacements](LOGOS-RULE-TRUST-01/refuse.json.gz) failed. | Only the new probe terms were checked. An early draft lacked three proof aliases. The final template includes their exact definitions. |
| [First projection](LOGOS-RULE-TRUST-01/project-native.json.gz) | The upstream proof bodies in Bool_not_ite_elim lines 12–119, three TermCompat aliases and proved dependencies reproduced 601 exact names. [Reimport](LOGOS-RULE-TRUST-01/imported-projection.json.gz) confirmed the same 601 equalities and constants. All are `decide (__eo_typeof Term.Stuck ≠ Term.Bool) = true`. | Minimal imports differ from the full module. The reader required a public Lean import. The [kernel variant](LOGOS-RULE-TRUST-01/project-kernel.json.gz) changed just three tactics and preserved the statement with only standard dependencies. [Changing the conclusion](LOGOS-RULE-TRUST-01/project-controls.json.gz) from Bool to Stuck failed. |
| [Second projection](LOGOS-RULE-TRUST-01/second-results.json.gz) | The unconditional proof failed in the set membership case without `term_type_has_no_none_components_of_non_none`. Reflexivity proved the prerequisite typeof_apply_apply_none_head_eq at its exact signature. With the missing premise quantified, the two variants preserved that conditional statement and the alternate removed 167 native decisions about `native_zleq 0 (native_zneg 1)`. | [Reimport and controls](LOGOS-RULE-TRUST-01/second-controls.json.gz) matched just 1 of 167 names. The reader exited 1 for drift and rejected changing None to Int. No suffix normalization or credit toward original objects. The first failed elaboration also emitted recovery diagnostics. The repeat isolated the missing identifier without invoking a reader on a failed term. |

The [rule source](https://github.com/cvc5/logos/blob/cf18742973861b3718d04c5f25775448098ff474/Cpc/Proofs/Rules/Bool_not_ite_elim.lean#L73) uses the first typing inversion in both the typing and facts proofs. The [generated dispatch](https://github.com/cvc5/logos/blob/cf18742973861b3718d04c5f25775448098ff474/Cpc/Proofs/RuleLemmas.lean#L1893) imports the full rule theorem. A proof using only evaluate and eq_resolve still relies on the general verdict theorem if that theorem supplies its semantic guarantee. Neither projection changes it.

### Original model and alternative proof

The independent checkout reused copies of available runtime, dependency and partial verification builds. The [inventory and imported declarations](LOGOS-RULE-TRUST-01/witness-imported.json.gz) distinguish reused objects from the freshly built model witness. `lake --verbose --no-ansi build Cpc.Proofs.TypePreservation.Nonvacuity` succeeded in 119 seconds, with 983 jobs including cache replays. The [compiled reader](LOGOS-RULE-TRUST-01/Witness.lean) records [statements and exact dependencies](LOGOS-RULE-TRUST-01/witness.jsonl). Both `model_wf_nonvacuous` and `exists_wellFormed_agreeing_model` use the same private `Smtm.native_re_canonical_none` decision in TypePreservation.Common, asserting the canonical status of the empty regular expression. The other two roots have no native dependencies.

The maintained [kernel model extension](../../PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/upstream-model/replay.py) substitutes reflexivity for that native tactic and rebuilds Common, Support, Model and Nonvacuity in separate storage. The run took 159 seconds. All five printed model-extension roots, including existence, then reported only standard assumptions. The original record remains unchanged. This experiment neither authorizes the original native computation nor substitutes an alternate model inside the archived checker theorem.

### What the build actually checked

The [raw build bundle](LOGOS-RULE-TRUST-01/build.json.gz) contains command output, stage exit records, available timestamps, resource events and per-file hashes. [Build checks](LOGOS-RULE-TRUST-01/build_checks.py) recompute the [summary](LOGOS-RULE-TRUST-01/build-summary.json) from that bundle and the original imported inventories. The separate archive and current checkout agree on the source of each native owner. The fresh comparison requires both compiled public and private object digests for each available original owner module. Withheld modules, duplicate records, altered private digests, a stale pin, a changed owner and a foreign dependency were refused.

* The upstream proof-hygiene entry point passed on 943 source files. Proof modularity reported 28 checker source modules, and the parser table matched the signature. A source scan for forbidden tokens does not see compiler-generated assumptions. The upstream [soundness shortcut](https://github.com/cvc5/logos/blob/cf18742973861b3718d04c5f25775448098ff474/scripts/check-checker-soundness.sh) replaces two dispatch proofs with placeholders. It was excluded.
* The official cache requested 992 files. The tunnel returned HTTP 403, and the failing transfer was stopped with exit 143. Mathlib was built from source as needed. The first rule launch was stopped after 283 seconds to avoid concurrent writes to runtime targets. The runtime target Cpc.Api finished with 15 jobs. A resumed 1,800-second run of the official single-rule, single-worker script reached batch 1, Absorb. It ended with timeout exit 124. At that boundary there were 39 compiled Logos modules across both packages, six origin modules and **0 of 614 rule targets**. This includes completed prerequisites reused from the interrupted launch. The cgroup allowed four CPUs and 16 GiB of memory. There were no recorded OOM kills.
* The readiness probe returned 3. It identified missing prerequisites including Assumptions, Translation.EoTypeofCore and Nonvacuity. A [snapshot during the target attempt](LOGOS-RULE-TRUST-01/after-rules.json.gz) contains 31 actual native declarations from six original modules. Of these 28 occur in the historical verdict set and three are additional module-local assumptions. A module scan and a reachable theorem closure answer different questions. Of the 28, kernel conversion plus reflexivity checked 27 directly. An initial direct attempt on the remaining tuple equality produced a kernel mismatch. Testing conversion before submission let the [reader](LOGOS-RULE-TRUST-01/Imported.lean.in) preserve this failure and continue. Exposing the underlying typing modules did not remove it.
* For `TranslationProofs.smtx_typeof_tuple_unit_translation`, the [explicit proof](LOGOS-RULE-TRUST-01/Tuple.lean.in) generalizes the common tuple name and simplifies lookup, resolution, typing, well-formedness and inhabitation. The [type check](LOGOS-RULE-TRUST-01/tuple_check.py) extracted the claim at upstream Datatypes lines 135–141, required kernel conversion to the actual imported axiom's type and refused a false right side. The [receipt](LOGOS-RULE-TRUST-01/tuple.json) matched a clean repeat at `ad98a6748f59467fcc2e82ffa40675f076fe516d`. This supplies a separate proof at the precise type. It leaves the original root dependent on its native declaration.

The follow-up 300-second target build ended with exit 124 after building Nonvacuity, ApiChecks and more prerequisites. Translation.EoTypeofCore took 238 seconds. The last logged completed module was Canonical.Maps. The [final imported inventory](LOGOS-RULE-TRUST-01/upstream.json.gz) at 48 compiled Logos modules still had 0 complete rule targets. It reproduced the same 28 archived names across 13 printed claims, with public and private object digests matching all six modules. **2,090 archived names in the other 188 modules remain unchecked against fresh compiled objects.** The 601 and 167 projected cases contribute zero to this original-object count. On both checkouts the maintained composition exited 1, specifically missing Cpc.ApiCorrect. No new combined source verdict was produced. The limit was elapsed build time. This does not establish a proof failure in Logos.

The [receipt reader](LOGOS-RULE-TRUST-01/build_checks.py) accepts the pretty printer's parenthesized negated decision as well as ordinary decisions. The Lean reader checks the actual Boolean equality structure. The first program-bridge draft recompiled several already available imports in a scratch copy. The corrected run reused the local gate objects, adding eight program modules or eleven for source refutation. The final archived checks ran from a clean detached checkout at `18c552e2afe80cfcf39e71b610e620d080a8ebb0`. The local gate, upstream probe and maintained composition operate separately so that a positive local result cannot authorize a missing or unapproved proof.

## SCW-35 through SCW-41

The [Lean command probe](LOGOS-RULE-TRUST-01/Probe.lean), [observed state probe](LOGOS-RULE-TRUST-01/Observed.lean) and binding's maintained `SourceWireRefutationTests` executed under Lean 4.34. Expected results below come from [independent arithmetic and query evaluation](LOGOS-RULE-TRUST-01/audit.py) and an [independent reconstruction](LOGOS-RULE-TRUST-01/check_observed.py) of proof text, declarations, wire semantics and expected gates. The Lean tests share the runtime with the checker. The independent evaluator uses Python. They make no claim of representative program sampling.

| SCW | Evidence and finding | Boundary |
|---|---|---|
| 35 | [Expression outputs](LOGOS-RULE-TRUST-01/observed.json.gz) agree with Python integers and Booleans in 1,700 of 1,700 source/query comparisons. Seven Int and ten Bool constructors were each evaluated over two integers in −2…2 and two independent flags. | One term per constructor, 100 environments. |
| 36 | [Execution trace](LOGOS-RULE-TRUST-01/trace.json.gz) matches all 50 runs. With flag true add −x if x is negative, otherwise 2x, to the initial cell. With flag false add one. Read that cell, write its value plus three to a local, then return the local. All four invalid programs were refused, covering an uninitialized read, absent name, state used as a local target and hidden state. | The Python evaluator checked all 250 paired valuations. Equal factors gave equal outputs in 50. Different factors gave equal outputs in 110 and different outputs in 90. |
| 37 | Each [mutation](LOGOS-RULE-TRUST-01/mutations.py) for factor, split shared input, exchanged factor names, missing observed cell or split initial state parsed but failed source binding. | The exact recompiled envelope detects even changes that keep a symmetric inequality equivalent. |
| 38 | Nonlinear multiplication, Real sort, unknown operator and duplicate declarations failed parsing. An undeclared symbol passed the standalone decoder. All ten changed wires failed exact binding, while the original passed. | Standalone decoding cannot enforce the source declaration roster. |
| 39 | The [environment scan](LOGOS-RULE-TRUST-01/local.json.gz) counted 1,224 theorem declarations in 19 of 20 modules, including generated declarations. 775 used no axioms. No local axiom or dependency outside the comparison set passed. Compilation refused sorry and admit. The reader refused unused and wrapped axioms plus public and private native decisions. A kernel-only control passed. | This is the 4.34 binding subset. [Previous local work](RT-07-LOGOS-BINDING-GATE.md) concerns 42 modules at 4.36. No full checker acceptance follows from either. |
| 40 | The [local gate](LOGOS-RULE-TRUST-01/gate.sh) rebuilt the import closure, ran executable tests and matched archived receipts in a clean checkout of `27bb3bb8e7ffc0ee7b6b22d21370e634ca9f5b29` in 310 seconds. | [Existing CI](../../../.github/workflows/logos-binding.yml) runs binding checks. It does not run this entire 4.34 rule and trust audit. No dedicated hosted CI run was obtained. |
| 41 | Pins, raw and derived receipts, theorem names and failed checks are published here. | A hosted run identifier and its matching artifacts remain outstanding. |

The [CPC requests and responses](LOGOS-RULE-TRUST-01/observed.json.gz) make the distinction concrete. Writing 2 and returning the observed cell plus 3 supplies two assumptions, a factor difference and an observation difference. The evaluation and equality-resolution steps refute the latter. The exact proof passed both gates. All ten altered cases failed source-bound certification. Seven still gave the ordinary Logos verdict `correct` — omitted factor, exchanged assumptions, either assumption replaced by false with matching proof where needed, wrong wire, changed write and changed contract. Omitted observation and undeclared symbol failed parsing. The unfinished proof gave `incorrect`. This tests actual parser and checker behavior, with no synthetic acceptance path.

## Reproduction and interpretation

Linux x86-64, CPython 3.12.14, one Lean worker per invocation. Use the [4.34.0 Linux release](https://github.com/leanprover/lean4/releases/download/v4.34.0/lean-4.34.0-linux.tar.zst), SHA-256 `caaa98356098c85dc0fcbbd28e1ec66f39eb6551829972b752ff20e1286b646b`. Put its extracted bin directory first in PATH. Lean commit `293d5d0c0c3f3dded4688b3ccd6a33939ac5102b`, [Logos](https://github.com/cvc5/logos/tree/cf18742973861b3718d04c5f25775448098ff474) `cf18742973861b3718d04c5f25775448098ff474`, verification manifest SHA-256 `ecc20f6573b978a0a7b38601b77fbeb6af419a1e9177bbc8d438b9a4206c2830`, Mathlib `5ed2965256430c3649e86755f9576b54eca72435`. The [inventory](LOGOS-RULE-TRUST-01/inventory.py) verifies all nine Git revisions from that manifest. The main checkout used a local clone of the pin. The second used the [network preparation script](LOGOS-RULE-TRUST-01/prepare.py) in a clean worktree at `5667c3a87a798837f7a12ad2632430b3370cf1be`.

From the repository root use Bash and a new temporary directory. The archive checks can run before any expensive build. The checked-in outputs cover deterministic cases. Wall time and the set of completed verification modules will vary.

~~~sh
set -euo pipefail
export LEAN_NUM_THREADS=1
unset PYTHONOPTIMIZE
s=research/formal-verification/RT-07/LOGOS-RULE-TRUST-01
b=research/PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding
w=$(mktemp -d)
p=$w/logos
export XDG_CACHE_HOME=$w/cache
python3 -B "$s/receipts.py"
python3 -B "$s/check_observed.py" "$s"
python3 -B "$s/build_checks.py" > "$w/summary.json"
cmp "$w/summary.json" "$s/build-summary.json"
python3 -B "$s/prepare.py" "$p" > "$w/inputs.json"
python3 -B "$s/audit.py" "$p" "$s" | cmp - "$s/summary.json"
(cd "$p" && bash scripts/run-ci.sh proof-hygiene &&
  bash scripts/run-ci.sh proof-modularity && python3 -B scripts/check-parser-tables.py &&
  lake build Cpc.Api)
bash "$s/gate.sh" "$p" "$w/local"
python3 -B "$s/imported.py" "$p" --projection "$w/local/family" > "$w/project.json"
gzip -cd "$s/imported-projection.json.gz" | cmp - "$w/project.json"
python3 -B "$s/second.py" "$p" "$w/second"
status=0
python3 -B "$s/second_check.py" "$p" "$w/second" > "$w/second.json" || status=$?
test "$status" -eq 1
gzip -cd "$s/second-results.json.gz" | cmp - "$w/second/results.json"
gzip -cd "$s/second-controls.json.gz" | cmp - "$w/second.json"
~~~

The bounded build starts with an optional official Mathlib cache fetch in the verification directory using `lake exe cache get $(rg '^public import Mathlib' ../Cpc -I | sort -u | cut -d' ' -f3)`. Source compilation remains available without it. Keep the exit codes. Run these commands in the same shell. The [probe](LOGOS-RULE-TRUST-01/probe.sh) records the inventory, tests readiness, attempts both final targets and runs the actual upstream audit. For a serial reproduction the witness can use the same checkout after the probe. The observed witness run used a separate checkout with copies of the existing .lake/build trees under the root, verification project and individual verification dependencies, before building Nonvacuity. No projected module enters those trees.

~~~sh
rule_exit=0
(cd "$p" && timeout -k 30 1800 bash scripts/build-all-cpc-rules.sh --batch-size 1 -j1) > "$w/rules.log" 2>&1 || rule_exit=$?
probe_exit=0
bash "$s/probe.sh" "$p" "$w/post" || probe_exit=$?
printf 'rules %s, probe %s\n' "$rule_exit" "$probe_exit"
(cd "$p/verification" && timeout -k 30 300 lake --verbose --no-ansi build Cpc.Proofs.TypePreservation.Nonvacuity)
python3 -B "$s/bridge.py" "$p" "$w/local" "$w/program" program
python3 -B "$s/bridge.py" "$p" "$w/local" "$w/refutation" refutation
file=$PWD/$s/Witness.lean
(cd "$p/verification" && LEAN_PATH="$w/refutation:$w/refutation/library:$(lake env printenv LEAN_PATH)" lean -j1 -DwarningAsError=true "$file") | cmp - "$s/witness.jsonl"
timeout -k 15 300 python3 -B "$b/upstream-model/replay.py" --checkout "$p" --kernel-model-extension
python3 -B "$s/tuple_check.py" "$p" | cmp - "$s/tuple.json"
~~~

The tuple check requires the original Translation.Datatypes object. To resume on a machine with sufficient time and memory use `bash "$s/upstream.sh" "$p" "$w/full" --complete-build`. The [runner](LOGOS-RULE-TRUST-01/upstream.sh) retains Lake's completed targets. It requires the real rule build, ApiCorrect, Nonvacuity, imported declarations and [maintained composition](LOGOS-VERDICT-PROOF-01/replay.py). Its final strict comparison is expected to **fail** on the archived closure. Even successful independent proofs of individual decisions do not rewrite an existing compiled root. A version with approved changes would need a new pinned comparison and CI evidence.

The dependency diagram describes proof inputs. Its source and local links were inspected. Mermaid rendering was unavailable here. Exact counts are in tables and machine-readable receipts because the relevant question is set membership and proof identity. No timing trend is inferred from single runs.
