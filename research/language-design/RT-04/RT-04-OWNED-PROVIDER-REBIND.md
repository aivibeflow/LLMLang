# Verified provider rebinding on a move-only receiver

- **Registry study** `type-provider-composition`, criterion c2
- **Experiment** RT04-OWNED-PROVIDER-REBIND-01
- **Baseline** `baec4d49a0e241d896e93f73ed8f31bf38046674`
- **Evidence** Ordinary source verification, exact publication and native ownership observations
- **Status** Bounded admission and effect comparison, criterion remains open

## Question and scope

When a provider is rebound, does a retained caller continue to use its exact original implementation and inferred state footprint? Can an ordinarily verified provider become inadmissible specifically inside a caller that promises an invariant on its move-only receiver?

The [static ownership comparison](RT-04-STATIC-OWNED-PROVIDERS.md) verified direct flat mutations and isolated a copy-policy constraint for an embedded layout. The [exact-layout study](RT-04-EXACT-OWNED-RECEIVER.md) tested a copyable private by-value scalar observer. The [managed retention study](RT-04-MANAGED-PREPARE-RETAIN.md) checked a different runtime mechanism for ownership before candidate admission. This experiment uses the ordinary statically checked exclusive reborrow `&mut *self` to call one exact provider from a receiver of an owned move-only record. Both representations are flat. One has three I64 fields and the other has an additional sentinel, which the operation leaves untouched. The [preregistered protocol](OWNED-PROVIDER-REBIND-01/protocol.json) and [body templates](OWNED-PROVIDER-REBIND-01/bodies.json) fix the publication order, separate owner check and counterexample.

The receiver invariant is `0 ≤ lower ≤ upper ≤ 2` and `0 ≤ phase ≤ 1` at writes and exits. The transition additionally requires that phase does not regress at operation exit. Before the exact call the wrapper clears `lower`. After that call it writes `upper = 1` and `phase = 1`. The third provider's standalone invariant check therefore asks a different question from whether the caller can finish those trailing writes. This separation follows the structure and ownership boundaries in [ADR-026](../../../draft/adr/026-structure-contracts-and-invariant-verification.md) and [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md).

```mermaid
flowchart LR
  A["Publish provider 1 and exact caller"] --> B["Rebind the public provider to provider 2"]
  B --> C["Original caller and its proof still select provider 1"]
  C --> D["Rebind the caller to the exact provider 2 pin"]
  D --> E["Rebind public provider to independently verified provider 3"]
  E --> F["Retained caller still selects provider 2"]
  E --> G["Try caller with provider 3"]
  G --> H["Refuse the first trailing write that violates the invariant"]
```

## Observations

| Published version | Public provider selected | Caller selects | Native caller lower / upper / phase | Native public provider lower / upper / phase |
| --- | --- | --- | --- | --- |
| 1 | First | First | 0 / 1 / 1 | 0 / 2 / 0 |
| 2 | Second | First | 0 / 1 / 1 | 1 / 2 / 0 |
| 3 | Second | Second | 1 / 1 / 1 | 1 / 2 / 0 |
| 4 | Third | Second | 1 / 1 / 1 | 2 / 2 / 0 |

For both layouts all four versions verify and publish. The provider-only edits preserve the caller implementation, exact required contract and canonical body. The explicit caller rebind changes the callee identity and the verifier's footprint. The old caller reads no receiver fields and records ordered writes `lower, upper, upper, phase`. After rebinding it reads `upper` and records `lower, lower, upper, lower, upper, upper, phase`. The repeated field names identify distinct ordered writes, including the nested call steps. These are the state effects calculated by this exact verifier path under the declared contract.

The third provider itself verifies and executes when selected publicly in version 4. In the rejected caller branch the verifier accepts the callee's own checks, then rejects the caller's first trailing write at step 3. The witness changes `(lower, upper, phase)` from `(2, 2, 0)` to `(2, 1, 0)`. The published version 4 files remain byte-identical and the refused version has no publication directory. The [independent audit](OWNED-PROVIDER-REBIND-01/audit.py) checks each provider and wrapper write over all 12 legal entry triples and independently reproduces where the contextual invariant fails.

The native probes observe widths of 24 and 32 bytes, respectively. The padded record keeps its sentinel at 13 through the verified caller. In both layouts the generated Rust client can move the original owner and then call the wrapper on the new local owner. Matched compiler controls refuse use of the old owner with `E0382` and refuse a distinct `Settled` nominal receiver with `E0308`. An ordinary same-type by-value `Open → Open` identity body authors in the Toolchain, then verification reports `UNSUPPORTED` for its three required state checks in each layout and publication refuses. The modeled phase change through the exclusive receiver and the rejected by-value return are distinct typestate observations.

## Evidence and reproduction

The [runner](OWNED-PROVIDER-REBIND-01/check.py) checks the maintained source paths and exact historical Toolchain binary, authors and verifies the selected versions, rereads the persisted caller bodies, and builds each snapshot after a fresh import. It records both optimization settings in the compressed machine receipts for [seed 37](OWNED-PROVIDER-REBIND-01/raw-37.json.gz) and [seed 91](OWNED-PROVIDER-REBIND-01/raw-91.json.gz). The [audit results](OWNED-PROVIDER-REBIND-01/audit.json) agree across the 32 actual native probes and preserve the direct and transitive state footprints. Exact snapshot and generated file hashes remain available per run. The native build status is `unchecked`, separate from the ordinary source-verification result. A table and publication diagram convey the categorical observations.

This fills part of criterion c2 for ordinary exclusive reborrowing, exact provider changes, contextual admission and modeled phase on an owned record. A general verified by-value owner return, authored cross-nominal transfer, nested move-only composition and verified dynamic erasure remain open. No production semantics or proof gates changed.

Use Linux x86-64 and the prepared server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with Rust 1.85.1 and the ordinary local verifier environment. The source and archive identities appear in the archived machine receipts.

```sh
d=research/language-design/RT-04/OWNED-PROVIDER-REBIND-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$d/check.py" --server "$LLMLANG_SERVER_RESEARCH" > "raw-$seed.json"
done
python3 -B "$d/audit.py" raw-37.json raw-91.json
```
