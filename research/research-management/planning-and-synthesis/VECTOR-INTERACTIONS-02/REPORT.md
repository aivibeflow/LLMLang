# Can a typed caller preserve omitted, null and zero across two encodings?

**synthesis-vector-compatibility/c2 · VECTOR-INTERACTIONS-02 · partial draft**

Yes, through the tested scalar bridge. For each pinned provider one LLMLang
caller preserved all 258 values in both encodings. The same bits interpreted
under the other layout changed 257 of 258 valid observations in each
direction. Exact tag preservation matters even when all three empty or
zero reads default to zero.

## Question and decision boundary

The [earlier matrix](../VECTOR-COMPATIBILITY.md) leaves pair 9/47
unresolved. The [nested optional byte study](../../../language-design/RT-04/RT-04-NESTED-OPTIONAL-BYTE-ABI-2026-11-25.md)
tested C encodings. The [typed caller comparison](../TYPED-CALLER-PUBLICATION-COMPATIBILITY.md)
studied publication. This study asks whether the same typed, published
call can carry both encodings without conflating absence, failure or a
payload. Compatible here means equal to the required observation under
both fixed routes. A single changed required observation is a conflict.
Missing routes stay unresolved.

[Protocol](protocol.md) and [fixtures](fixtures.json) were published on
the isolated branch before measurement at 7274333d8bea9cc43b13510bda4ba61f87c7d0ad
on base 90e304c12635426309846069a8bba192bea22ca0. The first setup refused
a missing hosted C symbol prefix at apply. Correction
0fb05c5fc6d7ea19c7468fd99c08040f949acaf9 was published before restarting.
Both complete runs use the corrected symbol. All 18 selected pairs were
unresolved in every column of the pinned roster. [Results](results.json)
link each prediction to the two family names and original dependency
entries. No prior experiment was reclassified.

## Observations and assumptions

```mermaid
flowchart LR
  J[JSON controls] --> O[Optional tag and byte]
  O --> T[Tagged word]
  O --> D[Dense ordinal]
  T --> C[C client]
  D --> C
  W[Every wire code] --> C
  C --> A[Exported LLMLang I64 caller]
  A -->|Exact implementation and contract| P[Selected provider]
  P --> R[Canonical tag and byte or negative error]
  R --> V[Compare complete finite relation]
```

[Client](client.c) passes the full word plus a mode offset to the
same linked scalar function in one process. Both modes share the
daemon, local principal, package, target, contract, library and call pins.
The principal is a test authority with no additional delegated rights.
There is no persistent authority service or authenticated transfer here.

| Input | Ordinal | Tagged code | Dense code | Returned tag, payload |
|---|---:|---:|---:|---|
| Omitted | 0 | 0 | 0 | 0, 0 |
| Explicit null | 1 | 256 | 1 | 1, 0 |
| Zero | 2 | 512 | 2 | 2, 0 |
| Seven | 9 | 519 | 9 | 2, 7 |
| Maximum byte | 257 | 767 | 257 | 2, 255 |

The provider receives tagged codes unchanged and dense codes plus 65536.
The successful I64 return encodes tag × 256 + payload. The contract permits
−1 or −2 for any other code. The typed SPG caller directly pins both
implementation and required contract. The same provider and caller handle
both lanes within a run. Alternate intentionally changes the implementation
and repins the caller in a separate package. Package names and interface IDs
also change, limiting causal claims about build keys. Both call graphs
verified and committed. The server labels every generated library
**unchecked**. Source verification and finite linked observations support
different claims.

## Results by discriminator

Each row below has an expectation in the fixture. Counts per run cover
both providers and levels unless stated otherwise. Projection controls
operate on observed returns. They are neither additional binary calls nor
language-level policies.

| Pair | Observed comparison and scope |
|---|---|
| 9/47 | Both layouts preserved all 258 constructors, including the five rows above. The one-level JSON control turned null into omitted with unchanged default zero. Scalar bridge compatible, lossy mapping conflicts. |
| 9/20 | Omitted projected to 0 or 7 with different defaults. Strict parser rejected the extra key, permissive parser sent present zero and discarded the key. No unknown-field retention. |
| 9/22 | Range check rejected −1 and 256. Truncating adapter dispatched 255 and 0 respectively. |
| 9/23 | Structural observation distinguishes three branches. Default-zero equality merges all three. Hash behavior unresolved. |
| 9/25 | Syntax error, wrong field types and range failures sent no strict request. Null and omitted passed. |
| 9/31 | Removing the null arm in the projection changed tag 1 to 0 despite equal default. |
| 9/44 | Both dirty empty cases and tag 3 refused before dispatch in every lane. |
| 20/31 | Old C switch compiled. Adding future to the enum produced a missing-case error under strict warnings. |
| 20/47 | Old compiled route refused future tagged 768 and dense 258. A new reader and actual version negotiation remain open. |
| 22/47 | Projecting codes to eight bits before lookup changed 257 tagged and 2 dense valid observations per layout domain. |
| 25/47 | Each lane refused all 65,278 noncanonical words. Neither error collided with omission or null. |
| 31/47 | Wildcard recovery on the future cases yielded omission instead of error in both projections. |
| 44/47 | Exactly 258 codes per lane matched the constructed map and round-tripped. Noncanonical controls above used the same binary. |
| 46/47 | [C type probe](types.c) refused cross-wrapper passing, accepted typedef substitution. Reinterpreting valid codes changed 257 per direction including invalid outcomes. No LLMLang wrapper rule inferred. |
| 47/49 | Providers agreed on valid inputs, differed on every invalid code within one contract. Zero pin refused at apply without advancing revision 1 for all three packages. Exact error substitution conflicts. |
| 47/51 | Changing tagged null alone to omitted gave a confirmed source counterexample at n = 256 with return 0. Preview rejected, commit failed and snapshot keys stayed unchanged. |
| 47/54 | Unoptimized and optimized outputs agreed on all 65,536 words per lane per provider. |
| 47/55 | Four distinct libraries per run. Changed pins and stale snapshot joins rejected by the evidence validator. Optimized library bytes repeated across runs, unoptimized bytes differed. Cause unresolved. |

The [collector](run.py) recorded 524,288 wire calls, 2,064 ordinal calls,
184 JSON-derived calls and 24 constructor refusals per complete run.
[Independent code](validate.py) constructs the relation by enumerating
logical values and packing bytes, checks JSON dispatch against positional
expectations, and links exact operations, revisions, stored bodies, calls,
reports, published rows, snapshots, compiler commands and loaded paths.
It rejects seven corruptions covering omission, duplicate, stale base,
changed return, wrong subject, swapped snapshot and changed status.
It shares fixtures and trusts recorded process outputs. No human review
or independent attestation is implied.

## Reproduction and costs

The [development ledger](development.json.gz) and [clean ledger](clean.json.gz)
retain the exact responses, BPL, compiler diagnostics, client input and
unprojected output in order. [Comparison](comparison.json) checks all
native rows and constituent identities with [compare.py](compare.py).
Clean checkout 4095780911b2a34f40a8775cafad5446d70bcd3d used the same
server executable built from the unchanged base draft. Linux x86-64,
Python 3.12.14, Rust 1.85.1, gcc 14.2.0, Boogie 3.5.5.0 and Z3 4.13.3.
Use the repository environment with BOOGIE, Z3 and DOTNET_ROOT configured.
From the repository root run

```sh
set -eu
(cd draft/build/server && cargo build --offline --locked --bin llmlang-server)
cd research/research-management/planning-and-synthesis/VECTOR-INTERACTIONS-02
tmp=$(mktemp -d)
python3 -B validate.py clean.json.gz > "$tmp/results"
cmp "$tmp/results" results.json
python3 -B compare.py development.json.gz clean.json.gz > "$tmp/comparison"
cmp "$tmp/comparison" comparison.json
timeout 300 python3 -B run.py "$tmp/run.gz"
python3 -B validate.py "$tmp/run.gz" > "$tmp/new"
```

Measured collector times were 9.190 and 8.381 seconds. Including aborted
setup the aggregate was 18.335 seconds, excluding server compilation
(97 seconds), archive serialization on completed runs and offline analysis.
Largest child peaks were 108092 and 107016 KiB. No setup peak was recorded.
Finite counts require no sampling uncertainty. Stable answers do not imply
stable build bytes, timestamps, paths or receipts.

## Open work

The [native ABI](../../../../draft/adr/019-bidirectional-native-library-abi.md)
and [pinned calls](../../../../draft/adr/020-immutable-objects-and-implhash-calls.md)
support the scalar route. JSON parsing, typed layout wrappers, pattern
controls and default policies are adapters or projections. Test the same
roster again with an admitted nested optional signature and two native
sum layouts, identical authority receipts and a separately compiled newer
reader before extending that claim. No other pair, whole C1–C4 profile,
cross-target ABI or production trust decision follows. Independent review
and the rest of c2 remain open. No change to draft semantics.
