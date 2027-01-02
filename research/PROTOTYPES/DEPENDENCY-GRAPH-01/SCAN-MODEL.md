# Offline replay of a typed SAT reply

This development adapter addresses the decoder step of the
[live acquisition prerequisite](../../formal-verification/RT-33/SMT-FIRST-BYTE-COMBINATION-01/LIVE-MODEL-PREREQUISITE.md).
It does not collect observations or change the study. A SAT label alone
cannot show that the same valuation satisfies the prefix and the path
failure. The adapter checks both with the existing joint evaluator.

```mermaid
flowchart LR
    A[Externally verified slot and session pins] --> C[Check receipt and transcript bytes]
    B[Untrusted SAT session] --> C
    C --> D[Compare lifted conditions to canonical v3]
    D --> E[Decode every declared value]
    E --> F[Evaluate ordered premises and violation together]
```

The first input is a prerequisite. A future independent reader must check
the registered manifest, request, SPG and workspace response including
the inspection digest, role and public binding. It must also verify session
order, process limits, clean exit and empty stderr. No such reader or
registered set of live pins is supplied here. Do not derive expected
identities from the candidate being checked.

In [scan_model.py](src/scan_model.py), pass that reader's exact slot
receipt bytes, canonical v3 bytes, conditions bytes and recorded session
digest to `replay_sat`, then the candidate slot, stdin and stdout bytes.
The receipt must identify the run, case, role, manifest, raw response
and inspection item. The digest binds length-delimited receipt, stdin
and stdout under a separate domain. It does not authenticate the caller.
The adapter requires LF framing, the existing two-assertion traversal
grammar and a single SAT reply. A witness only satisfies the supplied
violation. Failed replay cannot prove validity or discharge a check.

`decode_model` accepts literal Int, Bool and BV8 values and total
Int-indexed constant arrays with finite stores. Every write is checked,
including shadowed writes. Retain the original stdout for ordering.
The prototype uses the existing parser's 65,536-byte and 63-level limits
and caps decimal magnitudes at 256 digits. Larger inputs stay unresolved
even within the proposed process budget. Symbolic definitions, including
lambdas, require a separate semantics and are unsupported.

Run from this directory with
`python3 -B -m unittest tests.test_scan_model tests.test_joint_model tests.test_sequence_inspection`.
The [transport tests](tests/test_scan_model.py) use a hand-written
reply and retained assertions solely to test the API. They supply no
live evidence, general VCG correspondence or proof of decoder correctness.

At [the reviewed #1069 planner](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/src/server/sequence_proof.rs#L2835-L2849),
exact-body validation still precedes inspection and job creation uses
a fixed traversal. The [typed projection](https://github.com/aivibeflow/LLMLang/blob/4a8412d75a43851af5bbcf26f53114dfe1159cf2/draft/src/library/canonical_ast/verification_ir/terms/scan.rs)
supports comparison and return-offset changes. Its internal lowering takes
a stride, but the projector requires a unit-step measure and refuses the
validated positive-stride measure. See the [typed transport and owner
handoff](scan-wire/README.md). Ordinary planning and lowering must agree
with the validated source before the changed scans can supply independent
jobs. Keep acquisition deferred.
