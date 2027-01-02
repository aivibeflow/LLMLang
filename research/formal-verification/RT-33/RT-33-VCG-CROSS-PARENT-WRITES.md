# RT-33 — Ordered modular obligations across disjoint parent writes

- **Registry study** vcg-04-modular-generation, additional evidence for c3 and c4
- **Experiment** VCG-CROSS-PARENT-WRITES-01
- **Baseline** c884fbbabf09a6c7c5369a1b102600d2fe0a5e13
- **Server source** a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1
- **Evidence** Ordinary Toolchain, actual native state verification inputs, finite query interpretation, Lean kernel checks and published native execution
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)

## Question and source profile

Can the maintained native state generator keep local write obligations, enclosing per-write invariants, an independent frame claim and the enclosing exit obligation separate when two live mutable loans target disjoint parent components? Can the result distinguish a changed write path and a missing role? The [protocol](VCG-CROSS-PARENT-WRITES-01/protocol.json) records the falsifiers. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) found no reachable `44c90a9e` establishing their selection before measurement. The [maintained disjoint-parent fixture](../../../draft/build/server/tests/state_composition_target.py) supplies the initial two-parent loan pattern. This experiment adds a third parent projection, a per-write frame invariant over a separate root field, a source redirection and a structurally missing-row control. The earlier [projected-call study](RT-33-VCG-PROJECTED-CALL.md) covers ordered effects inside an exact callee with a separate observation boundary.

The outer record Owner contains three disjoint Parent projections, left, right and spare. All three use the same pinned Parent implementation with one I64 field, amount. Owner also has an I64 field stamp. The constructor initializes all three amounts to 0 and stamp to 7. An update takes two scalar mutable loans, then writes literal 2 through the right loan and literal 1 through the left loan. Owner requires left.amount ≤ right.amount and stamp = 7 at each write, and left.amount ≤ 1 at operation exit. Parent requires amount ≥ 0 on writes to that projection. Under this profile, the generator assumes all declared Owner and Parent invariants at entry. The exact [source bodies](VCG-CROSS-PARENT-WRITES-01/bodies.json) and the stored contracts, declared projections, exact source IDs, writes and roles in the capture are available for replay.

~~~mermaid
flowchart LR
    A["Stored Owner, Parent, rules and update body"] --> B["Resolve two borrowed field paths and ordered stores"]
    B --> C["Entry invariants and per-step symbolic state"]
    C --> D["Step 1: owner order, owner stamp, touched Parent"]
    C --> E["Step 2: owner order, owner stamp, touched Parent"]
    C --> F["Exit: enclosing result"]
    D --> G["Ordinary required publication check"]
    E --> G
    F --> G
    C --> H["Independent finite interpretation of actual SMT queries"]
    G --> I["Fresh catalog, ordinary build and execution of reference"]
~~~

The generator associates each write with its selected parent projection even though the three parents share one implementation hash. The stamp formula is byte-identical at both write boundaries. The checks still occupy two distinct ordinary rule-and-step roles. A final-state summary would miss the enclosing order violation from reordering. Unique SMT text alone would also lose the second stamp role.

## Results

| Source case | Exact selected write paths | Ordinary required disposition | Independent finite violations |
| --- | --- | --- | ---: |
| Reference | right.amount, left.amount | Seven verified rows, published | 0/15 for every row |
| Reordered | left.amount, right.amount | Enclosing order rejected at step 1, commit refused | 3/15 for enclosing order at step 1 |
| Redirected first loan | spare.amount, left.amount | Enclosing order rejected at step 2, commit refused | 3/15 for enclosing order at step 2 |
| Negative second store | right.amount, left.amount | Left parent nonnegativity rejected at step 2, commit refused | 15/15 for left parent at step 2 |

The other six rows remained verified for each rejected variant. The all-zero amounts entry with stamp 7 witnesses all three failures at their named step. In the first two failure cases, that step reaches left.amount = 1 and right.amount = 0. In the negative case it reaches left.amount = −1 and right.amount = 2. The redirected case changes only the first loan's source projection. It changes the step-1 parent scope to spare while preserving its rule and shared Parent implementation. Both published-reference exports were used after importing the exact published snapshot into a fresh catalog. The O0 and O3 x86-64 probes each observed (0, 0, 0, 7) followed by (1, 2, 0, 7), in left, right, spare, stamp order.

The [independent audit](VCG-CROSS-PARENT-WRITES-01/audit.py) decoded the stored body’s two loan and two store statements and the bound rule syntax, built a separate ordered field-update model, and checked the wire declarations, I64 bounds, entry condition and seven negated goals in each case. It checked all 128 points from four possible values per amount and two stamp values. Exactly 15 per source case satisfied the entry invariants, which is the denominator in the table. Each case had seven roles and six distinct negated goal inputs. The actual capture contains 32 selected SMT requests, with one entry request and seven goals per case, plus nine separate construction and compatibility requests for the reference. The recorded solver verdicts cover the symbolic queries over the full encoded I64 range. The finite comparison covers the declared 128 points.

The [Lean model](VCG-CROSS-PARENT-WRITES-01/Rules.lean) separately checked reference order, frame preservation, equality of the reordered final state, and the three counterexamples. Its order theorem uses Lean’s propext axiom, and the other five theorems report no axiom dependencies. The frame theorem preserves stamp and spare at both reference transitions in the model. The ordinary generator explicitly checks stamp at each write and does not emit a separate preservation rule for spare. The fresh native probe observes both fields at the final return only.

The isolated assembly probe derived the expected role set from the selected rules and the two ordered write targets. It refused when the otherwise verified reference omitted the first parent row. It also refused when that row retained its checked status and scope but named spare as its write footprint. The controls operated on detached copies of the ordinary rows and published no altered evidence. The receipt is evidence about local structural checks, while the changed source bodies exercise required production refusal.

## Reproduction and remaining scope

Use a Linux x86-64 checkout of the baseline with Python 3.12.14, the pinned server source and executable fingerprint in the receipts, Z3 4.13.3, Rust 1.85.1 and Lean 4.36.0 (611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9). Export the four executable paths as LLMLANG_SERVER, Z3, RUSTC and LEAN. The research runner compares maintained source blobs against the baseline and checks executable fingerprints. There is no change to the ordinary verifier, solver or package policy.

~~~sh
study=/path/to/VCG-CROSS-PARENT-WRITES-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$Z3" "$RUSTC" > "$out/raw-$seed.json"
    PYTHONHASHSEED=$seed python3 -B "$study/audit.py" "$out/raw-$seed.json" "$LEAN" > "$out/audit-$seed.json"
    python3 -B "$study/compare.py" "$out/raw-$seed.json" "$out/audit-$seed.json" "$study/raw-$seed.json" "$study/audit-$seed.json"
done
~~~

The [seed 37 capture](VCG-CROSS-PARENT-WRITES-01/raw-37.json) and [audit](VCG-CROSS-PARENT-WRITES-01/audit-37.json), and [seed 91 capture](VCG-CROSS-PARENT-WRITES-01/raw-91.json) and [audit](VCG-CROSS-PARENT-WRITES-01/audit-91.json) preserve complete ordinary inputs and results. The two runs produced the same selected source, wires, checks, export IDs, outputs and independent audit results. Fresh publication snapshot IDs differed between runs. The runner checked matching publication and cold import IDs within each run, and the comparison excludes only those run-specific IDs and the consequent different raw-receipt digests.

For c3, this checks generated production obligations for the specific two-loan disjoint-parent write profile. For c4, actual redirection changes the ordinary report and fails the required commit, and detached role omission and footprint relabeling fail local assembly. Both criteria remain open in the [registry](../../research-management/registry/stage-2.json) for the other dynamic frame and effect profiles and native loop and recursion termination obligations. A separate next production test would bind loop guards, body writes and ranks to ordinary stored source, then compare the generator’s progress and strict-decrease roles against an independent rule and refused changed rank. The current experiment does not exercise that production loop route, proof-certificate admission or a general source-to-VCG theorem. Trusted production components for the current result include the Toolchain resolver and parser, state extraction, SMT encoding, and Z3. The finite auditor and Lean model provide separate checks for the selected writes, admitted states and witnesses.
