# RT-12 matched provider protocols and cache indexes

- **Registry study:** `snapshot-delivery-benchmarks`, criterion c3.
- **Experiment:** SNAPSHOT-PROTOCOL-INDEX-01.
- **Baseline:** `6855a0a2b6f65a743541d377dd8e5e19d8ca4232`.
- **Decision status:** Research only.

The [snapshot scale study](RT-12-PUBLIC-SNAPSHOT-SCALE.md) compares
assembly from local providers. Its three exact payload cohorts enable
a matched comparison at the delivery boundary. This study asks how
physical index size, response volume and observed latency change when
an admitted client uses individual HTTP objects, coalesced byte ranges
or one bulk response from the same immutable loopback provider.

## Preregistered comparison

| Criterion | Planned scope and falsifier |
| --- | --- |
| P1 · Match payloads and populations | Use the historical fixture generator at 16, 128 and 1,024 objects of 1,024 bytes. Each test requests the first selected object, one quarter of the closure in deterministic seeded order, or the full closure. All routes see the same order and bytes. A changed manifest, payload digest or membership falsifies the match. |
| P2 · Exercise actual protocols and two caches | Run real local HTTP GET requests with individual object, coalesced range and full bundle routes. Compare a fixed-width file index and a SQLite exact-key index over the same independently audited key/offset relation. Any unsupported route or mismatched object is an observed result. The independent oracle must reject a corrupted response and a response for a stale snapshot. |
| P3 · Align measurement | Use five ordered-shuffled trials per cell. Time a fresh connection and its verified lookup batch, with cache setup and verification boundaries stated. Record index footprint, delivered payload bytes, request counts and the measured peak Python allocation in a separate untimed run. Report per-size observed thresholds and ranges. Do not infer production throughput or a service-level upper bound. |

These are research protocol adapters on one host, with real loopback
HTTP and the exact historical public payloads. The provider serves an
immutable bundle during each trial. The client validates each requested
object independently. Cross-project permission, production server
integration and wide-area network behavior stay outside the experiment.

## Exact input and measurement boundary

Both runs recover the three historical manifest digests. The object
generator and its two defining constants match the original public Git
revision `39706dd20ace54c2873c46531eb28201589e5705` in the Python
syntax tree. The archived timing ledger advertises a different full
runner fingerprint from either Git revision. The new ledger preserves
all three fingerprints and uses the matching fixture definition,
manifest and independently checked object bytes for workload identity.

The bundle concatenates the same immutable object bytes in digest order.
The two cache indexes store the common mapping from full digest to byte
offset. Both indexes match every offset before measurement. Each trial
opens one index handle and a fresh HTTP connection. The individual
object protocol asks for one object per request. The range route merges
only adjacent requested offsets and checks every range header. The
bulk route fetches the full immutable bundle and checks the requested
objects at their pinned positions. The independent oracle compares
size, digest and all bytes of each object. A stale view is refused with
HTTP 412 and an altered object is refused by the payload check in
each cohort.

```mermaid
flowchart LR
    Q[Seeded exact object requests] --> F[Fixed-width or SQLite index]
    F --> O[Individual object GETs]
    F --> R[Coalesced HTTP ranges]
    F --> B[One full bundle GET]
    O --> V[Verify selected object bytes independently]
    R --> V
    B --> V
```

The diagram shows equal request intent and verification across physical
routes. The wall clock covers opening and consulting an index, making
the requests and verifying the selected bytes. Bundle and index creation
occur before timing. Warm operating-system file pages and the shared host
remain uncontrolled. Python allocation peaks come from one separate run
per cell with `tracemalloc`, spanning the client and local provider.
They exclude resident fixture setup, native allocations and kernel
network memory. Delivered bytes are HTTP response bodies only.

## Observed workload thresholds

Two complete runs each record 270 timed batches and 54 separate
allocation checks. Request selections, index sizes, body byte counts,
request counts and refusal controls agree exactly. Timings vary. At
quarter coverage, the bulk route has the lowest observed median for
every size and both index representations in both runs. The smallest
tested consistently favorable bulk populations are 4, 32 and 256
objects for the 16-, 128- and 1,024-object cohorts. The crossover between
one and quarter coverage was not sampled. A one-object read in the
1,024-object cohort consistently favors an individual object, delivering
1 KiB compared with the bulk route's 1 MiB. At full coverage, ranges
coalesce to one request with the same body size as bulk. The faster
median of those two one-request protocols depends on the index and run.

| Objects | Quarter objects | Individual / range / bulk requests | Individual / range / bulk body bytes | Fixed / SQLite index bytes |
| ---: | ---: | ---: | ---: | ---: |
| 16 | 4 | 4 / 3 / 1 | 4,096 / 4,096 / 16,384 | 640 / 8,192 |
| 128 | 32 | 32 / 24 / 1 | 32,768 / 32,768 / 131,072 | 5,120 / 20,480 |
| 1,024 | 256 | 256 / 188 / 1 | 262,144 / 262,144 / 1,048,576 | 40,960 / 94,208 |

With the fixed-width index at 1,024 objects and quarter coverage, seed
37 median times are 37.247 ms for individual requests, 31.771 ms for
ranges and 3.712 ms for bulk. The corresponding separate tracked
allocation peaks are 49,913, 60,449 and 1,088,955 bytes. Seed 91 median
times are 37.206, 31.236 and 3.404 ms. This quantifies the observed
memory and delivery-volume price of a latency advantage in the local
setting. Application response bytes, timings and resource measurements
for all cells are in the [seed 37 data](SNAPSHOT-PROTOCOL-INDEX-01/evidence-37.json)
and [seed 91 data](SNAPSHOT-PROTOCOL-INDEX-01/evidence-91.json).

![Loopback wall time by requested object count and protocol](SNAPSHOT-PROTOCOL-INDEX-01/timing.svg)

The figure uses seed 37 fixed-index results. Solid, dashed and dotted
lines identify individual objects, ranges and bulk. Each dot is the
median of five batches and the vertical bar spans the observed minimum
and maximum. Axes share a logarithmic time scale. The protocol choice
depends on request density, body bytes and client allocation budget.
The measurements are exploratory on a shared host and leave remote
transport arithmetic, authentication and production load unanswered.

## Reproduction and quality review

Use Linux x86-64, CPython 3.12.14, SQLite 3.53.1 and CPU affinity 4 on
the measured host. The [runner](SNAPSHOT-PROTOCOL-INDEX-01/run.py) starts
a loopback-only provider. The [comparison](SNAPSHOT-PROTOCOL-INDEX-01/compare.py)
checks exact workload and application-I/O outcomes separately from timing
and allocation differences. The [plot script](SNAPSHOT-PROTOCOL-INDEX-01/chart.py)
regenerates the figure from the archived receipt.

```sh
study=research/packages-and-ecosystem/RT-12/SNAPSHOT-PROTOCOL-INDEX-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" LC_ALL=C taskset -c 4 python3 -B "$study/run.py" "$ROOT" \
    > "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/evidence-37.json" "$study/evidence-37.json"
python3 -B "$study/compare.py" "$out/evidence-91.json" "$study/evidence-91.json"
python3 -B "$study/chart.py" "$study/evidence-37.json" > "$out/timing.svg"
cmp "$study/timing.svg" "$out/timing.svg"
```

Q1 and Q2 follow from the exact receipt, workload generator and pinned
comparison rules. Q3 and Q4 follow from separate response, query and
integrity observations. Q5 limits the thresholds to the tested
protocols, payloads and host. The SVG parses locally. Hosted Mermaid
rendering and separate technical review remain outstanding.
