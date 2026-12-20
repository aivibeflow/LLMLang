# Versioned outcome specifications for an outstanding owner

- **Registry study** [synthesis-specification-space](../registry/synthesis.json), criterion c2.
- **Experiment** VERSIONED-OWNED-WIRE-SPECIFICATION-01.
- **Baseline** `7e6b6ab99bede36c710ffb13c01a624be11db7b1`, PR #1090.
- **Evidence** Independently built C providers, one fixed Rust consumer, live descriptor checks, and an independently constructed finite specification matrix.
- **Outcome** Exact relay and exact settlement require different obligations when a wire variant adds an outstanding owner.
- **Status** Complete within this bounded fixture. The whole-language specification-space criterion stays open.

## Problem and alternatives

The [owned-provider enumeration](OWNED-PROVIDER-SPECIFICATION-SPACE.md)
leaves public variant evolution, pattern matching and
sum-type ABI representation outside its covered families. The
[earlier Rust study](../../semantic-representation/RT-05/RT-05-SUM-EXTENSION-2026-11-25.md)
recompiles clients against closed and extensible outcome types.
It establishes the separate source question. An exhaustive
old match succeeds for the first closed type, and a new case
makes that match incomplete. An external match on the
extensible type requires a wildcard from the first version.

This study tests the cross-product for a stable foreign buffer ABI.
It asks whether a program that handles an older outcome schema can
retain or settle the new case's actual resource obligation. It
distinguishes checking a valid buffer, recognizing a typed outcome,
preserving an unknown packet, and closing the real owner.
These requirements refine the
[public variant evolution, pattern matching and representation choices](../RESEARCH-OPTION-MATRIX-01.md).
They build on the [sum-type ABI comparison](../../compiler-and-translation/RT-13/RESEARCH-SCENARIO-72-SUM-TYPE-LAYOUT-ABI-AND-INTEROPERABILITY.md).

## Finite configuration and scope

The [protocol](VERSIONED-OWNED-WIRE-SPECIFICATION-01/protocol.json)
is available at `b4e986e7`. The [revision audit](../RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the timing of
the original policy (`b79ec8bd`) or its clarification (`fd13dfbb`).
The clarification states that a replacement yielding the
same complete bytes satisfies the original byte comparison.
The cohort crosses two provider versions, three requests, two
nonzero tokens, six transport shapes and five client policies.
That yields 360 native executions. Each row states whether it
satisfies an exact-disposition-and-discharge demand and an exact
opaque-relay-with-live-owner demand, for 720 scoped decisions.

The wire is five octets. It carries one discriminator, ownership
flags, an issue code and a little-endian 16-bit fixture token.
Both providers produce identical `Released` and `Denied`
packets for the original requests. On a deferral request, v1
closes its resource and emits `Denied`. Version 2 adds
`Deferred`, carrying a token and one real open read-only
descriptor. A token identifies the one outstanding fixture
resource. Closing any other token refuses and keeps that file
description available.

The six transports are the exact packet, one-byte truncation,
replacement with a valid denial packet, changing a token byte,
a future discriminator, and a reserved flag. Replacing an
already valid denial with its exact bytes is an identity in
the finite matrix. Type-shaped denial for a genuine deferred
packet changes the complete wire evidence.

The Rust executable contains separately exercised closed, relay,
handoff, collapse and current policy branches. Closed handling
rejects an unknown tag. Relay keeps the full opaque value and
leaves the resource live. Handoff sends that opaque value to
the current decoder within the same process. That decoder can
recognize `Deferred` and settle the exact token. Collapse
deliberately maps unknown to a denial-like outcome. The two
physical library artifacts share the same C symbol names and
the same SONAME. The executable is linked once against the
first library. Each counted execution checks the actually
mapped library and its reported ABI fixture revision.

```mermaid
flowchart LR
    A["C provider v1 or v2"] --> E["Exact five-byte outcome and observed owner"]
    E --> T["Identity or one transport control"]
    T --> O["Old typed decoder"]
    T --> N["Current typed decoder"]
    O --> R["Opaque relay keeps exact bytes and live owner"]
    O --> H["Handoff exact opaque bytes to current decoder"]
    H --> N
    N --> S["Only exact typed token settles the live resource"]
    O --> F["Closed refusal or denial fallback"]
    S --> Q["Observe descriptor state before separate recovery"]
    R --> Q
    F --> Q
```

The two success demands answer different questions. A relay can
meet its demand while deliberately leaving a resource outstanding.
A typed result with no outstanding resource can meet discharge
without any relay. Neither implies a general right to reinterpret
a different provider's buffer or an ability to recover a token
lost upstream.

## Native checks and independent enumeration

The [C provider](VERSIONED-OWNED-WIRE-SPECIFICATION-01/provider.c)
opens an ordinary private file and probes its own descriptor
with `fcntl(F_GETFD)` after emitting the result and after the
consumer returns. The [Rust client](VERSIONED-OWNED-WIRE-SPECIFICATION-01/client.rs)
reports the exact emitted, received and forwarded bytes,
consumer disposition, attempted token, return code, and live
owner state. When an owner still exists, the fixture performs
separate exact-token recovery after observing the consumer
outcome. Recovery closes all 56 remaining owners. Both the
owner state before recovery and the recovery result remain in
the receipt. The underlying read-only payload bytes agree
before and after the matrix.

The [runner](VERSIONED-OWNED-WIRE-SPECIFICATION-01/run.py) checks
the executable's dynamic dependency, both exact provider
artifact identities, equal public export sets and actual mapped
provider path. With the shared library unavailable, the Linux
dynamic loader exits 127 before any consumer output. The archived
historical Rust source-recompilation decisions are checked against
their pinned receipt separately from the loader experiment.

The [independent audit](VERSIONED-OWNED-WIRE-SPECIFICATION-01/audit.py)
constructs source packets and transport byte changes from
the declared relation, predicts decoder and owner states for
every observed row, and checks full row equality. It derives
the admitted sets again from the Cartesian constraints without
reading any outcome from the observations. The
[enumerated classes](VERSIONED-OWNED-WIRE-SPECIFICATION-01/evidence.json.gz)
keep explicit reasons for each excluded demand. A case may have
multiple reasons. No exclusion creates an inference for a shape
outside the matrix.

## Findings

| Demand | Meets demand | Excluded within 360 cells |
| --- | ---: | ---: |
| Exact disposition with required discharge | 84 | 276 |
| Exact opaque relay with live original owner | 2 | 358 |

For the first demand, the five legacy-outcome version/request
combinations each supply two tokens and five exact-policy cells
under identity transport. Three of those combinations already
emit canonical denial, giving another 30 byte-identical
replacement cells. Four current or handoff cells settle the two
actual deferred tokens under identity transport. The second
demand contains two identity-transport opaque-relay cells on
the new provider, one per token. Those preserve the forwarded
bytes and the live owner.

Of 60 rows with an owner at the point of emission, four close
it through the tested consumer. A changed token still decodes
as a well-shaped `Deferred` packet and reaches a settlement
attempt in four current or handoff rows. All four attempts are
refused with the owner alive. Sixteen rows return denial or a
denial-like fallback while the original owner is still live.
In ten of those rows, a valid denial packet replaces the
deferred packet and every policy accepts the denial. The other
six use the deliberate collapse policy. A syntactically valid
denial therefore supplies too little information to conclude
that the original operation carried no further obligation.

The audit separately observes 60 width refusals and 60
reserved-flag refusals. It records 16 opaque relay outcomes,
of which two carry the exact original packet and the original
live owner. The other relay outcomes cannot serve the same
ownership demand. The numbers count executions and possible
specification cells on the bounded inputs. A categorical
table gives their exact denominators without a timing axis.

## Completion criteria

| Criterion | Evidence and bound |
| --- | --- |
| c1, first bounded integrated model | The [existing enumeration](INTEGRATED-SOURCE-PUBLICATION-CANDIDATES-2026-11-25.md) supports its original owned-result scope. |
| c2, remaining language vectors | This finite family checks public variant evolution, match policy and stable ABI ownership with an independent exact partition. The other language vectors and maintained Toolchain integration remain open. |

## Dependencies, limitations and next check

This matrix connects variant evolution, shape validation, unknown
match handling and C ABI transport to ownership settlement under
[DEP-004, DEP-007, DEP-019, DEP-024 and DEP-039](../RESEARCH-DEPENDENCY-MAP.md).
[ADR-019](../../../draft/adr/019-bidirectional-native-library-abi.md)
requires explicit ABI and ownership profiles and scopes
implementation evidence to the correct artifact.
[ADR-052](../../../draft/adr/052-ownership-and-memory-model.md)
defines LLMLang ownership. The native fixture exercises a small
foreign slice of those concerns. General type construction,
closed-world matching, binary representations of native enums,
cross-architecture ABIs, distributed token trust and actual
LLMLang provider admission remain separate.

A next cross-profile test should bind a versioned open result
in the maintained Toolchain and check exact source-to-wire
lowering. It should run the same newer outcome through an older
typed matcher, a named opaque relay and a newer exact settlement
provider. Retaining identical legacy ABI shape is feasible in
the present fixture. Preserving a particular owner requires
the more precise original outcome and consumption contract.

## Reproduction

Use Linux x86-64, Rust 1.85.1, GCC 14.2.0, GNU readelf 2.44 and
CPython 3.12.14. [The retained raw observations](VERSIONED-OWNED-WIRE-SPECIFICATION-01/raw-observation.json.gz)
contain complete artifact, runtime and tool digests. The two
retained replays matched byte for byte, including all deterministic
ownership checks. An earlier pilot's line formatting indented
two labels. The retained runs use exact label formatting.
The independent audit was also checked against planted wire,
owner state and provider-revision discrepancies.

```sh
study=research/research-management/planning-and-synthesis/VERSIONED-OWNED-WIRE-SPECIFICATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --rustc "$rustc" > "$out/raw-$seed.json" || exit 1
  gzip -dc "$study/raw-observation.json.gz" | cmp - "$out/raw-$seed.json" || exit 1
  PYTHONHASHSEED="$seed" python3 -B "$study/audit.py" "$out/raw-$seed.json" > "$out/evidence-$seed.json" || exit 1
  gzip -dc "$study/evidence.json.gz" | cmp - "$out/evidence-$seed.json" || exit 1
done
```
