# RT-05 deterministic JSON and CBOR identity comparison

- **Scope** — [PLAN §1.2](../../../PLAN.md#12-semantic-identity-hashes-and-canonical-encoding), [LL-004](../../../PLAN.md#ll-004--choose-canonical-encoding-and-hash-algorithm-policy).
- **Baseline** — `9176a0144c43833b77511af6c1c71bdcea6d6797`. The legacy profile is the [portable identity byte fixture](RT-05-PORTABLE-IDENTITY-BYTES.md).
- **Outcome** — Exact cross-runtime bytes and reversible migration for a typed scalar and tuple subset. Production format selection remains open. [ADR-030](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md) continues to define the repository dump profile.

## Question and comparison

Can the exact scalar and collection semantics of the legacy identity preimage survive a deterministic binary format, including integers outside binary64 and 64-bit range, ordered collections and domain separation? Two encoders or a migration that produces different exact bytes or typed values falsifies the proposed profile. Smaller encodings in one corpus are only a storage observation. The logical tuple grammar is shared between both representations, and each profile has its own version label.

```mermaid
flowchart LR
  L["Legacy canonical typed JSON"] --> N["Check envelope and normalize exact typed values"]
  N --> C["Encode native integers and tuples in deterministic CBOR"]
  C --> D["Decode and require exact canonical re-encoding"]
  D --> V["Re-encode legacy bytes and compare original"]
  L --> H["Digest old exact bytes"]
  C --> I["Digest new exact bytes"]
```

In JSON the integer carrier is a strict decimal string inside an `int` tuple. CBOR uses major types 0 and 1 for integers in the unsigned argument range and tags 2 and 3 with the shortest byte-string magnitude beyond that range. Both envelopes contain a version label, a semantic domain and ordered typed terms. A logical map is an array of distinct string key and value pairs sorted by UTF-8 bytes. The fixture does not use CBOR map ordering. Exact Unicode scalar sequences and ordered list positions are preserved. The CBOR writer in Node and Python's `cbor2` have separate integer and length implementations. They receive the same normalized logical tuple for encoding. The legacy Python and Node routes independently validate and encode the original values. Admission of CBOR is tested with the Python decoder and byte re-encoding, without claiming an independent second decoder.

The two format labels distinguish canonical profiles, and the semantic domain distinguishes operations from contracts, implementations, classes, candidate sets and evidence. SHA-256 and SHA-512 are recorded over each payload. A locator algorithm is an explicit interpretation of these bytes and is independent of approval to accept a given suite. For multi-object digest and evidence migration see the separately replayed [exact-reference study](RT-05-DIGEST-MIGRATION-AND-COLLISION-2026-11-25.md).

## Results

The [vectors](CBOR-IDENTITY-VECTORS-01/evidence.json) contain 374 accepted inputs. They span six domains, integer boundaries from 23 to values beyond `2^128`, Unicode examples, Boolean values, six map permutations and two list orders. Both encoders for each format agree on exact bytes and recorded digests. Every accepted input preserves the typed value and recovers its original exact JSON bytes after migration back. The CBOR candidate uses 18,209 fixture bytes versus 25,565 JSON bytes in aggregate, about 29% fewer. The totals include version labels and count each input, including equal map permutations. The formulas and measured totals suffice to compare the two encodings without a chart.

| Control | Checked result |
| --- | --- |
| Numeric precision and width | The operation-domain integer `9007199254740993` retains its legacy SHA-256 `af27415078465aba13b39e03a2b98c7a20f9eeb20acbca6105333f8a2d442dee`. Its CBOR SHA-256 is `9de4a584beb22cadfb58d85c1c7b627c9dc9f7513afdc21b0caf6387edf1e18d`. The first positive integer above the native range uses tag 2 and a 9-byte magnitude. |
| Exact representation | Reject overwide integers, redundant small bignums, indefinite arrays, trailing items and legacy JSON with a trailing newline. |
| Typed and scoped admission | Reject Boolean data tagged as an integer, wrong envelope versions or domains, duplicate key pairs and reversed canonical key order. |
| Migration | All 374 source values migrate without loss. Target preimages and digests are scoped to the new format. Exact claims that bind old bytes still need the original bytes or an independently established evidence-transfer rule. |

The CBOR profile saves logical bytes here and requires an additional reader and explicit preferred-encoding checks. Use tagged JSON as a debugging or interoperable reference profile where that simplicity matters. Consider CBOR for an exact compact interchange only after broader type/link coverage, parser resource bounds and operational migration tests. Width, text, list and map examples do not establish agreement for floating point, unions, nominal types, recursive graphs or production Protobuf dumps. Mutable or map-native CBOR encoders would require a distinct canonical contract.

## Reproduce and review

Use CPython 3.12.14, `cbor2==5.7.1`, Node v24.22.3 and Git 2.56.1. Inputs are deterministically generated and the [runner](CBOR-IDENTITY-VECTORS-01/run.py) pins the old Python and Node sources before invoking them. The [Node CBOR writer](CBOR-IDENTITY-VECTORS-01/encode.mjs) writes lengths directly and performs no floating-point conversions of integer payloads.

```sh
fixture=research/semantic-representation/RT-05/CBOR-IDENTITY-VECTORS-01
out=$(mktemp -d "$PWD/.rt05-cbor.XXXXXX")
python3 -m pip install --no-deps --target "$out/deps" cbor2==5.7.1
LC_ALL=C PYTHONHASHSEED=37 PYTHONPATH="$out/deps" python3 -B "$fixture/run.py" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
```

Q1–Q3 pass for the fixed source, declared array profile and experimental evidence. Q4 passes for independent byte comparison and ten refusal controls. Both CBOR encoders share the typed normalization supplied by the portable fixture, limiting the independence claim to encoding. Q5 passes with production migration, wider scalar support and repository norms outside this candidate. Mermaid source was inspected. The established typed-address requirement informs DEP-087, while compatible transport and physical storage remain separate decisions.
