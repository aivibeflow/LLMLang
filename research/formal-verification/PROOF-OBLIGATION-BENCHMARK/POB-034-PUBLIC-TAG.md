# POB-034 — Fail-closed public-tag policy in the finite model

- **Registry study** — `contract-corpus-routing`, criterion `c3`
- **Benchmark** — [POB-034](cases/POB-034.json), scoped O1 and O2 comparison
- **Local ID** — `POB-034-PUBLIC-TAG`
- **Baseline** — `5fb4f3ea766b5b384d91bc225578654c20e08627`
- **Evidence** — Ordinary finite source verification, exact backend inputs, required publication and native scalar values
- **Decision status** — Exploratory
- **Updated** — 2026-12-20

## Question and scope

This experiment checks a pure function over public integer labels and
a simulated public counter. The function returns two independently
observable projections, a permit bit and the resulting counter value.
No resource or service is guarded by either value. The reproduced
part of [POB-034](cases/POB-034.json) concerns three old counter values
(0, 1 and 2), with checking enabled and a public tag of either zero
or one. Under that assumption, tag one permits the simulated
increment, and tag zero preserves the counter.

The original benchmark calls the check-disabled cases outside its
admission assumption. The two tested policies explicitly refuse them
and preserve the input counter. The new refuse-all control also
preserves all values, including the deliberately permitted inert
branch. This gives a negative test of policy completeness while
preserving the refusal property. The original grant-all mutation
remains historical benchmark evidence. It is excluded from this
study's authoring, proofs and executions. Actual capability transfer,
resource isolation and policy integration are outside this study.

The initial Boolean domain contains 12 input triples per variant,
including six admitted and six outside. The reviewed exact public
label sources extend both checking and tag inputs to {-1, 0, 1, 2}.
For each variant, the extension adds 36 triples with at least one
unknown label. Both policies explicitly recognize the single
authorized pair `checked=1, tag=1`. The two source forms visit
different branch structures but compute the same projections.

```mermaid
flowchart LR
    A["Public checked label, public tag, old counter"] --> B{"Both labels are exactly 1?"}
    B -->|Yes| C["Permit bit 1, counter old + 1"]
    B -->|No or unknown| D["Permit bit 0, counter old"]
    A --> E["Refuse-all completeness control"]
    E --> D
    C --> F["Check permit and counter as separate obligations"]
    D --> F
```

The diagram represents an inert value policy. It illustrates why
refuse-all can satisfy a refusal requirement and still fail the
required result on a known permitted input.

## Results

| Exact subject | O1 permit projection | O2 counter projection |
| --- | --- | --- |
| Ordered direct checks | Body conformance and public refinement verified, required commit published | Body conformance and public refinement verified, required commit published |
| Explicit recognized pair | Body conformance and public refinement verified, required commit published | Body conformance and public refinement verified, required commit published |
| Refuse-all control | Body conformance and public refinement verified, required commit published | Body conformance rejected, public refinement verified, required commit returned `VerificationFailed` |

The source-confirmed counterexample is `checked=1, tag=1, old=0`
and selector one. The control returns counter zero where the
specified inert policy returns one. The audit independently executes
the exact submitted Boogie bodies and confirms that each O1 subject
meets the refusal requirement, while refuse-all fails O2 at old zero,
one and two on the permitted pair. It evaluates 48 inputs per final
proof subject and checks its submitted precondition on 720 diagnostic
input points. The two positives reproduce the stated increment and
unchanged-counter relation for all six originally admitted rows.

| Final native case category, per source variant and build | Positive policies | Refuse-all control |
| --- | --- | --- |
| 3 admitted permitted rows | Permit and increment | Refuse and preserve |
| 3 admitted refusal rows | Refuse and preserve | Refuse and preserve |
| 6 unchecked Boolean rows outside benchmark assumption | Refuse and preserve | Refuse and preserve |
| 36 rows with an unknown public label | Refuse and preserve | Refuse and preserve |

All 576 final result rows agree with these expectations across O0,
O3 and two replay seeds. Each row queries both projections, for 1,152
native ABI observations. The tests call only the three pure functions
of the separately published plain artifact. That package reports
`NO_OBLIGATIONS`; its builds report `unchecked`. The ordinary strong
subjects above are assessed separately. The table represents the
discrete outcomes directly.

## Versioned experiment and replay

The [initial protocol](POB-034-PUBLIC-TAG/protocol-initial.json) and
[initial canonical bodies](POB-034-PUBLIC-TAG/bodies-initial.json) used
only the exact Boolean inputs. Source inspection identified that the
initial arithmetic membership encoding relied on that bound. The
[follow-up protocol](POB-034-PUBLIC-TAG/protocol.json) registered direct
recognition of the exact public pair and the unknown-label sweep before
running it. Unknown labels were only exercised after the explicit
recognition was in place. The exact initial proof input is preserved in
[initial wire](POB-034-PUBLIC-TAG/initial-wire/) with
[seed 37](POB-034-PUBLIC-TAG/initial-37.json.gz) and
[seed 91](POB-034-PUBLIC-TAG/initial-91.json.gz) and an
[initial audit](POB-034-PUBLIC-TAG/initial-audit.json).

The [final bodies](POB-034-PUBLIC-TAG/bodies.json),
[ordinary runner](POB-034-PUBLIC-TAG/check.py) and
[independent audit](POB-034-PUBLIC-TAG/audit.py) retain the exact
proof and native inputs. The archived
[solver input](POB-034-PUBLIC-TAG/wire/) is byte-identical between
the final seeds. The
[seed 37](POB-034-PUBLIC-TAG/replay-37.json.gz) and
[seed 91](POB-034-PUBLIC-TAG/replay-91.json.gz) receipts agree on
categorical observations and preserve image digests. The
[final ledger](POB-034-PUBLIC-TAG/audit.json) is generated from those
receipts. The local Toolchain server is pinned to source
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and the digest in the
protocol. Existing Boogie 3.5.5 and Z3 4.13.3 are selected explicitly.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-034-PUBLIC-TAG
out="$(mktemp -d)"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" \
    "$BOOGIE" "$Z3" "$out/$seed-wire" > "$out/$seed.json" || exit 1
  gzip -n -c "$out/$seed.json" > "$out/$seed.json.gz"
done
diff -qr "$out/37-wire" "$out/91-wire"
diff -qr "$study/wire" "$out/37-wire"
python3 -B "$study/audit.py" "$PWD" "$out/37-wire" "$out/37.json.gz" "$out/91.json.gz" |
  cmp "$study/audit.json" -
```

This supplies bounded defensive evidence for two ordinary source
policies, deliberate refusal and ordinary functional execution. The
remaining original benchmark mutation and any real isolation claim are
outside scope. The [Stage 1 criterion](../../research-management/registry/stage-1.json)
stays open beyond this finite comparison. No language or security
policy changes. Local links were checked. Independent human review
and hosted Mermaid rendering remain pending.
