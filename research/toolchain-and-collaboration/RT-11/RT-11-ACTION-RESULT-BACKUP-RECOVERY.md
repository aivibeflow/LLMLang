# RT-11 — Exact action result recovery from a copied cache

- **Registry study:** `build-action-authority`, criterion c2.
- **Experiment:** ACTION-RESULT-BACKUP-RECOVERY-01.
- **Status:** Executed for complete and incomplete stopped-cache backups.
- **Evidence:** Actual GCC action, REAPI encoding, authorized HTTP cache observations and linked native probes.
- **Baseline:** `4f0908b796ada99484305135f31e53498825a714`.
- **Decision status:** No production integration or policy selected.

## Problem and hypotheses

An action-cache record associates a request with its delivered files.
Those files have separate content addresses. A copied cache can retain
the action record and its original input data while omitting a required
output. The [preregistered experiment](ACTION-RESULT-BACKUP-RECOVERY-01/protocol.json)
asks which observations distinguish complete reusable results from that
condition using the same authentic key.

The complete backup should reproduce both exact outputs. A missing
required object must prevent the independent client comparison from
qualifying reuse. If supplying the missing clean-build object restores
the action, the fixture distinguishes unavailable content from a changed
action key. A changed byte, a divergent native result, successful reuse
without every required output or an original stopped-cache mutation
would falsify these claims.

## Prior art and alternatives

The [earlier authorized transport study](RT-11-AUTHORIZED-ACTION-TRANSPORT.md)
registers an exact ordinary LLMLang ELF and header in the same service,
then tests visibility after restarting its original directory.
The [static archive experiment](RT-11-STATIC-ARCHIVE-ACTION-IDENTITY.md)
compares source and foreign-library identity across ordinary native
builds. This study addresses a different prerequisite. It recovers an
authorized result from a separately restored directory and independently
compares its complete outputs with a second real compiler action.

One possible client can trust the action response alone. The independent
comparison additionally retrieves all required outputs, checks their
sizes and SHA-256 values, and compares bytes with the clean local build.
The comparison remains applicable whether a service validates action
references eagerly or whether absence only appears during output retrieval.

## Formal model and assumptions

The [public fixture](ACTION-RESULT-BACKUP-RECOVERY-01/action.c) is a
freestanding C17 action compiled to one x86-64 object. It has a single
[local header](ACTION-RESULT-BACKUP-RECOVERY-01/choice.h), also delivered
with the object. The same compiler and arguments run in two independent
directories. The observed dependency output lists the source and the
local header. The scope binds GCC, its C front end and assembler by
image digest. It does not enumerate all host and tool runtime inputs.

The experiment serializes the actual command vector, a declared input
directory and the action using the same pinned REAPI descriptor. The
ordinary authenticated `bazel-remote 2.6.4` HTTP service stores this
action, its inputs, both outputs and the matching ActionResult. A
single account pair exists only in the disposable loopback fixture.
The source service stops before each directory copy. Both copies are
then served separately using the same ordinary cache configuration.

```mermaid
flowchart LR
    A["Two clean runs of the exact C action"] --> B["Match actual object and copied header"]
    B --> C["Authorized result and content upload"]
    C --> D["Stop source cache and copy its data"]
    D --> E["Complete backup"]
    D --> F["Backup excludes one required object"]
    E --> G["Fetch action and every addressed byte"]
    F --> H["Observe missing result and object"]
    H --> J["Restore the exact object through authorized upload"]
    J --> G
    G --> K["Link and compare the recovered native result"]
```

## Results

| Cache state | Action lookup | Header lookup | Object lookup | Qualified exact result |
| --- | ---: | ---: | ---: | --- |
| Authenticated origin after upload | 200 | 200 | 200 | Yes |
| Separately copied complete backup | 200 | 200 | 200 | Yes |
| Separate backup missing the object | 404 | 200 | 404 | No |
| After authorized upload of the exact object | 200 | 200 | 200 | Yes |

The two clean output inventories match byte for byte. The header
has 30 bytes and the object has 1,096. The original stopped cache
contains seven distinct content objects and one action record. The
header occupies one address because it serves as both an input and
an output. All six named REAPI and source input lookups return 200
throughout the comparison. The exact action and result bytes are
retained in the receipt. The separate [compiler probe](ACTION-RESULT-BACKUP-RECOVERY-01/probe.c)
linked the returned object from the complete and repaired directories.
Both produced the independently expected sequence
`[37, 37, 81, 81, 81]` over `[-53, -1, 0, 1, 61]`.

### Negative result and recovery

The incomplete copy excludes the single stored object identified
by its exact content digest. Every other original cache file is
present with the same bytes. Its action lookup returns 404, while
the header and all action inputs remain readable. An authorized
upload of the object from the independent clean build restores the
action lookup immediately. The retained ActionResult requires no
rewrite. Neither destination changes the original stopped cache.

## Reproduction

Use Linux x86-64, CPython 3.12.14, GCC 14.2.0, Python Protobuf 6.33.4,
protoc 33.4 and the pinned cache image from the
[authorized transport study](RT-11-AUTHORIZED-ACTION-TRANSPORT.md).
The [runner](ACTION-RESULT-BACKUP-RECOVERY-01/check.py) rebuilds the
exact REAPI descriptor. It accepts a prepared pinned cache binary or
fetches it into a Linux memory file and checks its digest. The two
[raw](ACTION-RESULT-BACKUP-RECOVERY-01/replay-37.json)
[receipts](ACTION-RESULT-BACKUP-RECOVERY-01/replay-91.json) retain
the different physical storage suffixes. The independent
[comparison](ACTION-RESULT-BACKUP-RECOVERY-01/compare.py) checks
the selected object against its digest-backed storage name and
recomputes the byte-identical [logical summary](ACTION-RESULT-BACKUP-RECOVERY-01/evidence.json).

```sh
study=research/toolchain-and-collaboration/RT-11/ACTION-RESULT-BACKUP-RECOVERY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --archives "$REAPI_ARCHIVES" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" | cmp "$study/evidence.json" -
```

The table presents categorical dispositions and exact sizes directly.
There is no timing experiment. Hosted diagram rendering and separate
human review remain pending.

## Limitations and decision boundary

The observed classifier supports byte determinism for this exact
small native fixture. The copies represent complete and incomplete
backups of a stopped service. They leave concurrent backup, power-loss
durability, cache eviction and authority beyond the fixture open.
The proof of complete delivery comes from authentic bytes and clean
comparison, with native behavior separately checked. It supplies no
general semantic equivalence across compiler implementations or
protected artifact signatures.

The wider criterion still requires a normal LLMLang result admission
path, exact dependency discovery across supported targets, and
authorized remote reuse or refusal after real tools and registries
change. This experiment qualifies the maintained external service
and places the completeness requirement at the ordinary recovery
boundary. [PLAN §3.3](../../../PLAN.md#33-semantic-build-and-cache-graph) · [Stage 3 registry](../../research-management/registry/stage-3.json)

## Traceability

All recorded commands operate on disposable local data and the
scope's genuine released service. No Toolchain gate or policy changes.
