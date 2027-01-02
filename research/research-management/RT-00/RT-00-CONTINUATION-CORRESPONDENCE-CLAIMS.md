# RT-00 — Independent audit of six correspondence claims

[PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules) calls for checking whether material claims are supported at their stated scope. The [previous cohort](RT-00-NATIVE-COMPARATIVE-CLAIMS.md) independently calculated denominators and checked exact artifacts for eight studies. This audit covers six different, recent results at `2ec54cb6db1f4836550abecddcc36b71593a13de`. It is targeted at material comparisons where it is easy to confuse matching observations, typed source identity and a checked correspondence theorem.

## Audit method

The auditor reads only the pinned Git objects. It compares exact saved inputs and independently reconstructs observations where the original study saved sufficient data. It uses prefix-set membership for cache matches, arithmetic inequalities for ledger outcomes, and partial-order conditions on the scheduler transcript. For the two proof bindings it checks subject identity across the original Toolchain receipt and the generated Lean source. The table states the boundary of every check.

```mermaid
flowchart LR
    A["Pinned reports, exact subjects and archived observations"] --> B["Independent arithmetic, prefix-set and order checks"]
    A --> C["Exact proof-input and subject binding checks"]
    B --> D["Record result and counterexample condition"]
    C --> D
    D --> E["Assess only the claim at its recorded scope"]
```

The diagram separates recomputing a published numerical outcome from inspecting a published binding. The former re-derives part of the result from the observed inputs. The latter checks that a cited theorem instance refers to the exact subject recorded by the authoring experiment. A fresh solver, compiler or proof-kernel run remains distinct from both.

| Claim | Independent check | Falsifier and remaining scope |
| --- | --- | --- |
| The SGLang and vLLM lower-level prefix lookups agree across the finite cache cases. | Recompute all 23,814 prefix matches independently using possible stored page lengths. Restrict the vLLM manager to the lengths below the final query token and count 414 shortened observations. | A different hit length on any tuple would falsify the scoped claim. Serving latency and live hit accounting remain unmeasured. [Cache structures](../../language-design/RT-01/RT-01-ENGINE-CACHE-STRUCTURES.md) |
| T51 preserves serial receipt results on the recorded overlap schedules. | Calculate the candidate balances for every command order and independently replay the error precedence. Compare all 9,216 receipts from 4,608 histories, including stable first-receipt data. | A receipt inconsistent with the committed predecessor or an out-of-order revision would falsify the recorded claim. This arithmetic recheck does not rerun the lock or reader observations. [Overlapping writers](../../language-design/RT-01/RT-01-T51-OVERLAPPING-WRITERS.md) |
| T33 keeps the stale registration from advancing the next interval in the stated threaded fixture. | Check all 72 scheduling keys and the relative positions of obsolete signal, valid signal, third poll, drop and readiness. Reconstruct the exact stdout digest. | A third poll before the valid second-interval signal or a missed grid entry would falsify the claim. Other dispatches and uncaptured interleavings remain open. [Threaded wakes](../../language-design/RT-01/RT-01-T33-THREADED-WAKE.md) |
| The six full-domain scalar replays preserve the captured body commands. | Compare the unmodified source commands in all 15 procedures and recompute 986 native result rows. Check the six verified and nine negative recorded outcomes against their procedure identities. | A changed command body, extra discarded obligation or wrong arithmetic output would invalidate the corresponding result. This check does not rerun Boogie or generalize to all source lowering. [Full-range I64](../../formal-verification/RT-33/RT-33-SCALAR-WIDE-CORRESPONDENCE.md) |
| The T42 operational theorem instances use the two archived typed copy subjects. | Match both explicit source-body digests, implementation and signature identities, contracts, displacement and generated Lean bytes. | Any differing subject, memory premise or source body requires a new applicability check. This identity comparison does not prove that the recognizer implements general LLMLang semantics. [T42 operational copy](../../language-design/RT-01/RT-01-T42-OPERATIONAL-COPY.md) |
| The P05 flat-memory theorem instances use the exact archived recursive subjects. | Match both implementation identities and self-callee edges, the contract pins, typed-content hashes and production conditional dispositions. Check the generated Lean source digest. | A changed resolved callee, contract or proof input invalidates this identity claim. Mathematical arena invariants remain conditional on the declared representation and memory premises. [P05 flat arena](../../formal-verification/RT-07/RT-07-DAFNY-P05-ARENA-PROOF.md) |

## Reproduction and applicability

The [checker](CONTINUATION-CORRESPONDENCE-CLAIMS-01/check.py) and [machine receipt](CONTINUATION-CORRESPONDENCE-CLAIMS-01/evidence.json) preserve exact input paths and digests. CPython 3.12.14 with Git 2.56.1 reproduces the receipt at seeds 37 and 91. The study uses the pinned raw observations, generated proof text and separately written validation logic. It covers six selected claims and their listed controls. An exhaustive review of all material corpus claims and independent human review remain open. No language or process decision is adopted. Mermaid source was checked against the paths in the validator. Hosted rendering was not exercised.

```sh
p=research/research-management/RT-00/CONTINUATION-CORRESPONDENCE-CLAIMS-01
PYTHONHASHSEED=37 python3 -B "$p/check.py" > /tmp/llmlang-correspondence-claims.json
cmp "$p/evidence.json" /tmp/llmlang-correspondence-claims.json
```
