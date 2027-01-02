# POB-005 — Ordinary obligations for a fixed three-node rotation

- **Registry study ID** `contract-corpus-routing/c3`
- **Research item** `POB-005-TREE-ROTATION-01`
- **Status** Completed for this comparison. The parameterized typed route and broader criterion remain open.
- **Outcome** Finite typed construction publishes the correct projection and refuses both controls across the complete benchmark domain. The parameterized forms lack required construction models.
- **Decision status** Exploratory
- **Baseline** `8f7706cee61229491b278cf917d22e83fbd6c400`
- **Evidence type** Ordinary Toolchain, selected external query bytes and independent finite oracle
- **Updated** 2026-12-20

## Problem and hypotheses

[POB-005](cases/POB-005.json) asks whether a single left rotation preserves the in-order sequence and membership, and promotes the original right child, for strictly increasing triples drawn from −2 through 2. We asked whether the ordinary Toolchain generates and enforces those obligations for a typed representation of the exact fixed shape. The benchmark removes the original left child as a negative control. We also changed the promoted root key while retaining that leaf, to distinguish evidence for leaf presence and root selection.

## Formal model and assumptions

For an input triple `(a,b,c)` with `a < b < c`, the given root is `b` and its left and right leaves are `a` and `c`. A left rotation promotes `c` and makes `b` its left child. The former left child `a` stays under `b`. Both right edges are empty because the promoted child had no children in this fixture. The output represents those positions using three nested copyable record types. An I64 value of one means the original left leaf is present, and zero means its slot is empty. Three I64 fields carry copies of the original tuple and the reader checks those copies against the source input positions.

The four state invariants at operation exit constrain the new root, demoted root, old left key and old left presence. These equalities imply this particular three-node reconstruction under the fixed input and output shape. The oracle independently rebuilds the original and stored output trees and walks them in order. The full domain has `5 choose 3 = 10` triples.

```mermaid
flowchart LR
    source["Three symbolic keys in a nested typed result"] --> gate["Ordinary required verification"]
    gate --> unsupported["Three unsupported functions"]
    source --> literal["Substitute each of 10 exact triples"]
    literal --> inspect["Read stored record roles and leaf presence"]
    inspect --> oracle["Check promoted root and inorder sequence"]
    literal --> state["Four actual construction goals per case"]
    state --> publish["Publish 10 reference cases"]
    state --> refuse["Refuse 20 mutated cases"]
```

The parameterized and concrete requests have separate function identities and enter the same required verification gate. The concrete request changes the signature to zero arguments and copies each tuple into literal fields.

## Prior art and alternatives

The [benchmark oracle](oracles.py) applies the abstract left rotation and evaluates the seeded omission independently of ordinary verification. [T46](../../language-design/RT-01/RT-01-T46-AVL-TREE.md) provides a Lean traversal theorem, an arena insertion algorithm and finite native observations under its own source and assumptions. This experiment checks ordinary obligation generation and publication for the narrower POB fixture. The [comparison of current routes](CURRENT-ROUTE-CENSUS.md) identifies this aggregate case as an ordinary-route gap, and the later [POB-001](POB-001-BOUNDED-SUM.md) illustrates a separate sequence route. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) governs the verification boundary and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) distinguishes trusted solver answers from independently checked evidence.

## Experiments and method

The [initial protocol](POB-005-TREE-ROTATION-01/protocol.json) was recorded before measurement. After the symbolic route refused the required checks, the [finite specialization protocol](POB-005-TREE-ROTATION-01/concrete-protocol.json) recorded the exact second test. The [canonical bodies](POB-005-TREE-ROTATION-01/bodies.json) supply the three shapes. The [runner](POB-005-TREE-ROTATION-01/check.py) authors them through the stock server, reads the exact stored bodies and the enclosing state contract, invokes `verify_workspace` and attempts ordinary `commit_workspace`. Authoring uses a fresh workspace per variant and input. It compares the selected function and record IDs, nested scalar paths and exact role-bound predicate IDs. It walks each reconstructed source tree and matches its output to the expected finite relation.

The maintained Z3 observer forwards the real process and retains the assertion block for each preview and commit, with multiplicity and without the changing transport timeout. The [independent postprocessor](POB-005-TREE-ROTATION-01/audit.py) parses the received literal queries, compares the entire four-goal multiset against the independently enumerated input slots and evaluates each negated equality. It separately counts static compatibility checks and construction goals. The distinction matters because compatible invariants alone can hold even when the constructor cannot establish them. All recorded state outcomes come from the trusted Z3 route. The optional certificate tools are absent and the required verification policy is exercised.

The prepared server was built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The selected server and library sources and dependency lockfile agree with the experiment baseline. The receipt pins the binary and source hashes. Tool versions are CPython 3.12.14, Z3 4.13.3, language edition `2.5.8.1.1` and Linux 6.18.64 x86-64. Two complete replays with Python hash seeds 37 and 91 yield byte-identical symbolic and concrete receipts.

## Criteria and results

| Observable check | Exact observation | Falsifier and remaining scope |
| --- | --- | --- |
| Parameterized result with four required state invariants | All three functions author and read back. Each yields four `unsupported-state-contract` diagnostics, with no construction goal reaching Z3. All three commits return `VerificationFailed`. The first preview does send one satisfiable static compatibility query. | Publication or a submitted construction proof would change the result. The next test needs typed parameter-to-field binding in the composed construction extractor. |
| Concrete reference, 10 tuples | All 40 construction checks verify and 10 packages publish. The raw sample includes one compatibility query and 40 construction queries at preview. Successful commits send no new construction query. | A missing or wrongly bound field, divergent tree, refused reference or accepted defective route would falsify the claim. |
| Concrete drop-left, 10 tuples | All ten cases fail exactly the presence goal and return `VerificationFailed`. The tree oracle sees `(b,c)`. All ten preview and commit requests each submit the four goals for that case. | A published case or a failing key equality would falsify the claimed isolation. |
| Concrete wrong-root, 10 tuples | All ten cases fail exactly the promoted-root equality and return `VerificationFailed`. The tree oracle sees `(a,b,b)` with root `b`. All ten preview and commit requests each submit the four goals for that case. | A published case or a failed leaf-presence check would falsify the claimed isolation. |

The 30 concrete previews produce 120 construction obligations with 100 verified and 20 rejected. The 20 refused commits repeat 80 construction queries. Under the exact admitted tuples, `(-2,-1,0)` produces `(-2,-1,0)` for the reference, `(-1,0)` for the missing leaf and `(-2,-1,-1)` for the wrong root. The [symbolic ledger](POB-005-TREE-ROTATION-01/symbolic.json.gz), [concrete ledger](POB-005-TREE-ROTATION-01/concrete.json.gz) and [audit totals](POB-005-TREE-ROTATION-01/summary.json) preserve the source, wire, decisions and counts. The outcomes are discrete, so the table provides their visual comparison.

## Limitations and traceability

The finite lane tests a typed constructor projection for the case's fixed shape. It depends on the reviewed package reader, the fixture's separate decoder, and the pinned trusted Z3 backend. The checker validates exact literal state predicates. Binding the copied input keys to the actual parameterized operation requires a supported composed extractor. The pinned implementation's `composed_construction` requires a closed literal with no parameters, consistent with all three observed symbolic refusals. An arbitrary recursive tree, a transfer of a nonempty middle subtree, heap ownership, native execution and a certified solver proof require separate evidence. The bounded result advances the open [corpus routing criterion](../../research-management/registry/stage-1.json). It carries no implementation or language decision.

## Reproduction and quality review

Set executable paths for the pinned server and Z3 and use the prepared shared libraries. Run from a checkout of the pinned baseline and point `study` to this fixture directory, which may be in a separate worktree.

```sh
for seed in 37 91; do
  for phase in symbolic concrete; do
    PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$phase" "$PWD" \
      "$LLMLANG_SERVER" "$Z3" > "/tmp/pob005-$phase-$seed.json" || exit 1
  done
done
for phase in symbolic concrete; do
  cmp "/tmp/pob005-$phase-37.json" "/tmp/pob005-$phase-91.json" || exit 1
  gzip -dc "$study/$phase.json.gz" | cmp - "/tmp/pob005-$phase-37.json" || exit 1
done
python3 -B "$study/audit.py" "$study/symbolic.json.gz" "$study/concrete.json.gz" | cmp - "$study/summary.json"
```

Self-reviewed Q1–Q5 against pinned sources, independently reconstructed trees, raw assertion bytes, required negative controls and the open symbolic route. Hosted Mermaid rendering and separate researcher review remain pending.
