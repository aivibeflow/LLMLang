# RT-07 — Axiom checks for the executable Logos binding

**Study** `certificate-source-correspondence/c4` · LOGOS-BINDING-GATE-01 · 2026-12-25

**Status** Partial. Local compiled and executable evidence for SCW-34 and SCW-39–41. No change to product admission or trust policy.

## Question and limits

Can a local audit distinguish the Lean proof of what the binding accepted from the upstream claim that accepted proofs imply unsatisfiability? The [protocol](LOGOS-BINDING-GATE-01/protocol.md) was published and verified on the isolated branch at `359c01c5a55505c6cac0c2972d142995a406aa04` before collection. Inputs come from `fc466d203ee400e5f3d482fa11819860e5d53777` and the pinned [Logos checkout](https://github.com/cvc5/logos/tree/cf18742973861b3718d04c5f25775448098ff474). This experiment uses the top-level [binding modules](../../PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/) with Lean 4.36.0. The upstream-model subtree and the 4.34.0 rule build belong to the [earlier whole-verdict proof](RT-07-LOGOS-VERDICT-PROOF-2026-11-25.md).

A missing source theorem, an unexpected axiom, an accepted negative control or a failed executable would refute the corresponding local check. The selected comparison permits only propext, Classical.choice and Quot.sound. This is an experimental policy under [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Local proof and executable observations

The [runner](LOGOS-BINDING-GATE-01/run.py) compiled 42 modules from source in dependency order, with warnings promoted to errors. It ran seven main functions. [First receipt](LOGOS-BINDING-GATE-01/run-1.json.gz) and [second receipt](LOGOS-BINDING-GATE-01/run-2.json.gz) agree byte for byte. One early development probe requested SourceSyntax before its object was built and returned unknown module. Both complete audits waited for all build outputs.

| Observation | Result |
|---|---|
| Compiled declarations | The [Lean reader](LOGOS-BINDING-GATE-01/dependencies.lean.in) selected theorem and axiom declarations by actual defining module, including generated theorems. It found 1,185 theorem declarations across 29 modules and no local axiom declarations. The source audit matched all 177 lines beginning with theorem or private theorem by module and name suffix. |
| Reachable axioms | 571 theorem declarations used none. Overlapping counts were 614 using propext, 358 using Quot.sound and 302 using Classical.choice. No other axiom appeared. |
| Negative controls | Both sorry and admit failed compilation. A local axiom and a native_decide theorem each compiled separately. The environment audit refused both, including the generated native axiom reachable from the latter theorem. |
| Executables | All seven passed. The scalar comparison reported 1,536 expression evaluations, 64 integer-factor pairs and 32 Boolean-factor pairs. The source envelope, parser, CPC alias, source refutation, wire and symbolic certificate entry points exercised the actual binding. The symbolic entry received the archived absolute SMT input and cvc5 proof. |

The [independent reader](LOGOS-BINDING-GATE-01/check.py) derives the module, import and main roster from pinned source, checks tool and runtime digests, reconstructs the allowed dependency set, and refuses a lost module, changed test result, foreign dependency, stale Logos revision or changed native control. The [summary](LOGOS-BINDING-GATE-01/summary.json) gives the names and counts. Shared dependencies include Lean's own environment and axiom collector, the cached runtime objects and Python. This check does not independently verify the Lean kernel or all executable semantics.

## Why the full verdict remains conditional

[CheckedRefutation.ordinaryVerdict](../../PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/SourceWireRefutation.lean), [BoundCertificate.ordinary_correct](../../PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/SymbolicCpcCertificate.lean) and [correctVerdict_conditions](../../PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/LogosVerdictConditions.lean) connect acceptance to the actual runtime verdict or its checks. Concluding semantic unsatisfiability requires the upstream proof about those checks and accurate binding of the parsed assumptions to the source.

The new reader also compared the pinned API source and all 194 origin module source digests against the [compiled origin archive](RT-07-LOGOS-NATIVE-AXIOM-ORIGINS.md). It checked the module prefix and counts for all 2,118 archived native dependencies. The historical correct___logos_verdict and correct___logos_check_proof closure still fails the three-axiom comparison. These counts come from the historical 4.34.0 environment. This run had the 4.36.0 runtime and lacked that separately compiled ApiCorrect object. It did not rebuild the full rule tree or discharge those native computations.

The [SCW checklist](RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md) remains open. The next acceptance test needs the distinct upstream proof build and an approved disposition or independently checked replacements for those dependencies, an explicit case-by-case check of the SCW-35–38 adversarial roster, and a dedicated pinned CI run with published receipts. A local run gives no hosted CI result. The research branch contains no workflow edits.

## Reproduction

Use CPython 3.12.14. Set LEAN to the executable at Lean commit `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` and CPC to the clean pinned Logos checkout with its Lean 4.36.0 runtime objects under .lake/build/lib/lean. The receipts include object hashes. Each process has a 300-second limit and one Lean worker. Both runs completed without dropping modules or executable failures.

~~~sh
set -eu
s=research/formal-verification/RT-07/LOGOS-BINDING-GATE-01
out=$(mktemp -d)
for i in 1 2; do
  python3 -B "$s/run.py" "$out/$i"
  python3 -B "$s/run.py" "$out/$i" audit
  gzip -n -c "$out/$i/receipt.json" > "$out/run-$i.json.gz"
done
python3 -B "$s/check.py" "$out/run-1.json.gz" "$out/run-2.json.gz" > "$out/summary.json"
cmp "$s/summary.json" "$out/summary.json"
~~~
