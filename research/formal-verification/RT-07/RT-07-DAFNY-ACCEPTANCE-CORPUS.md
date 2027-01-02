# Dafny reference and fault corpus for P01–P05

[PLAN §2.6](../../../PLAN.md#dafny-language-and-verification-transfer-study-cross-cutting-stage-2) asks whether Dafny proof constructs can transfer to LLMLang with exact obligations and meaningful diagnostics. The [shared corpus](../../../plan-dafny.md#3-shared-acceptance-corpus) requires copying a slice, searching it, sorting a subrange, updating linked objects, and counting a tree. The [construct transfer study](RT-07-DAFNY-CONSTRUCT-TRANSFER-2026-11-25.md) compares the relevant language features. This experiment implements the five Dafny references and paired negative controls. A faulty implementation with the same contract that verifies, or a reference that cannot verify under a declared solver profile, limits the claimed reference coverage.

## Matched inputs and observation boundaries

Each method has a fixed specification. For each fault the runner changes one implementation statement in that method. The same archived Dafny distribution invokes two bundled Z3 versions. The runner checks the entire reference file, isolates each method to compare its reference and fault, and deletes selected proof-guidance assertions in two methods. The final dispositions are recorded with complete diagnostics. The source-level counterexamples in the ledger are hand-derived witness inputs. They describe actual differences implied by the changed statements. They were not extracted from Dafny models or measured by a runtime harness.

```mermaid
flowchart LR
  C["Fixed problem and contract"] --> R["Reference body"]
  C --> F["One mutated statement"]
  R --> G["Selected proof assertions removed"]
  R --> V["Dafny, Boogie and pinned Z3"]
  F --> V
  G --> V
  V --> O["Record acceptance, diagnostic or incomplete check"]
  C --> M["Separate LLMLang subject and correspondence scope"]
```

The reference uses mathematical Dafny integers for data and bounds, sequential heap execution, and ordinary heap object identity. A mutable array is framed at both object and final subrange levels. Linked objects must meet the explicit symmetry precondition and the three named references must be pairwise distinct. The tree has a finite inductive datatype with no cycles or shared mutable references. Its result has a checked mathematical refinement to the unsigned 64-bit range. The proof assumes the result fits in that range at entry. Native machine arithmetic, allocation, stack limits, ABI correspondence and concurrent access require their own evidence.

| Case | Reference semantics and proof guidance | Deliberate fault and first distinct diagnostic | LLMLang transfer boundary |
| --- | --- | --- | --- |
| P01 copy | Snapshot the source before writing, including overlap and zero length. The loop preserves the destination prefix already copied and both outside intervals. It decreases by the remaining length. | Write the next slot. Dafny reports bounds and invariant failures. A three-element witness also loses the correct destination and changes an outside value. | Existing candidate SPG mapping covers these obligations and concrete ordered array accesses. Production generalized frame and lowering correspondence remain open. [Copy and frame mapping](../../semantic-representation/RT-05/RT-05-DAFNY-SPG-COPY-FRAME-2026-11-25.md) |
| P02 binary search | Sortedness and exclusion of discarded indices imply correctness and absence, including duplicates and empty input. A shrinking half-open interval proves progress. Dafny also accepts the reference without two local sortedness instantiations. | Reuse the midpoint as the lower bound. The interval measure fails to decrease for a single smaller element. | The candidate [typed loop study](RT-07-DAFNY-SYNTAX-AND-INVARIANT-RECEIPTS-2026-11-25.md) establishes an affine measure and invariant example. Sorted slice quantification and native index arithmetic remain open for this corpus case. |
| P03 sort | In-place selection sort over any admitted subrange, including duplicates. Inductive invariants retain sorted prefix, order across the prefix boundary, multiset equality and outside values. The inner loop finds a minimum, and both loops terminate. | Copy the smaller value into both swap positions. The multiplicity assertion fails even on a sorted result. | Quantified ordering, multiplicity and per-slice framing need an exact typed encoding and checker. Removing one redundant multiset guidance assertion still verifies under isolated assertion batches. |
| P04 links | Join an open successor endpoint to an open predecessor endpoint. Local validity requires reciprocal links. Preserve the other fields and the named unrelated object's state and validity. | Leave the successor's predecessor unset. The reciprocal postcondition fails. | A local field frame is expressible as a candidate effect. This simultaneous two-node validity check has no matched LLMLang proof here. General aliases, ownership, acyclicity and interleavings remain separate. |
| P05 count | The specification gives the recursive mathematical count. Strict structural descent is checked on both subtrees. The explicit bound and checked conversion establish the modeled result range. | Count the left subtree twice. Dafny rejects the exact result and the supporting range proof. | A typed structural decrease and exact output relation need a source correspondence proof. A verified mathematical count does not establish machine stack sufficiency. |

## Observations and recommendation

Both solver profiles accept the complete reference, isolate and accept all five correct methods, and reject all five faults. They also accept both guidance deletions. This yields 26 invocations, with 16 successful and ten refuting invocations. The complete run reports 149 verification units per solver. These units are assertion batches, not method or corpus counts. Selection sort uses `{:isolate_assertions}`, accounting for 138 units in its reference check. During setup, the same sort verified under bundled Z3 4.12.1 as one method batch, while Z3 4.14.1 hit the 20-second limit. The retained ledger and reproducible comparison specify the isolated configuration. Timing and resource comparisons across batching policies were not measured.

These cases support Dafny as a reference for readable, explicit premises, frame predicates, termination and bounded result types. Its syntax can be an adapter target when the translation maps the exact graph, observations, clauses, and checker dependencies. Results for P02–P05 apply to the Dafny sources alone. They cannot establish that an LLMLang frontend, proof backend or native executable preserves the same semantics. That would require a separately checked correspondence and equivalent fault rejection across both routes. The matched agent and human comparisons remain unmeasured. This run has no matched model trial setup with independently pinned model, prompt and tools.

The [typed native follow-up](RT-07-DAFNY-NATIVE-TRANSFER.md) records actual compiled subjects and matching fault mechanisms for all five cases. It keeps the Dafny verifier outcomes separate from the native Toolchain assumptions and independent tests.

## Reproduce

The [source](DAFNY-ACCEPTANCE-01/Cases.dfy), [runner](DAFNY-ACCEPTANCE-01/run.py), and [receipt](DAFNY-ACCEPTANCE-01/evidence.json) bind the Git baseline, CPython 3.12.14, verifier assemblies, both solver digests and invocation settings. Use the official Ubuntu x64 archive for Dafny 4.11.0, SHA-256 `a46a9ff7cdd720f7955854c78e95df13f4cfe6b80691b05f8654fe19e8267179`. The runner uses one worker and a 20-second limit on each verification batch. The fixture is restricted to the exact declared Dafny semantics and one changed implementation statement per fault. Any solver timeout must be treated as an incomplete check.

```sh
fixture=research/formal-verification/RT-07/DAFNY-ACCEPTANCE-01
python3 -B "$fixture/run.py" "$DAFNY" > /tmp/llmlang-dafny-acceptance.json
cmp "$fixture/evidence.json" /tmp/llmlang-dafny-acceptance.json
```

[Official Dafny release](https://github.com/dafny-lang/dafny/releases/tag/v4.11.0)
