# RT-07 — Dafny P05 correspondence for the stored flat-arena bodies

The [Dafny P05 transfer](RT-07-DAFNY-P05-NATIVE-TREE.md) checks native counts and a structural tree theorem. A correct structural theorem alone cannot justify interpreting an integer loaded from a flat arena as the intended child. This follow-up makes that representation assumption explicit and binds the resulting Lean recurrence to the two exact typed LLMLang subjects. It separates the decreasing recursive rank from the functional requirement to visit both children. The wrong-child mutation still decreases, so checking termination alone would admit a wrong answer. [PLAN §2.6](../../../PLAN.md#dafny-language-and-verification-transfer-study-cross-cutting-stage-2)

## Interpretation and scope

Let $M$ map mathematical nonnegative cell addresses to signed integers. An empty subtree has root index `-1`. A nonempty subtree allocated at node offset $o$ occupies a postorder interval of $c$ nodes with root $o+c-1$. The two child indices are read from cells $2(o+c-1)$ and $2(o+c-1)+1$. A recursive representation predicate requires both loaded indices to denote the appropriate child and the same predicate to hold on both child regions. Arbitrary prefix cells may occur before the offset.

```mermaid
flowchart LR
    R["Typed body, signature and exact self-callee"] --> M["Recognize complete supported source shape"]
    T["Postorder representation predicate over flat cells"] --> I["Interpret loaded left and right indices"]
    M --> I
    I --> K["Lean checks result recurrence, decreasing rank and cell bounds"]
    K --> C["Compare reference and wrong-child interpretations"]
    R --> N["Replay the original native test grid"]
```

The recognizer independently transcribes the exact checked shape. It compares the production signature and exact self-callee through the [native authoring helper](DAFNY-P05-NATIVE-TREE-01/run.py) and confirms that the stored body matches the checked canonical string. The two variants differ in the second call's argument. Changing a stride, child offset, sentinel test, base result or qualified provider makes the recognizer decline that source. Its interpretation operates on mathematical memory and uses a recursion budget for the proof. A budget at least as large as the number of reachable structural nodes is sufficient for either variant on represented inputs.

The proof of in-range cell offsets assumes the represented arena fits in the declared cell limit. Interpreting the source’s signed offset arithmetic requires that limit to be at most $2^{63}$. Interpreting the reference result as U64 also uses the [earlier checked arithmetic bound](DAFNY-P05-NATIVE-TREE-01/Tree.lean). In the faulty mathematical recurrence the count grows with the left depth. A native equality claim for that recurrence also requires its intermediate results to fit in U64. These hypotheses leave concrete pointer allocation, read stability and the machine's usable address space as separate premises.

## Checked conclusions

| Claim | Evidence and limit |
| --- | --- |
| The reference returns the intended number of nodes. | Lean proves exact equality for every tree that satisfies the flat-memory predicate and recursion budget. The empty root yields zero. |
| The two loaded indices strictly decrease and both cell addresses belong to the declared range. | Lean proves strict child rank and checks both addresses against the assumed cell limit. This is a statement about modeled integer addresses under the representation predicate. |
| The wrong-child body returns $2^d-1$ in the mathematical recurrence, where $d$ is the left-spine depth. | Lean checks the formula using the exact argument selection. A represented tree with two prefix nodes, one root and a right-only child gives reference value 2 and faulty value 1. It has the same decreasing-rank property in both variants. |
| The fresh Toolchain objects resolve to the same earlier subjects. | The exact object receipts, self-edges and conditional status match the archive. The native rerun reproduces all 16,488 archived calls and their result digests. |

The Toolchain still reports `ASSUMPTIONS_RECORDED` for the raw pointer boundary. The mathematical model and the narrow recognizer leave a general LLMLang parser and typed SPG lowering theorem, native stack availability and live agent evaluation open. This study proposes no draft change.

## Reproduction

Use CPython 3.12.14, Lean 4.36.0 and the locked Toolchain at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the compiler environment of the [original replay](RT-07-DAFNY-P05-NATIVE-TREE.md#reproduce). The [runner](DAFNY-P05-ARENA-PROOF-01/run.py) checks the typed object receipts, [flat-arena proof](DAFNY-P05-ARENA-PROOF-01/Arena.lean) and [generated theorem instances](DAFNY-P05-ARENA-PROOF-01/Subjects.lean). The [machine receipt](DAFNY-P05-ARENA-PROOF-01/evidence.json) retains source, premise and implementation identities plus the kernel's axiom report. Python seeds 37 and 91 reproduce both files byte for byte. The data are theorem checks and categorical results, with no timings. Mermaid source was checked against the proof and execution steps. Hosted rendering was not exercised.

The [body record migration](RT-07-DAFNY-NATIVE-TRANSFER.md#body-records-and-replay-identity) changed input paths and file digests. Use the following comparison for current runs.

```sh
p=research/formal-verification/RT-07/DAFNY-P05-ARENA-PROOF-01
PYTHONHASHSEED=37 python3 -B "$p/run.py" "$LLMLANG_SERVER" "$LEAN" \
  --generated /tmp/p05-arena-subjects.lean > /tmp/p05-arena.json
python3 -B research/formal-verification/RT-07/DAFNY-NATIVE-TRANSFER-01/check.py --compare "$p/evidence.json" /tmp/p05-arena.json
cmp "$p/Subjects.lean" /tmp/p05-arena-subjects.lean
```
