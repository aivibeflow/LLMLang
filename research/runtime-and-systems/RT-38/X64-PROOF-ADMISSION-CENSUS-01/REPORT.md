# RT-38 X64 proof-source assumptions and shortcut census

**Study** `x64-m0-upstream-refinement/c3` · open

**Experiment** `X64-PROOF-ADMISSION-CENSUS-01` at PR #1090 head
`010724e976153ef454fc5ba687a252983eac7222`

**Protocol** [preregistered scope and falsifiers](protocol.md) at
`94a52523701934b042ff89192b0f3364f35ba22b`

**Evidence** [summary and pins](evidence.json) · [ROOT entries](root-entries.jsonl) ·
[theory edges](theory-edges.jsonl) · [ML inputs](ml-edges.jsonl) ·
[file identities and locations](files.jsonl)

## Question

Which source-level admissions, assumptions and shortcuts appear in
the pinned X64 refinement input projection? A theory import connects
source files. A checked theorem dependency identifies facts used by an
actual proof object. This census follows the first relation and reads
named references to selected premises. Isabelle has yet to check the
theorems for this replay.

The study uses release l4v `12c300e75bb0ca0c82f76496fafacd7e614c0aba`
and the 21 local declarations in the selected four-session closure
from the [input-ready study](../RT-38-SEL4-X64-PROOF-INPUT-READY.md).
Each scanned tracked file is checked against its Git blob. The existing
isolated translator recipe regenerates the design and machine inputs
and compares all previously pinned projection bytes. The new source
pass follows import headers with `L4V_ARCH=X64`, carries the selected
session context, and treats the eight previously identified environment
switches as absent in the strict projection. This determines which
local source files the bounded scanner can inspect. A real Isabelle
build remains necessary to resolve its complete dependency graph.

## Scope and counts

The 21 ROOT declarations have 170 active theory entries in the
projection, including two generated roots. Ten conditional entries
are inactive under the studied environment. The traversal scans 553
distinct tracked theories, 71 of 72 regenerated X64 design and machine
theories, and 86 tracked ML files reached by named file-load commands.
Files reached as both a direct ROOT theory and an import are counted
as direct.

| Source stratum | Distinct files | `axiomatization` commands | `oops` commands | Named ML shortcut or oracle calls |
| --- | ---: | ---: | ---: | ---: |
| Tracked direct ROOT theories | 168 | 2 | 37 | 0 |
| Tracked theories reached through imports | 385 | 11 | 28 | 1 oracle registration |
| Regenerated direct and imported theories | 71 | 0 | 0 | 0 |
| Tracked ML files | 86 | 0 | 0 | 2 `Skip_Proof` calls |

No outer `sorry`, `oracle` or `cheat` command appeared among these
files. `oops` abandons a stated proof rather than exporting it as a
theorem. `axiomatization` is counted per command, whether it declares
an uninterpreted constant or asserts named facts. Separately, the ML
scan finds one `skip_proofs` setting reference and two
`quick_and_dirty` references. The excluded sample
`tools/autocorres/experiments/alloc-proof/Alloc_Simp.thy` supplies a
positive `sorry` control. The unselected `Auto_Separation_Algebra.thy`
supplies four positive ML shortcut controls.

Among distinct theory source edges, 1,001 resolve to tracked local
files and 202 to regenerated files. There are 111 external import
edges, including unqualified `Main`/Pure-family references and
qualified HOL provider references. Six local theory edges lead to
unavailable generated inputs. Four refer to the KernelInc bitfield
definition and proof outputs. Two refer to X64 `Kernel_Config` from
different importing theories. The three unavailable ML file loads are
`StrictC.grm.sig`, `StrictC.grm.sml`, and `StrictC.lex.sml`.
These files belong to the exact kernel and parser generation
prerequisites. One regenerated theory, X64 `ArchHook_H.thy`, has no
resolved path in this projection. The external HOL-family sources,
missing generated inputs, dynamic theory and ML loading, and
checking of Isabelle's actual namespace and option resolution remain
outside the observed scanner coverage.

## Material named references

X64 `Refine_C.thy` imports `Init_C`. The imported file explicitly
states that it assumes initialization correctness and introduces the
named axiom `init_refinement_C`. The proof source for
`refinement2_both` invokes that name. `refinement2` names
`refinement2_both`, and both `seL4_refinement` and
`true_refinement` name `refinement2`. These are direct
textual references in the selected source, with exact line and blob
checks in the auditor. This shows why receipt review must record
initialization assumptions even when the ordinary proof options are
strict.

~~~mermaid
flowchart LR
  InitC["Init_C · init_refinement_C axiom"] --> Both["Refine_C · refinement2_both"]
  Both --> Concrete["Refine_C · refinement2"]
  InitA["KernelInit_AI · akernel_init_invs axiom"] --> Inv["Refine · ckernel_invariant"]
  InitH["KernelInit_R · init_refinement axiom"] --> Inv
  InitH --> Forward["Refine · fw_sim_A_H"]
  Inv --> Design["Refine · refinement"]
  Forward --> Design
  Design --> All["Refine_C · seL4_refinement"]
  Concrete --> All
  Concrete --> True["Refine_C · true_refinement"]
~~~

The arrows denote named references in source text. For the
abstract-to-design boundary, `KernelInit_R` states `init_refinement`
and six additional initial-state facts. `ckernel_invariant` names
those premises and `akernel_init_invs`, while `fw_sim_A_H` names
`init_refinement`. The theorem `refinement` names both
`ckernel_invariant` and `fw_sim_A_H`.

Other sites call for different interpretations. The usual proof
options govern the `Skip_Proof` references in `crunch-cmd.ML` and
`modifies_proofs.ML`. The second path requires the
`sorry_modifies_proofs` configuration and `quick_and_dirty`.
`Apply_Trace.thy` registers an oracle named `count_cheat` for proof
tracing. Registration or import alone gives no evidence of oracle
use by a particular exported theorem. The top-level initialization
references, option-controlled branches, and tracing support therefore
need distinct checks in a future replay.

## Independent verification and next test

Two hash seeds produced byte-identical receipts. A separate audit
recounts marker occurrences and edges from the deposited rows,
checks Git identities and pinned line references against the archive,
and independently searches every reached file with an
`axiomatization` marker for its line-anchored command sites.
The main census checks lexical comment, quoted term and document
cartouche controls, ML cartouches, wrong-architecture paths,
ambiguous paths, and unresolved imports. The project makes no
change to the X64 proof configuration or verification gates.

~~~sh
revision=12c300e75bb0ca0c82f76496fafacd7e614c0aba
out=$(mktemp -d)
curl -fsSL "https://codeload.github.com/seL4/l4v/tar.gz/$revision" -o "$out/l4v.tar.gz"
gh api "repos/seL4/l4v/git/trees/$revision?recursive=1" > "$out/tree.json"
study=research/runtime-and-systems/RT-38/X64-PROOF-ADMISSION-CENSUS-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/l4v.tar.gz" "$out/tree.json" "$out/$seed" || exit 1
  for receipt in evidence.json root-entries.jsonl theory-edges.jsonl ml-edges.jsonl files.jsonl; do
    cmp "$study/$receipt" "$out/$seed/$receipt" || exit 1
  done
done
python3 -B "$study/audit.py" "$out/l4v.tar.gz"
~~~

For LLMLang this gives a release-specific checklist for the trusted
assumptions and theorem receipt. Run the exact pinned sessions with
their resolved generated inputs and effective options, then inspect
the actual theorem proof bodies for initialization assumptions,
skip markers and oracle dependencies. The observed source chain
requires an independent initialization correspondence if LLMLang is
to claim the property from exact boot state. Criterion c3 stays open
with zero Isabelle session executions in this study.
