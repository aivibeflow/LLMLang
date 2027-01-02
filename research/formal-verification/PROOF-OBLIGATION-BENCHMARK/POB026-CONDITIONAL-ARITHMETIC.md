# POB-026 — Conditional two-bit arithmetic through the ordinary Toolchain

**Status:** Exact legacy source verification and finite hosted corroboration for one benchmark case. Wider corpus routing remains open.

**Baseline:** LLMLang `4e70cf996ef4598521c62f59b98af55f22967a6c`. The prepared server is from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`.

**Evidence type:** Executable, scoped legacy verifier verdicts, and complete finite oracle for the benchmark carrier.

**Fixture:** [Frozen protocol, scalar bodies, actual Boogie inputs and replay](POB026-CONDITIONAL-ARITHMETIC-01/).

**Tool versions:** LLMLang 2.5.8.1.1, Boogie 3.5.5, Z3 4.13.3, Rust 1.85.1, Python 3.12.14 and GNU Binutils 2.44. [Exact recorded tool identities](POB026-CONDITIONAL-ARITHMETIC-01/evidence.json).

**Expected output:** Both correct bodies pass the exact conditional source contract. The drop-operand body fails under both obligations and passes under the range-only contract. Widening the public input domain alone fails refinement. Both ordinary exported implementations agree with all 16 independent carrier observations.

## Problem and hypotheses

[POB-026](cases/POB-026.json) asks for unsigned two-bit addition to return the exact mathematical sum **if** that sum is representable. Its proof structure requires that the result is representable (O1) and equals the exact sum (O2). Checking only range could accept a faulty result that happens to fit. Dropping the sum admission from the caller's contract could also claim values beyond the provider's proved applicability. This experiment distinguishes the two failures in the normal Toolchain, then checks separately what the same accepted implementations do on all 16 finite machine-operand pairs. [The protocol and falsifiers](POB026-CONDITIONAL-ARITHMETIC-01/protocol.json) were fixed at 2026-12-20 01:05:48 UTC before verification. The protocol SHA-256 begins `92538f75845f`.

## Prior art

[The benchmark oracle](composed_oracles.py) already separates admitted inputs, result range and equality, and the [coverage matrix](COVERAGE-MATRIX.md) records the two-bit conditional scope. It does not establish routing to the ordinary resolved Toolchain from that fixture. [POB-012](POB012-FOUR-BIT-ROUTING.md) tested a different contract. It required an overflow outcome for the entire four-bit domain. Here, the exactness contract quantifies only over the admitted sum domain and leaves the modulo result outside it to a separate observation. [The experiment protocol](EXPERIMENT-PROTOCOL.md) calls for these evidence scopes and the controls that distinguish conditional success from invalid promotion.

## Formal model and assumptions

The source takes `I64` operands representing unsigned values (a,b \in \{0,1,2,3\}). The required and public source predicates include the finite operand bounds and the admission predicate (a+b \le 3). The normal result must satisfy independently recorded O1, (0\le r\le 3), and O2, (r=a+b). Both use safe integer arithmetic on the bounded fixtures. The reference computes a widened sum then reduces by four when necessary. The alternative advances one unit at a time, normalizing after each of up to three increments. Only admitted inputs contribute to the exactness verifier comparison. The six other carrier pairs independently observe (r=(a+b)\bmod 4). This encoding introduces neither a primitive unsigned two-bit type nor a general language policy for overflowing inputs.

```mermaid
flowchart LR
  S["Exact bodies, O1 and O2, and explicit admission"] --> V["Ordinary body and public refinement checks"]
  V --> P["Publish accepted reference and alternative"]
  V --> F["Reject wrong value or too-wide public domain"]
  P --> N["One O3 artifact, two C exports"]
  O["Independent integer and modulo oracle"] --> N
  O --> F
  N --> A["10 admitted and 6 outside observations per export"]
```

The body and public checks test different claims. The body check starts on the provider's admitted inputs and establishes its result predicates. Public refinement checks that a caller paying the public precondition receives those promises from that provider. Native replay compares actual outputs only in the designated finite carrier.

## Experiments and method

The [runner](POB026-CONDITIONAL-ARITHMETIC-01/check.py) uses ordinary MCP authoring, verification, publication and build. It checks exact stored canonical bodies, API bindings, and provided/public rule sets, links solver procedure identities back to the resolved source graph, and captures actual Boogie submissions. It verifies that the sum premise occurs in the selected body procedure header and is omitted only from the widened public refinement header. For that case, the already present reference binding can yield a second procedure for the same implementation. The report selects the intended public contract alias and preserves the other check. Positive inhabited-domain witnesses are also checked against the finite oracle.

The independent Python oracle uses mathematical integer sum, set membership and remainder rather than either candidate's branch or quotient-based implementation. Both positive implementations share a single standard hosted Linux x86-64 O3 C-shared ELF. The runner matches each ABI export to the exact source implementation in generated Rust and records the compiler input, arguments and ELF identity. No rejected contract subject is built.

### Reproduction

Use the pinned server and [ordinary verifier environment](TOOLCHAIN-ROUTING.md#reproduction-and-result-counts), then run from the repository root. The experiment requires one temporary shared object per run. The two seeds below are serial.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB026-CONDITIONAL-ARITHMETIC-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" \
    --rustc "$RUSTC_BIN" --capture "$out/captured-$seed" > "$out/$seed.json" || exit 1
  diff -qr "$study/captured" "$out/captured-$seed" || exit 1
done
cmp "$out/37.json" "$out/91.json"
python3 "$study/chart.py"
```

## Results and evidence classification

| Exact subject | Body | Public refinement | Publication / finite result |
| --- | --- | --- | --- |
| Reference and repeated increments, both O1 and O2 | Verified | Verified | Both publish. Each matches 10 admitted exact sums and 6 separately observed modulo results. |
| Drop second operand under both obligations | Rejected | Verified | Refused. At `(0,1)`, result 0 satisfies O1 and violates O2. Independent enumeration finds six admitted O2 counterexamples. |
| Same drop-operand source, O1 only | Verified | Verified | Publishes under its narrower result guarantee. The contract identity differs. |
| Original reference, public admits all operand pairs | Verified | Rejected | Refused. At `(1,3)`, sum 4 satisfies public operand bounds but violates the unchanged provider admission. |

The [reference and alternative submission](POB026-CONDITIONAL-ARITHMETIC-01/captured/accepted.bpl), [body control](POB026-CONDITIONAL-ARITHMETIC-01/captured/drop_operand.bpl), [O1-only control](POB026-CONDITIONAL-ARITHMETIC-01/captured/range_only.bpl), and [public-domain control](POB026-CONDITIONAL-ARITHMETIC-01/captured/wider_public.bpl) retain exact submitted inputs. The drop-operand witness is a confirmed-source body failure. The widened-domain witness is a confirmed-contract comparison, since the provider never promised exact addition on that input. The independently computed witnesses and the complete bounded output table appear in the [receipt](POB026-CONDITIONAL-ARITHMETIC-01/evidence.json). [The carrier chart](POB026-CONDITIONAL-ARITHMETIC-01/domain.svg) labels exact admitted observations separately from outside-assumption results. The ordinary artifact itself reports `unchecked`.

Independent seeded runs produced identical complete ledgers, all four submitted Boogie files and the complete O3 ELF identity. The [repeat-run receipt](POB026-CONDITIONAL-ARITHMETIC-01/reproduction.json) binds these outputs.

## Limitations

These are legacy source-verifier verdicts and observations on one exact hosted output. The test does not check proof certificates, derive exhaustive language-level obligation enumeration, or prove translation to the artifact. The entire 16-pair mathematical carrier was enumerated, but the I64 representation and scalar adapter remain specific to this fixture. Neither a source pass nor a modulo result establishes a contract outside the explicit assumption. No performance timing, Mermaid rendering or independent reviewer sign-off was measured.

## Decision boundary

Record a measured ordinary route for POB-026, FORM-02 and DOMAIN-01 in this declared scope. The exactness claim depends on the sum precondition, and the valid outside probes retain a separate evidence class. This does not close [corpus routing](../../research-management/registry/stage-1.json) for other required contracts, source constructs or evidence modes.

## Draft impact and traceability

The experiment edits no draft semantics, accepted decision, or required verification gate. It preserves the distinctions between source, submitted obligations, verdicts and executable behavior required by [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md). The existing Boogie/Z3 route is a measured legacy dependency. The result does not alter the independently checked evidence boundary in [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
