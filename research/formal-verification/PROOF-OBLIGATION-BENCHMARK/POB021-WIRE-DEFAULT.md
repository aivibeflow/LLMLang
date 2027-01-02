# POB-021 application wire default through ordinary versioned bindings

[POB-021](cases/POB-021.json) requires an older record with no enabled field to acquire the interpretation enabled=true, while an explicit false in a newer record must survive. [Scenario 110](../../packages-and-ecosystem/RT-18/RESEARCH-SCENARIO-110-WIRE-SCHEMA-EVOLUTION-AND-DEFAULTS.md) already tests this distinction in a finite Python JSON fixture. This study tests a different boundary. It publishes exact application-level readers and relays as ordinary Toolchain bindings, reopens the earlier snapshot to author an updated version, and inspects the actual body and refinement queries against an independent byte model.

## Encoding and lifecycle

The [preregistration](POB021-WIRE-DEFAULT-01/protocol.json) fixes an application envelope of either one byte `[id]` or two bytes `[id, enabled]`. Both fields have values 0 or 1. The scalar C ABI carries length and the little-endian packed bytes separately. The body retains the declared length so `[id]` and `[id, 0]` remain distinguishable even when the packed integer is identical. The six logical records and two inconsistent packed envelopes form the eight exact contract rows. In the latter two, the second byte is nonzero but the length claims only one byte. Refusal returns −1.

Version 1 accepts only the one-byte records. Its read result identifies the original ID and the absence of the second field. Its relay preserves the exact byte. Version 2 reads the old and new records. It exposes the ID and interpreted Boolean separately in a scalar code. Its relay preserves the original byte representation, including the distinction between the absent field and explicit false. A second version 2 export materializes the interpreted value in the modern two-byte representation. Materialization therefore differs from byte-preserving relay on old records.

The two versions retain the same public interface and range contract for read and relay. Their providing contracts specify the complete version-specific outcome. Version 2 replaces the earlier exact implementations with checked expected-implementation binds and adds the materializer. A proposed version 3 keeps the version 2 providing contract and changes only the reader's false branch to select the default. The [later attempted rebind](POB021-WIRE-DEFAULT-01/captured/truthiness.bpl) is refused. Both earlier snapshots remain importable and their exact selections still match.

```mermaid
flowchart LR
    B[Length plus exact content octets] --> O[Immutable strict reader v1]
    B --> N[Presence-aware reader v2]
    O --> OR[Only one-byte records and exact relay]
    N --> R[Exact relay keeps source presence]
    N --> M[Materialize modern explicit Boolean]
    M --> N
    M --> X[Older reader refuses modern envelope]
    N --> T[Attempt v3 truthiness rebind]
    T --> F[Body counterexample prevents publication]
```

The old reader operates on the application's old record profile. The modern materializer is idempotent under another modern read and materialization. Relaying and materializing are separately checked because their byte preservation requirements differ.

## Results and routing

Rows are shown for ID 0. The same comparisons hold for ID 1 with its first byte changed.

| Input bytes | Old read | New interpreted enabled | New relay bytes | New materialized bytes |
| --- | --- | --- | --- | --- |
| `00` | ID 0, field absent | true | `00` | `00 01` |
| `00 00` | Refused | false | `00 00` | `00 00` |
| `00 01` | Refused | true | `00 01` | `00 01` |

Ordinary verification admits the [v1](POB021-WIRE-DEFAULT-01/captured/v1.bpl) and [v2](POB021-WIRE-DEFAULT-01/captured/v2.bpl) body and refinement obligations. An independent reader evaluates the exact submitted code for 64 body/input combinations across the three attempts. It separately checks the declared input and output relations. The mutation misclassifies the two explicit-false rows. The ordinary verifier reports a source-confirmed body-postcondition counterexample at length 2 with packed value 0, for which it sees the decoded true result. The equal-interface refinement succeeds and commit returns `VerificationFailed`.

At O0 and O3 the two earlier native artifacts execute 80 direct observations and 52 further round-trip, idempotence and cross-reader observations. The latter re-read retained relay bytes, re-read and re-materialize canonical bytes, and deliver the new representation to the old reader. Both native build responses are `unchecked`. The mutation remains unpublished.

## Limits and reproduction

This is an explicit application encoding exercised against immutable publications with the same prepared Toolchain. It adds no built-in serializer, schema registry, negotiation or general migration route. [ADR-023](../../../draft/adr/023-immutable-components-and-toolchain-compatibility.md) continues to define the architectural compatibility boundary. Interoperability across independent formats remains separate, as described in [Scenario 134](../../packages-and-ecosystem/RT-18/RESEARCH-SCENARIO-134-WIRE-SCHEMA-EVOLUTION-INTEROPERABILITY.md). [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) retain the verification architecture and independent evidence requirements. The full [corpus routing criterion](../../research-management/registry/stage-1.json) remains open.

Use CPython 3.12.14, Rust 1.85.1 and the pinned Linux x86-64 LLMLang server from a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1 with Boogie 3.5.5 and Z3 4.13.3. The [bodies](POB021-WIRE-DEFAULT-01/bodies.json), [runner](POB021-WIRE-DEFAULT-01/check.py) and [receipt](POB021-WIRE-DEFAULT-01/evidence.json) retain the wire shapes, exact subject identities, verifier dispositions and byte observations. The table shows categorical results, with no timing measured. Seeds 37 and 91 yield byte-identical captured queries and identical verification and observation projections. The [replay comparison](POB021-WIRE-DEFAULT-01/replay-comparison.json) retains the exact snapshot and artifact hashes for each run.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB021-WIRE-DEFAULT-01
out=$(mktemp -d)
PYTHONDONTWRITEBYTECODE=1 PYTHONHASHSEED=37 python3 "$study/check.py" "$out/captured" > "$out/evidence.json"
diff -qr "$study/captured" "$out/captured"
```
