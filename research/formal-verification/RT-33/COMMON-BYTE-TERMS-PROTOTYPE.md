# RT-33 common byte terms · Inspection prototype

The [historical proposal](FIRST-BYTE-TYPED-PROFILE-PROPOSAL.md) discussed
a separate traversal language. The accepted [ADR-082](https://github.com/aivibeflow/LLMLang/blob/96bf469d0cd55a5414697868245ae7d157485704/draft/adr/082-native-verification-ir-and-vcg.md#common-typed-grammar-for-byte-traversal)
and [RFC](https://github.com/aivibeflow/LLMLang/blob/96bf469d0cd55a5414697868245ae7d157485704/draft/RFC.md#common-typed-grammar-for-byte-traversal)
extend the common term grammar. This [study](../../research-management/registry/stage-2.json)
reference for `smt-20-31-theory-combination` changes no evidence or verdict.

At [2f03aa28](https://github.com/aivibeflow/LLMLang/commit/2f03aa28e6963e6e6bf0e966c0dda6f72aca39ca)
the [shared validator](../../PROTOTYPES/DEPENDENCY-GRAPH-01/src/qf_lia_ir.py)
defaults to scalar v2. The [v3 observation](../../PROTOTYPES/DEPENDENCY-GRAPH-01/src/obligation_ir.py)
uses BV8, total integer-indexed arrays and a prefix binder local to its body.
The [scan constructor](../../PROTOTYPES/DEPENDENCY-GRAPH-01/src/byte_scan.py)
keeps source bounds, observation count, cursor and progress claims explicit.
[Inspection](../../PROTOTYPES/DEPENDENCY-GRAPH-01/src/sequence_inspection.py)
compares the pinned archive with reconstructed terms and binds the role,
version and query identity. This research prototype has no production
admission authority. It establishes neither live source correspondence
nor a checked proof.

From `research/PROTOTYPES/DEPENDENCY-GRAPH-01`, the development check
`python3 -B -m unittest tests.test_sequence_inspection tests.test_qf_lia_profile tests.test_typed_ir`
passed 46 tests. The [inspection regression](../../PROTOTYPES/DEPENDENCY-GRAPH-01/tests/test_sequence_inspection.py)
matched the [retained groundings](SMT-FIRST-BYTE-COMBINATION-01/evidence.json)
for all 75 rows in each of four cases. These are 300 archived comparisons,
with no new collection or inference about arbitrary lengths. Criteria c3
and c4 remain open.
