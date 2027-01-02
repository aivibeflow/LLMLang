# RT-12 — Distribution envelope encoding, exact pins and rights

PLAN §7.2.1 asks how a package distribution layer could represent identity and permissions above repository storage. The tested **distribution envelope** provides six fields for a declared package and its dependency pins. It is a research profile outside the repository format. [ADR-030](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md) continues to govern table dumps and the separate repository manifest. [ADR-061](../../../draft/adr/061-exact-package-dependency-versions.md) governs exact dependency pins and the single-active-version rule. The experiment leaves content-addressed import fields in the newer repository profile under that ADR.

| Field | Type and constraint in the fixture |
| --- | --- |
| `name` | ASCII lowercase name beginning with a letter, followed by lowercase letters, digits, or underscore |
| `version` | Exact ASCII digit or dot-separated digit label. The original string is part of identity. |
| `os`, `arch` | Two strings whose pair must be in the [ADR-036 platform table](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md) |
| `root` | A synthetic logical content root represented by 64 lowercase hexadecimal characters |
| `dependencies` | Map of names to exact version-label strings. No extra fields appear at the envelope root. |

The fixture limits every validated name and version to 255 ASCII bytes and the dependency map to 255 entries. These bounds describe this research encoding profile. Repository import and historical labels retain their existing rules.

```mermaid
flowchart LR
    M["Envelope with exact labels and logical root"] --> J["Canonical JSON"]
    M --> C["Deterministic CBOR"]
    J --> H["Encoding domain and selected digest"]
    C --> H
    M --> P["Resolve exact requirements for target profile"]
    P --> U["Check publisher and declared-use evidence"]
    U --> R["Record delivery and retention state"]
```

The upper paths compare encoding and hash preimages. The lower path gives distinct conditions for dependency closure and permission. Sharing an envelope digest does not supply publisher authority, and a valid signature does not replace the exact resolution check.

## Encoding and conditional selection

A Go implementation using its standard library independently generates JSON, a small deterministic CBOR encoder and both digest types. Python uses its own JSON encoder, cbor2 and hashlib. Both agree on 21 typed vectors. They admit eight and reject 13, including noncanonical platform names, incompatible platform pairs and nonexact version pins. Seven distinct admitted projections each have one canonical JSON and one canonical CBOR byte representation under the tested profile. Both encode and hash the normal and reversed field and dependency orders identically. An exact label change such as `1` to `01`, or a dependency pin from `00.4` to `0.4`, changes both encoding digests. The profile prefixes the bytes with the exact research envelope and encoding identifiers before computing SHA-256 or SHA3-256.

| Shape | Canonical JSON bytes | Deterministic CBOR bytes |
| --- | ---: | ---: |
| Empty dependency map | 152 | 129 |
| Two dependency pins | 199 | 170 |
| Twenty-four pins | 467 | 350 |

The [vectors](DISTRIBUTION-ENVELOPE-01/evidence.json) store exact canonical bytes in hexadecimal for both encodings and both digest labels. These are measured lengths of generated headers. There is no timing or collision-strength comparison. This is a small, string-only deterministic JSON profile with an independent typed checker. It does not test duplicate raw JSON keys, arbitrary Unicode canonicalization, numeric values or generalized CBOR interoperability.

The earlier [typed TOML manifest profile](RT-12-PORTABLE-MANIFEST-SCALARS-2026-11-25.md) agrees on all 41 admission outcomes when rebuilt with Go 1.27.5 and its tracked module directive. All canonical preimages, hashes, verdicts and source identities match the archived ledger. Only the Go version and build module fields change in the [new ledger](PORTABLE-MANIFEST-01/replay-go-1.27.5.json). The TOML authoring surface, small JSON or CBOR transport projections, and the repository's Protobuf tables describe distinct layers. Carry the encoding identifier with any future digest choice. No SHA3-256 change to the repository is proposed by this replay.

Three existing dependency experiments reproduce byte for byte. The [conditional closure](RT-12-CONDITIONAL-CLOSURE-2026-11-25.md) checks all 3,840 profile and availability combinations through each rule. It agrees with all 240 current bound receipts and refuses all 3,600 foreign-profile receipts. The [typed target comparison](RT-12-TYPED-TARGET-CLOSURE-2026-11-25.md) checks 1,296 outcomes, including a shared dependency, unresolved target facts and an exact missing provider with a same-name alternative. Its two interpretations change 258 outcomes. The [exact lock replay](RT-12-EXACT-DEPENDENCY-LOCKS-2026-11-25.md) separates discovery from immutable use and refuses ambiguity without an exact pin. Bind platform, exact versions and condition evidence before computing closure. [ADR-050](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/050-function-target-scopes.md) governs function target scope. The experiments do not select a distribution traversal rule or prove real dependency coverage for every platform.

## Authority and lifecycle

The [declared-rights replay](RT-12-DECLARED-PACKAGE-RIGHTS-2026-11-25.md) reproduces all 192 native-signature decisions using fixture Ed25519 roles. Two exact deliveries satisfy the declared-use policy. Integrity alone accepts 128, and current publisher authority alone with integrity accepts 16. The [retention replay](RT-12-PUBLICATION-RETENTION-LIFECYCLE-2026-11-25.md) reproduces 256 delivery decisions, 48 collection decisions and eight controls. Revocation blocks current mirror delivery, separately approved leases preserve historical access, and collection requires a current mark after the last lease. These tests compare policy over synthetic rights records. Authoritative license interpretation, rights compatibility, publisher rotation, trusted clocks and remote deletion evidence remain open.

A separate [public snapshot replay](RT-12-PUBLIC-SNAPSHOT-REPLAY-2026-11-25.md) reproduces bounded metadata, edges and streamed payloads through SQLite and an independent in-memory adapter. It tests stability during a concurrent writer. Workload-scale protocol, codec and cache thresholds require further measurements.

## Reproduction

Use CPython 3.12.14, cbor2 5.7.1 and Go 1.27.5 (Linux x86-64 tool archive SHA-256 `174b28eaedab04ef98bf14ee72d24122d14f66fcde618c76028b61d9f88fff91`). [Run the JSON and CBOR fixture](DISTRIBUTION-ENVELOPE-01/run.py) with hash seeds 7 and 37, which reproduce the same ledger. Run the archived dependency, rights and public snapshot fixtures with their documented commands, using OpenSSL 3.5.7 for the rights replay and SQLite 3.53.1 for the persistent snapshot. The diagram was checked against the component outputs. GitHub rendering remains unverified.

```sh
fixture=research/packages-and-ecosystem/RT-12/DISTRIBUTION-ENVELOPE-01
PYTHONHASHSEED=7 python3 -B "$fixture/run.py" --go /path/to/go > envelope.json
cmp "$fixture/evidence.json" envelope.json
```
