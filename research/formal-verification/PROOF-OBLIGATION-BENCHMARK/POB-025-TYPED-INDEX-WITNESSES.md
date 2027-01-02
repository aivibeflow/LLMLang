# POB-025 — Typed slice guards, selected slots and observed bytes

- **Registry study** `contract-corpus-routing/c3`
- **Experiment** `POB-025-TYPED-INDEX-WITNESSES-01`
- **Baseline** `3db116db5686e213c15240465a4b10269ee97a28`
- **Evidence** Ordinary Toolchain and typed Rust ABI observations, exact array assertion stream and independent finite replay
- **Decision status** Exploratory
- **Updated** 2026-12-20

## Question and scope

[POB-025](cases/POB-025.json) requires an admitted input index to stay within the array bounds (O1) and return the element at the requested index (O2). The [earlier guarded-index study](POB025-GUARDED-INDEX.md) reports that the ordinary verifier lacks a model for its typed slice body. Its native arrays contain their own indices, so returning the wrong index also returns the wrong value whenever an access occurs. We asked whether the maintained ordinary route can validate the explicit typed result relation, and how its behavior differs from a supported array observation that selects the wrong slot under a correct bound.

The [protocol](POB-025-TYPED-INDEX-WITNESSES-01/protocol.json) pins two related experiments. In the direct one, the function takes a genuine `ByteSlice` and signed I64 requested index. It packs the selected index and loaded byte as `256 * index + byte`. The direct candidates compute `i`, `n-(n-i)` and `i+1`. The original guard returns −1 when the input is outside the admitted slice. The second guard returns −2 before any subscript when the selected offset is outside the slice. The original 20 carriers are grouped separately from 200 varied carriers. The extension enumerates all 40 slices of lengths zero through three over bytes 0, 128 and 255, each with requests −1 through 3.

The supported neighboring route uses `first_byte(bytes, needle)`. The reference compares `bytes[cursor]` with the needle and returns the matching position. The shifted control compares `bytes[cursor+1]` only when `cursor+1 < len`, while retaining the original return cursor. The two scans are observed under their exact ordinary sequence predicate. The [earlier first-byte study](../RT-33/RT-33-SMT-FIRST-BYTE-COMBINATION.md) changes the comparison, returned cursor or advance. This control changes the selected read address under an independent in-bounds guard.

```mermaid
flowchart LR
    input["Byte slice, length and index"] --> typed["Direct packed slot and exact loaded byte"]
    typed --> strong["Ordinary explicit typed relation"]
    strong --> refuse["Unsupported body and refinement, publication refused"]
    typed --> native["Separate empty-contract native observations"]
    input --> scan["Supported first-byte scan"]
    scan --> guard["Actual length and selected-address guard"]
    guard --> read["BV8 select and recorded address"]
    read --> check["Ordinary verdict and independently checked witness"]
```

The two routes share the typed notion of an indexed byte load and answer different contracts. The direct route returns a packed slot and observed value. The scan returns the first match position and verifies its scan history.

## Methods and results

The [runner](POB-025-TYPED-INDEX-WITNESSES-01/check.py) authors and reads back the [exact bodies](POB-025-TYPED-INDEX-WITNESSES-01/bodies.json) through ordinary APIs with active language edition `2.5.8.1.1`. The direct request states the length restriction and admission condition, then claims `result == 256 * i + (bytes[i] as I64)`. The request supplies an explicit signed cast for the byte and guards the slice-length cast by the length bound. All three typed requests author and read back. The ordinary verifier records `UNSUPPORTED` for both body conformance and public refinement, gives “the verifier has no model for this callable signature and body,” and emits no solver assertions for these requests. All required commits refuse publication. A separate empty-contract package compiles the exact direct bodies, with new contract-dependent identities. Its verification status is `NO_OBLIGATIONS`; both native builds are `unchecked`.

The [Rust ABI observer](POB-025-TYPED-INDEX-WITNESSES-01/native-observer.rs.in) passes actual slices into the three exported functions and records returned tags. The [independent audit](POB-025-TYPED-INDEX-WITNESSES-01/audit.py) recovers slot and byte from every tag and checks the independent slice values. The observer makes 1,320 calls per seed across O0 and O3. Each mode makes 660 calls.

| Direct subject | Required commit | Original domain, per optimization | Varied byte domain, per optimization |
| --- | --- | --- | --- |
| Reference | Refused, unsupported | All six admitted slots and values match. Fourteen outside inputs return −1. | All 102 admitted slots and values match. Ninety-eight outside inputs return −1. |
| Decrement-from-end alternative | Refused, unsupported | All six admitted slots and values match. Fourteen outside inputs return −1. | All 102 admitted slots and values match. Ninety-eight outside inputs return −1. |
| Guarded shift | Refused, unsupported | Three admitted inputs select wrong slots and bytes, three return −2 before access. Fourteen outside inputs return −1. | Of 102 admitted inputs, 39 return −2 before access and 63 select a wrong in-bounds slot. Among those 63, 42 load a different byte and 21 load an equal byte at the wrong address. Ninety-eight outside inputs return −1. |

For the sequence route, the reference publishes with both roles `VERIFIED`. The guarded address shift reports `UNKNOWN` with a countermodel reason for both roles, and the required commit refuses. The actual array query for the control guards `(+ cursor 1)` against `len`, selects a BV8 value from that address, and records the same offset in `indices`. The query still expects the original observation position and byte predicate. On the path without a shifted read it requires the cursor and recorded observation count to stay aligned. No independently checked certificate is attached.

| Scan subject | Exact Z3 replay | Independent finite rows |
| --- | --- | --- |
| Reference | UNSAT | 270 reachable reference head assignments. 225 indexed observations, zero bound violations and zero assertion violations. |
| Guarded shifted address | SAT | 270 head assignments. The control selects an in-bounds wrong address in 162 rows, including 108 changed bytes. It skips the expected read in 63 rows at the boundary. All 225 changed head observations violate an emitted obligation. The separate read-bound claim has zero violations. |

For the distinct-value witness, the slice is `[0,255]`, needle 255 and cursor zero. The independent decoder identifies slot zero with expected byte 0, and the shifted access selects slot one with observed byte 255. Both addresses are strictly below length two. A detached replay adds these exact case bindings to each captured assertion stream. The shifted query is SAT and Z3 returns the terms `(select bytes cursor) = #x00` and `(select bytes (+ cursor 1)) = #xff`. The unmodified violation query under the same bindings is UNSAT. The exact state and solver streams are preserved in the [finite audit ledger](POB-025-TYPED-INDEX-WITNESSES-01/audit.json.gz). This is a scoped solver and semantic witness, separate from the ordinary verifier's diagnosis.

## Reproduction and decision boundary

The server source revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` agrees with the baseline's selected server and library sources and lockfile. The [seed 37](POB-025-TYPED-INDEX-WITNESSES-01/evidence-37.json.gz) and [seed 91](POB-025-TYPED-INDEX-WITNESSES-01/evidence-91.json.gz) captures pin the source and tool digests. Tools were CPython 3.12.14, Z3 4.13.3 and Rust 1.85.1 on Linux x86-64. The direct observations, ordinary diagnoses and exact solver assertions match across both seeds. The whole Rust archive and observer executable digests differ at both optimizations. Their cause remains unmeasured. Categorical verdicts and exact slot distinctions are presented as tables.

The result isolates dependent address selection from its independent access guard in one supported sequence predicate. It adds native slot and byte observations for the direct typed case, including repeated-value controls. A maintained generic indexed-read proof that ties the direct typed input, guarded index and return value to a source-bound obligation remains open. The next relevant test needs a supported typed direct-read contract and emitted obligations whose exact evaluation can verify the positive bodies and reject the guarded shift. The [corpus criterion](../../research-management/registry/stage-1.json) remains open under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

Use the pinned baseline checkout and the prepared tools, with rustc available through `RUSTC` or on `PATH`. The fixture may live in a different worktree.

```sh
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$Z3" \
    > "$out/$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$PWD" "$out/37.json" "$out/91.json" "$Z3" > "$out/audit.json"
gzip -dc "$study/audit.json.gz" | cmp - "$out/audit.json"
```

Self-reviewed Q1–Q5 against exact inputs, preserved unsupported profiles, bounded read and byte outcomes, and the distinction between observed, trusted-solver and certified results. Hosted Mermaid rendering and separate researcher review remain pending.
