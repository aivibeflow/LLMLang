# Request-local parsing during verification

Tested on Linux against `ae66b64c9cf711992b759379075a903cb9f64030`.
The candidate implementation is `b5f1f08c74a418a659d3c8583d28419a78c3fc4e`.

## Where generation repeats

The existing [generation cache](../src/server/proof_derivations.rs)
already retains resolved call projections locally and backend plans in
memory. The generator key includes the domain, package, manifest, selection,
roots, source tables, relevant call rows and provider inputs. Native
verification adds its scoped context. Disk recovery of call projections
also requires the renderer digest and an intact local receipt. Backend
plans can contain refusals and subsequent validation still checks the
selected context. This change leaves plan lifetime and both keys intact.
There is no new durable evidence or cross-request authorization.

The same typed prototype and named body are parsed many times while
preparing those inputs and checking the graph. Two successful parser
outputs can be reused inside one synchronous record-check scope.

* The prototype key is the complete serialized effective manifest and
  signature text, including registry, language edition and dependency
  pins. Legacy edition adjustment precedes lookup. The supplied signature
  digest is compared on every resolution. Callers get independent typed
  values.
* The named form key is the exact source text after checking the sole
  supported text version and size. The parser accepts only that string
  and returns a grammar case and capture map. All reference resolution,
  canonical projection and contract checks continue outside the parser.

Both maps together retain at most 512 entries and 2 MiB of logical data
(encoded prototypes plus named text and captured strings). This excludes
allocator and container overhead. Parsing failures do not populate them.
A full cache falls back to regular parsing. Nested scopes start empty.

## Matched workload

Follow the [build instructions](implementation-069-same-store-admission.md)
for each revision. With both binaries available, from `draft/build/server`
run the following with assertions enabled.

```sh
work=$(mktemp -d)
python3 -B tests/verification_same_store.py "$base" "$candidate" "$work" file --profile-parsing &
fp=$!
python3 -B tests/verification_same_store.py "$base" "$candidate" "$work" sqlite --profile-parsing &
sp=$!
wait "$fp" && wait "$sp"
```

Each pair starts from separate empty directories. The driver uses HTTP MCP
on the maintained Linux framing graph and includes a same-version stdlib
pin edit before the first framing verify. It uses the same F80 and scalar
authoring controls as the earlier comparison. The timing and bounded
identity journals are enabled in both builds. The driver saves request
counts and timings in requests.json, phase and sampled sequence identities
in phases.json and all counters in ci.

## What is measured

The totals include four create requests, five applies, four imports, five
opens, eight verifies and five commits. They include a rejected retired
intrinsic edit and a failed numerical mutant commit. A separate direct
MCP corruption probe runs after the measured requests. It appends
noncanonical bytes to the selected stdlib manifest in the disposable
store and requires live validation to reject the next framing verify.
The phase breakdown below combines stdlib and framing only. Each daemon
is measured with Linux process ticks, excluding solver children. Wall
time includes the HTTP round trip. One run per build and store, with the
stores running concurrently, measures work counts more reliably than
latency. The paired binaries had SHA-256 digests

```text
base       9a991ee85a6ef7425e819673010ebf32249ee26b037676f4be8e684c3cacab68
candidate  1298e7cd62cffc81af959ca4ecca7939c85e2b69d695c48eeddf230173d553b9
```

## Results

Both stores avoided 103,819 prototype parses and 4,017 named form parses
per replay. Each old parser call maps to a fresh parse or a hit, checked
per request. Encoding and lookup times include cloning the result on
hits. They exclude inserting new entries. Times are rounded milliseconds.

| Store | Work | Count before → after | Time before → after |
| --- | --- | ---: | ---: |
| file | parse signature | 104742 → 923 | 1968 → 19 |
| file | encode prototype | 0 → 104742 | 0 → 170 |
| file | lookup prototype | 0 → 104742 | 0 → 329 |
| file | parse named form | 4195 → 178 | 2679 → 200 |
| file | lookup named form | 0 → 4195 | 0 → 11 |
| sqlite | parse signature | 104742 → 923 | 2032 → 17 |
| sqlite | encode prototype | 0 → 104742 | 0 → 158 |
| sqlite | lookup prototype | 0 → 104742 | 0 → 301 |
| sqlite | parse named form | 4195 → 178 | 2635 → 154 |
| sqlite | lookup named form | 0 → 4195 | 0 → 14 |

| Store | MCP operation | Requests | Wall ms before → after | CPU ms before → after |
| --- | --- | ---: | ---: | ---: |
| file | import_package | 4 | 13469 → 14013 | 12720 → 13160 |
| file | apply_change_set | 5 | 4376 → 5459 | 4340 → 5450 |
| file | open_workspace | 5 | 5844 → 8416 | 5810 → 8380 |
| file | verify_workspace | 8 | 30934 → 34231 | 29370 → 32770 |
| file | commit_workspace | 5 | 17633 → 11814 | 17090 → 11430 |
| file | total | 31 | 72280 → 73944 | 69340 → 71190 |
| sqlite | import_package | 4 | 13420 → 12752 | 12450 → 11760 |
| sqlite | apply_change_set | 5 | 4684 → 4149 | 4610 → 4120 |
| sqlite | open_workspace | 5 | 7609 → 6210 | 7580 → 6150 |
| sqlite | verify_workspace | 8 | 30672 → 30539 | 29280 → 28700 |
| sqlite | commit_workspace | 5 | 17744 → 11653 | 17200 → 11320 |
| sqlite | total | 31 | 74148 → 65319 | 71130 → 62050 |

| Store | Package phase | Wall ms before → after | CPU ms before → after |
| --- | --- | ---: | ---: |
| file | cold | 9126 → 10305 | 8670 → 9910 |
| file | warm | 10285 → 9910 | 10250 → 9830 |
| file | commit | 17171 → 11513 | 17030 → 11390 |
| file | restart | 10300 → 12948 | 10220 → 12880 |
| sqlite | cold | 9815 → 10344 | 9440 → 9960 |
| sqlite | warm | 9474 → 9182 | 9440 → 9120 |
| sqlite | commit | 17312 → 11321 | 17120 → 11250 |
| sqlite | restart | 10283 → 9587 | 10210 → 9460 |

File elapsed time rose 2.3% and SQLite elapsed time fell 11.9%. The
measured parser and lookup steps fell from about 4.65 s to under 0.75 s
on both stores. Other work varied considerably, including the same 833
dump scans and 1,035 function validations. The mixed whole-run results
do not establish a general speedup.

## Evidence and refusal controls

Each store and build recorded 17 CI entries. All operation counters,
history miss reasons, selected versions, returned identities and
obligation/context samples matched. Within each build and store the
sampled checker identities also matched through restart. The bounded
journal captured 9 stdlib sequence keys, 16 cold framing keys and 32
framing keys on each later phase. All sampled cold keys recurred.

* Generator hits/misses were 69/18, disk hits/misses were 6/4 and verdict
  hits/misses were 406/73. The 31 requests generated resolved calls seven
  times, verification plans twelve times and validation plans nine times.
  These stage counts include work outside the journaled operations.
  Neither warm package verify nor either package commit generated a new
  verification plan. The two restart verifies each generated two.
* Direct Z3 starts stayed at 80, including 10 in import verification, 3
  cold stdlib, 52 cold framing, 5 F80 preview and 10 deliberate mutant
  checks. The scalar preview started one Boogie batch. All warm, commit
  and restart checks of the maintained packages started zero solvers.
* Local history supplied 156 rows. There were no package hits or certificate
  rechecks in this selection. Of 96 history misses, 44 found secondary
  receipts. The same-pin edit left all 54 first framing lookups without
  candidates. Across all operations there were 60 absent candidates and
  36 unadmitted ones. The earlier unedited replay saw 8 and 88 respectively.


## Supplemental checks

The candidate passed six record-check unit tests and these separate
focused MCP controls.

* `verification_record_checks_target.py` checked both stores with
  direct starts 1, 0, 1, 1 for first verification, damaged receipt with
  intact provenance, damaged receipt and provenance, then missing files.
* `unified_lifecycle_repin_e2e.py` exercised transitive provider changes,
  stale build inputs, conflicting commit, effect rollback, file repin
  and cold selection recovery.
* `package_certificates_target.py` rechecked two shipped certificates
  and observed 19 distinct cold query wires versus 21 with damaged
  certificates in the independent fixture.
* `verification_proof_trace.py --pairs 1` exercised changed premises,
  incompatible provider, toolchain mismatch, unchecked import and
  restored receipt cases. No full CI run was performed.

## Separate serial File probe

Two attempts to measure a warm File restart from a different launcher
failed the zero-start assertion. Each produced 62 direct checks. The
sequence checker fingerprints the sorted process environment as well as
the server and solver. For the same framing obligation and context,
the initial candidate and the two extra probes recorded these different
toolchain digests in order.

```text
a2f9dce6ba549c4160e192b9f7ea857250083a00803727f518130a5d7433e812
3326730f5e8e732b97eb02748f6f3e4402d327a1ff1098f3c484b0770ab45f98
3a7402ddb0a3672d94dc914133692a43f3380e0d203f5dc52171ccec153f176d
```

These probes were excluded from the matched comparison. The additional
serial check pinned the Python driver and its daemon children to CPU 2,
opened each existing File store with separate journal paths, then
verified framing three times without another environment change.
Both builds correctly missed with the changed checker context and
reused 52 local rows per subsequent verification. The sampled sequence
keys remained exact within each serial run.

| Framing verify | Direct Z3 per build | Wall ms before → after | CPU ms before → after |
| --- | ---: | ---: | ---: |
| Changed environment | 62 | 8455 → 8041 | 7540 → 7200 |
| Warm | 0 | 6271 → 5821 | 6230 → 5770 |
| Repeat | 0 | 6662 → 6733 | 6630 → 6660 |

A useful next measurement would separate live dump decoding from
graph reconstruction under identical bytes. Every live read and
membership check remains in place.
