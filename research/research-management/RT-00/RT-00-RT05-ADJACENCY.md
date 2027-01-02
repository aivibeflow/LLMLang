# RT-00 residual public interface and typed identity relationships

**Study** `corpus-reconciliation/c5` · **Experiment** `RT05-ADJACENCY-01` · **Updated** 2026-12-20.

**Status** Partial.

**Baseline** `9d503e45c4fcd05840e1948ef548401c15127a6b` for applicability and `c85c8a892d035670601ee456259013083dc5a555` for frozen cues.

## Problem, prior evidence and comparison alternatives

Public-interface evidence can refer to source conformance, a selected implementation, target ABI, exact stored bytes or an action's consumed dependencies. These are different subjects even when reports use a common type or operation name. This review resolves the remaining frozen links with one report directly under RT-05 and its counterpart directly under RT-05, RT-06, RT-09 or RT-32. The named counterpart directions cover dependency interpretation, target representation and proof translation. An adjacency-only cue in the frozen queue lacks an explicit conflict or replacement cue. [Prior RT-07 partition](RT-00-RT07-ADJACENCY.md) · [Preregistration](RT05-ADJACENCY-01/protocol.json)

## Scope and method

The exact selection resolves eleven of the predecessor's 340 residual pairs. Each of the 15 distinct endpoint reports retains a Git identity for the frozen and applicability revisions. Each selected pair has an original cue and both exact current claim coordinates. The readings classify six complementary boundaries and five evidence extensions. The remaining 329 pairs retain their original ordinals. [Readings and falsifiers](RT05-ADJACENCY-01/review.tsv) · [Exact source and result ledger](RT05-ADJACENCY-01/evidence.json)

~~~mermaid
flowchart LR
    A["340 frozen residual relationships"] --> B["11 links from RT-05 to named counterparts"]
    A --> C["329 retained for separate review"]
    B --> D["Recompute body, refinement and selection checks"]
    B --> E["Recompute exact byte and action observations"]
    B --> F["Check frozen source and accepted ADR boundaries"]
    D --> G["Exact evidence and missing guarantees by pair"]
    E --> G
    F --> G
~~~

The flow ties the fixed source selection to three independent evidence checks. Scope counts track the dimensions reviewed. The underlying decisions and exact profiles determine which claim can transfer.

## Findings and independent checks

| Pair boundary | Independently reproduced evidence | Claim and residual scope |
| --- | --- | --- |
| Direct public body versus separate body and refinement | Recomputed 45 verdicts over 15 fixtures. Of eight direct public passes, five fail the stronger combination. Rebuilt all 42 exact body/refinement subject-and-key pairs across six property dimensions and matched their 84 dispositions. | A direct check can admit a conforming body that does not establish its independently published claim. Missing observations and a refuted required coverage obligation have different dispositions. |
| Exact provider binding and target invocation | Reproduced 42 interpreted observation slots across two surfaces, comprising 36 completed and six unobserved results. All 21 judgments agree. Changed selection preserves the operation caller body. The exact pinned direct call retains its original callee. Recomputed 60 candidate binding cases, including an abstract operation result that stays selected after a foreign ABI mismatch withholds invocation. | Candidate fixture selection uses its exact declared subjects. The evidence leaves real layout, ownership, authority and safe foreign execution to their separate profiles. |
| Signed I64 versus general canonical representations | Recomputed the exact I64 envelopes and observed-decoder metrics across 905 adapter rows and joined the Lean receipt to the exact native artifact with 181 checked equalities. Independently decoded and re-encoded 374 CBOR/legacy pairs and refused all ten archived invalid inputs. The CBOR total is 18,209 bytes against 25,565 legacy bytes for the same corpus. | Fixed-width signed encoding and candidate CBOR typed representation are different scopes from production repository bytes. The default Number route changes 56 of 172 accepted I64 inputs before identity derivation. A value-preserving codec migration changes the exact preimage and does not establish evidence applicability under the new profile. |
| Projection, action closure and client lookup | Recomputed the 2,016 unordered profile pairs from archived observations and keys, then independently derived all 8,128 closure-pair outcomes from the actually consumed coordinates. Their ordered transcript digest agrees. Using the execution key for verification or audit yields 576 and 512 stale decisions respectively. Omitting a consumed note creates 256 stale execution decisions. | Reuse is scoped to action identity and its observation. A negative scoped lookup or reverse-index completeness record is a separate condition. The paired RT-06 single-stage lookup evidence leaves the proposed public-name plus provider selection integration unmeasured. |

The oracle uses declared outcome sets, direct scalar and ordered-trace evaluation, an independent bounded encoding reader/writer, and finite equality partitions. It never imports the prior runner implementations. The QF_LIA or other proof backend is not exercised by these fixture checks. The I64 arithmetic-model receipt binds exactly to the original native ledger and does not authenticate a new source or compiler. The byte result checks functional serialization only. [Independent calculations](RT05-ADJACENCY-01/oracle.py) · [Public observed SPG](../../semantic-representation/RT-05/PUBLIC-INTERFACE-SPG-OBSERVATION-PILOT-2026-11-24.md) · [Signed I64 archive model](../../formal-verification/RT-32/RT-32-SIGNED-I64-BYTE-KERNEL-2026-11-25.md) · [Dependency roles](../../semantic-representation/RT-06/RT-06-DEPENDENCY-ROLE-CLOSURE-2026-11-25.md)

## Applicability, negative controls and limitations

The one changed report blob is the RT-06 dependency index. Its current terminology paragraph attributes the old `ImpHash` spelling question to the earlier plan and points to the maintained `ImplHash` identity. Comparing exact report lines locates that sole edit. The evidence scope and proposed public-interface follow-up remain identical. A missing or mismatched reverse-index receipt still does not establish an empty caller set. [Dependency index](../../semantic-representation/RT-06/SEMANTIC-DEPENDENCY-INDEX.md#13-snapshot-scoped-reverse-query-completeness-binding)

## Decision boundary and traceability

The accepted ADRs supply exact concrete binding and target-specific native interoperability, the established package dump profile, and ownership of the canonical verification IR and condition generator. The finite research candidate for provider refinement and scoped lookup does not change these accepted boundaries. The current ledger retains decision text and Git identities for all four ADRs. General source-to-VC correspondence, two-stage dependency completeness, runtime ABI and trust acceptance, and applicability of evidence across mutually different serializations remain unresolved for the named limited comparisons. Criterion `c5` stays open for those limits, the other 329 residual pairs and the earlier citation, translation and upstream gaps. [ADR-019](../../../draft/adr/019-bidirectional-native-library-abi.md) · [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) · [ADR-030](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md) · [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) · [Stage 0 registry](../registry/stage-0.json)

## Reproduction and review

Use Git 2.56.1 and CPython 3.12.14 from a checkout with the named committed objects. The runner reads exact byte identities directly from Git and independently recomputes the fixed categorical results without network access. Both seeds exited zero and produced the exact retained ledger.

~~~sh
study=research/research-management/RT-00/RT05-ADJACENCY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$out/$seed.json" "$study/evidence.json" || exit 1
done
~~~

Q1 traceability, Q2 method, Q3 evidence classification, Q4 falsifiers and Q5 decision scope pass for the named review. The independent calculations share the published finite contracts, observations and representation model. No new native compiler or kernel replay was needed for the cited checks. Hosted rendering and new external review remain pending. No specification change is proposed.
