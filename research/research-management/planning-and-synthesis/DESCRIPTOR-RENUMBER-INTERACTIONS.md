# Descriptor replacement across ownership and target profiles

- **Registry study** [synthesis-vector-compatibility](../registry/synthesis.json), criterion c2.
- **Experiment** DESCRIPTOR-RENUMBER-INTERACTIONS-01.
- **Baseline** `8b162e7541b5c85ab3c05909d80cb536e8c660c5`, PR #1090.
- **Evidence** Exact local Linux and WASI executions, descriptor and offset observations, and independent finite state interpretation.
- **Outcome** Conditional compatibility for the tested serial ownership move with a live destination. Replacing a vacant target distinguishes the tested providers.
- **Status** Complete for this scope. The integrated-candidate criterion stays open.

## Question and candidate interactions

The [normalized vectors](../RESEARCH-OPTION-MATRIX-01.md#4-integrated-candidate-vectors)
relate explicit ownership and ordered effects to target ABI and
mediated capability access. The [owned-effect comparison](OWNED-EFFECT-ROLLBACK-COMPATIBILITY.md)
shows why equal scalar outcomes can hide different logical owner
states after cleanup. The [pipe EOF comparison](../../compiler-and-translation/RT-13/PIPE-EOF-PORTABILITY-01/REPORT.md)
checks actual cross-target close and EOF behavior for one inherited
descriptor. This study uses two real regular-file descriptors and
asks which of the observations compose when one slot replaces another.

A descriptor is a slot in a process or guest table. An open file
description owns the current file offset. Two Linux descriptors
that share one description also share that offset. Linux
`dup2(from,to)` replaces the destination and preserves the source.
The tested serial move adds `close(from)` after a successful
distinct-slot duplication. The WASI provider uses the actual
Preview 1 `fd_renumber` import. A guest slot and the runtime's
underlying host descriptor have different lifecycles.

These mechanisms exercise the ordered-resource and explicit-owner
aspects of C2 and the mediated-operation boundary relevant to C4.
They constrain the direct target/runtime vector and its required
ABI profile. A common complete observation is evidence for the
stated requirement on the stated inputs. It carries neither the
identity of a different provider nor a general capability grant.
The [protocol](DESCRIPTOR-RENUMBER-INTERACTIONS-01/protocol.json)
records the comparison conditions at `7e6b6ab9`. The [revision audit](../RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090)
could not verify the reported input-only revision `53ca42f9`.

```mermaid
flowchart LR
    A["Source and destination refer to different read-only files"] --> D["Linux dup2"]
    A --> M["Linux dup2 then close, or WASI fd_renumber"]
    D --> B["Two live logical slots share source offset"]
    M --> C["Only destination slot refers to the source"]
    A --> V["Close destination before the transfer"]
    V --> L["Linux may attach original description to vacant slot"]
    V --> W["Tested WASI provider refuses vacant slot"]
    B --> E["Exact open slots, values, errors and effect order"]
    C --> E
    L --> E
    W --> E
```

The diagram shows the observed distinct-slot cases. A descriptor
move in this report means consuming the old logical name while
retaining access by the destination. A caller requiring aliasing
would need both names to remain live. The two-call Linux move
has an intermediate state in which both names exist. The study
tests serial traces. A concurrent move or a stronger atomicity
promise requires observing or proving the interleaving boundary.

## Method and independent controls

The same [C workload](DESCRIPTOR-RENUMBER-INTERACTIONS-01/case.c)
runs at O2 through the two thin ABI adapters. It reads one byte
through the source before the transfer, probes and reads both slots
afterward, closes the source, reads the destination again and
checks final close and slot state. Both initial files are independent,
read-only regular files. Three source payloads are empty, `A`
and `ABCD`. The destination contains `wxyz`. The five request
shapes are two live distinct slots, invalid source, invalid target,
self and vacant target. The vacant shape explicitly closes the
destination before the move. Invalid operands use index 2,147,483,647.
This makes 15 bounded cases over seven lanes. Three Linux
environments each run duplicate and serial move. The seventh
lane is Node WASI's move.

[Linux x86-64 and the exact AArch64 and RV64GC emulated sysroots](../../compiler-and-translation/RT-13/POSITIONED-DESCRIPTOR-PORTABILITY-01/REPORT.md)
supply the native artifacts and QEMU user-mode profiles. The
independent Python parent observes both original open-file-description
positions using its inherited aliases after each execution. It also
checks both unchanged file payloads. For the two QEMU lanes, the
receipt retains 804 applicable syscall rows. The audit joins all
240 observed read results and 48 distinct-slot duplication results
to the common C trace, including the adjoining source close where
the serial move succeeds. Same-slot transfers use the libc's
live-source check and require no duplication syscall on these guests.

The [Node host](DESCRIPTOR-RENUMBER-INTERACTIONS-01/host.mjs)
forwards actual WASI calls and checks the original host file
descriptors immediately before and after each forwarding. The audit
joins all 198 forwarded calls with guest events. Both layers retain
raw error codes. For the checked comparison, Linux `EBADF` (9)
and WASI `BADF` (8) are normalized to bad-descriptor. Each
omitted-`fd_renumber` control gives `LinkError` with zero
forwarded calls and leaves both parent positions at zero.
All three omitted controls retain both original host descriptors.

The [independent state audit](DESCRIPTOR-RENUMBER-INTERACTIONS-01/audit.py)
validates the declared event program independently and interprets a
mapping from slot to file description. It computes positions for
each read and the state effects of transfer and close. The protocol
predicts direct compatibility for distinct initially live slots.
It reserves WASI edge behavior for observation. After checking the
receipt, the audit models the observed vacant-target refusal as
a constraint of the tested provider and validates the remaining
edge traces and offsets. It separately generates all scoped
ordered pairs for each projection and verifies their cardinalities
independently as the sum of squared equivalence-class sizes.

## Results

| Request shape | Linux serial move and WASI move, three payloads each |
| --- | --- |
| Live distinct | 3 complete traces match. Source slot is consumed and destination reads the source description at its current position. |
| Invalid source | 3 match. Transfer refuses and the original live destination remains readable. |
| Invalid target | 3 match. Transfer refuses and the original live source remains readable. |
| Self | 3 match. Transfer succeeds as a no-op on the source slot. |
| Vacant target | 3 differ. Linux attaches the source to the vacant destination. WASI refuses and keeps the source live. |

With two initially live slots and source `ABCD`, the initial
source read returns `A`. Duplicate then reads `B` from the
source and `C` then `D` from the destination around the
source close. Both descriptors used one source offset. The final
parent positions are source 4 and displaced destination 0. Both
move implementations refuse the post-transfer read at the old
source slot and read `B` then `C` from the destination.
Their final parent positions are 3 and 0. At the WASI rename
boundary, the original destination host descriptor becomes
`EBADF`, while the original source host descriptor remains
open and is bound to the new guest slot. Closing that guest slot
subsequently closes the original source's host descriptor.

For a vacant target the retained WASI host source stays open
during the refused `fd_renumber`. It reads `B` after the
refusal, while reads of the destination report bad-descriptor.
The Linux serial move instead reads `B` then `C` through
the destination. Its parent source position ends at 3, compared
with 2 for WASI. None of the cases changes any file bytes. These
effects distinguish assigning a vacant slot from replacing a
live one in the tested target profiles.

### Projection eligibility

Every coordinate permits all 49 ordered lane pairs, inclusive of
self pairs, giving 735 per projection. The four projections use
the same 15 shape/payload coordinates.

| Projection | Same | Different | Same here, different complete trace |
| --- | ---: | ---: | ---: |
| Follow-up bytes read through destination | 681 | 54 | 108 |
| Status of transfer | 699 | 36 | 126 |
| Ownership lifecycle | 573 | 162 | 0 |
| Complete normalized trace | 573 | 162 | 0 |

For empty and one-byte inputs, the initial source read exhausts
available data. The two follow-up byte lists are empty for both
duplicate and move in every distinct-live case at those payloads,
even though the original reference remains usable in one route.
For `ABCD` they differ as described above. The ownership
projection partitions this particular cohort in the same way
as the complete trace. An owner-state check alone still omits
values and event order from its observation contract. The
[full matrix](DESCRIPTOR-RENUMBER-INTERACTIONS-01/evidence.json)
keeps all classes, scope differences, and a first witness for
each diagnostic projection and case where needed. The categorical
counts fit a table. The experiment records categorical outcomes and file positions.

## Criteria, dependencies and next test

| Criterion | Checked result | Remaining work |
| --- | --- | --- |
| c1, broad feature roster | Retains the earlier [feature audit](FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md). | This study exercises a different interaction slice. |
| c2, link normalized vectors and verify material interactions | Test exact owner-preserving and owner-consuming effects across four target instances on the same fixture. The observed vacant-slot behavior refutes move composition without a live-destination or provider-specific premise. | Integrate typed ownership and exact provider negotiation in ordinary LLMLang. C1/C3 execution, concurrency, deployed authority, and all other target/provider/feature combinations remain unresolved. |

The scoped findings refine [DEP-004, DEP-007, DEP-016, DEP-019,
DEP-024 and DEP-039](../RESEARCH-DEPENDENCY-MAP.md).
[ADR-052](../../../draft/adr/052-ownership-and-memory-model.md)
fixes ownership, while [ADR-076](../../../draft/adr/076-target-profile-capability-bitset.md)
separates language availability from exact provider and grants.
One useful next experiment would bind a typed `move_to_live` or
`move_to_vacant` provider in the ordinary Toolchain and check
which exact proof obligations discharge the appropriate ownership
contract for both runtime adapters. Such a test must also check
physical source consumption and refusal handling. A test about
atomicity needs separate interleavings and runtime evidence.
The Linux executions share the same kernel. AArch64 and RV64GC are
Linux-user emulation and WASI runs in Node on the same host.

## Reproduction

The [runner](DESCRIPTOR-RENUMBER-INTERACTIONS-01/run.py) verifies
Git-pinned fixture files and exact prior compiler, linker, loader
and runtime identities. Use the extracted
[target tools and sysroots](../../compiler-and-translation/RT-13/POSITIONED-DESCRIPTOR-PORTABILITY-01/REPORT.md#reproduction-and-next-scope)
under the Toolchain research tool root, CPython 3.12.14 and the exact
Node v24.22.3 from the published setup. Use a writable temporary
directory such as `/dev/shm`. The retained
[raw receipt](DESCRIPTOR-RENUMBER-INTERACTIONS-01/raw-observation.json.gz)
includes artifact hashes, raw codes and host observations.
The complete raw observations from both seeds matched byte for byte.
The independent summaries also matched. The audit refused planted
changes to a source-slot probe, a parent offset and an omitted-import
call list.

```sh
study=research/research-management/planning-and-synthesis/DESCRIPTOR-RENUMBER-INTERACTIONS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --tool-root "$tool_root" > "$out/raw-$seed.json" || exit 1
  gzip -dc "$study/raw-observation.json.gz" | cmp - "$out/raw-$seed.json" || exit 1
  PYTHONHASHSEED="$seed" python3 -B "$study/audit.py" "$out/raw-$seed.json" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
