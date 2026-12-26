# U135 maintained verification requests

This follow-up to the [scalar width probe](implementation-073-075-cache.md)
compares the published `195c55f2fdc7f4de9163b5f06340bae08b0f4109`
server with `adc6882d99ae77865ee61fc3908df439d483a870`. The [inventory](implementation-073-075-live-named.json)
supplies identities and counts. The composed package directories were
unavailable here. The [HTTP driver](../build/server/tests/verification_maintained_cache.py)
uses reconstructed unified archives. It checks version, imports, full
functions digest, function count, distinct bound implementation digest
and count via inspect_spg after import and again after commit. It compares
the complete publication projection digest across first verify, repeat and
restart. These checks leave execution targets and proof scope unchanged.

## Work eliminated

The mandatory unified gate already derives the candidate manifest and
compares its version and projection with the stamped row. Use that result
for the same request's diagnostic after membership and lifecycle validation.
The historical fallback still computes its optional projection. The build
closure still walks each target independently. Each walk now retains one
signature resolver per reached unified owner, built from its manifest and
function signatures. Calling the same named signature resolver used to copy
all tables, including implementation bodies and verification history, at
every reached function. Neither change retains a graph across requests.
Commit repeats validation and checks the final stamped candidate.

## Measurement

Each group starts two isolated SQLite stores in parallel, one per server.
Imports use the same archive bytes and recursively load missing providers.
Cold means first workspace verification after import. Warm repeats the
revision. Commit verifies again. Restart opens the committed publication
on another daemon over that arm's state. The [request observations](implementation-073-075-maintained-cache.csv)
separate import, open and reopen. Times exclude daemon launch and inspection.
CPU measures daemon user and system ticks via Linux procfs, excluding
solver children. Wall times include those processes and contention with
authoring, compilation and tests on four shared cores. These are single
observations. Nested timing events overlap. Empty cells indicate unavailable
metrics. Import lacks workspace counters, so solver counts for import come from the
Boogie and Z3 batch and direct Z3 timing events. Workspace start counts
were also compared with these events.

### Combined observations

Both arms matched on 85 recorded requests each, including provider
imports repeated in fresh groups. The four groups cover 118 functions
and 114 distinct bound implementations through restart. Each row below
sums 11 workspace requests, excluding imports and open calls.

| Phase | Base wall s | New wall s | Base CPU s | New CPU s | Verdict hits | Boogie batches | Direct Z3 checks |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First verify | 473.908 | 424.472 | 369.44 | 338.86 | 76 | 3 | 57 |
| Warm verify | 425.875 | 369.496 | 362.92 | 316.36 | 144 | 0 | 0 |
| Commit | 512.533 | 457.724 | 414.54 | 385.33 | 144 | 0 | 0 |
| Restart verify | 479.063 | 427.606 | 390.41 | 315.17 | 144 | 0 | 0 |

Both arms recorded the same hit/miss pairs below. The disk column is a
subset of generation. History lookups use verification_runs. Each of
the 52 successes used a local row. Package rows, generated certificates,
replayed certificates and certificate rechecks were all zero on these
workspace requests. The separate certificate fixtures below exercise
those routes.

| Phase | Generation | Disk | Verdicts | History |
| --- | ---: | ---: | ---: | ---: |
| First verify | 46/25 | 0/14 | 76/68 | 0/64 |
| Warm verify | 60/0 | 0/0 | 144/0 | 52/12 |
| Commit | 60/0 | 0/0 | 144/0 | 52/12 |
| Restart verify | 44/28 | 37/0 | 144/0 | 52/12 |

Across imports each arm also started one batch and 31 direct checks.
Restart had 37 disk hits and no disk misses. Warm projection fell from
39.178 to 20.246 s. Dependency upgrade still accounted for 192.282 s
warm and 216.247 s on restart. Aggregate improvements coexist with
individual regressions below.

### Seven-package group

The paired3 group covers 33 maintained functions and 29 distinct bound
implementations. Both arms returned identical version hashes, imports,
statuses, complete projection digests and workspace cache statistics for
49 calls each. The libc status was PARTIALLY_VERIFIED. The builtin,
syscalls and 0009 programs recorded assumptions. The others were VERIFIED.

| Seven calls per row | Base wall s | New wall s | Base CPU s | New CPU s | Base projection s | New projection s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Import | 37.519 | 39.716 | 15.14 | 16.81 | | |
| First verify | 46.219 | 47.861 | 14.45 | 14.42 | 1.912 | 1.691 |
| Warm verify | 33.211 | 32.927 | 12.77 | 11.57 | 3.017 | 1.659 |
| Commit | 40.008 | 44.197 | 15.07 | 15.18 | 2.882 | 2.616 |
| Restart verify | 56.678 | 36.909 | 19.86 | 13.58 | 2.145 | 0.950 |

Each arm started one Boogie batch and one direct Z3 check on import.
First verification started three batches and two direct checks. Each
of warm, commit and restart reused 17 verdicts with zero starts. Restart
had 27 disk generation hits and no disk misses. It also recorded 16
generation misses outside that tier. No verification_runs rows or
certificates were reused in this group.

Warm verification still checks providers, publication closure and
toolchain identity. Dependency upgrade alone took 12.696 s of the new
32.927 s warm total and Boogie version probes took 2.820 s. On libc the
warm request regressed from 13.456 to 19.165 s, including a change in
dependency upgrade from 4.463 to 8.941 s. The aggregate commit and first
verify also regressed in elapsed time. On restart, in-memory plans are
gone, and the first disk lookup needs a new process's server image digest.
The projection component decreased in aggregate. Most of the restart
difference is outside it. This sample cannot isolate a general speedup.

### Reviewed stdlib

The hosted group adds 25 functions and 25 bound implementations. Both
arms loaded builtin and syscalls first, then the same reviewed stdlib
publication. They matched on the same identity and cache checks. Its
PARTIALLY_VERIFIED result remained unchanged. Import started ten direct
Z3 checks. The first workspace verification reused 30 verdicts and
started three checks. Each subsequent request reused 33 verdicts with
no solver starts. Restart recorded four disk generation hits, no disk
misses and three generation misses outside that tier. This reconstructed
publication had no certificate rechecks in workspace responses.

| Request | Base wall s | New wall s | Base CPU s | New CPU s | Base projection s | New projection s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| First verify | 93.042 | 74.055 | 41.10 | 40.94 | 4.892 | 3.437 |
| Warm verify | 61.461 | 38.807 | 41.01 | 25.30 | 2.622 | 1.248 |
| Commit | 95.267 | 49.061 | 41.88 | 26.95 | 6.971 | 1.106 |
| Restart verify | 67.890 | 86.338 | 45.91 | 42.44 | 2.935 | 2.078 |

Restart regressed in wall time despite lower daemon CPU time. The
dependency upgrade stage rose from 31.905 to 53.967 s. Two workspace
obligation generation events on the new server took 8.257 s in total.
Freshness checks and workspace planning remain costly even at zero
solver starts. Differences outside the changed code and concurrent load
limit attribution.

### Hosted consumers

The hosted3 group adds four scalar stdio implementations and one
hello-world entry, all bound. The ordinary hello-world request first
returned PROCESS_CASES_PENDING on both servers. For the measured group
I started fresh stores and requested the five required process cases on
all hello-world verification and commit calls. Status stayed
TESTED_WITH_ASSUMPTIONS for hello-world and ASSUMPTIONS_RECORDED for
stdio. These cases still run on a proof cache hit.

| Two calls per row | Base wall s | New wall s | Base CPU s | New CPU s |
| --- | ---: | ---: | ---: | ---: |
| First verify | 82.187 | 80.370 | 62.75 | 62.95 |
| Warm verify | 89.239 | 80.316 | 67.38 | 63.10 |
| Commit | 86.139 | 95.826 | 67.40 | 75.52 |
| Restart verify | 116.578 | 96.721 | 87.27 | 52.47 |

Both arms required ten direct Z3 checks on stdlib import. All four
workspace phases then reused 20 verdicts each with no solver starts
or certificate rechecks. Restart had four disk hits without misses.
Commit regressed in CPU and wall time. The candidate spent 57.702 s
on dependency upgrade during commit against 49.955 s in the baseline.
Projection time increased on repeat, commit and restart for this pair.

### Framing

The framing group uses the 55 functions and 55 distinct bound
implementations from `active_size_closure.py` action `framing`, using
the above reviewed providers and the maintained 55 pins. Its published
version is `f405fb9312b8637d040472a7d3029a339282185fac11d32959e3cc652bca1f0a`.
This brings verification and restart coverage to 118 of 274
functions and 114 of 262 distinct bound implementations across 11
packages. Framing remains PARTIALLY_VERIFIED.

| Request | Base wall s | New wall s | Base CPU s | New CPU s | Base projection s | New projection s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| First verify | 252.461 | 222.186 | 251.14 | 220.55 | 19.720 | 14.250 |
| Warm verify | 241.965 | 217.445 | 241.76 | 216.39 | 29.805 | 13.330 |
| Commit | 291.119 | 268.640 | 290.19 | 267.68 | 24.239 | 15.577 |
| Restart verify | 237.917 | 207.638 | 237.37 | 206.68 | 24.454 | 10.504 |

The first request in each arm had 22 verdict hits and 52 direct
Z3 starts. Those starts accounted for only 0.483 s of the candidate's
222.186 s. Both repeat requests had 74 verdict hits including 52 local
verification_runs rows, 52 checks avoided and zero starts. Neither arm
rechecked certificates on these calls. The candidate still spent
112.823 s in dependency upgrade and 13.330 s in projection on repeat.
The aggregate hit count includes local run hits. Adding them again
would overstate the reuse. Commit and restart reproduced those counts
in both arms. Restart had two disk hits and no disk misses, plus four
generation misses outside that tier. The driver checks that the 52
local rows still avoid the associated checks after reopening.

### Additional authoring evidence

The above totals exclude libm and the compiler. The baseline libm
authoring recipe staged all 121 implementations and checked the 118
common prior pins. The ordinary `numbers` loop completed 101, 161,
346, 353, 355, 357, 360 and 360 of 362 floating checks. The last
request had 376 verdict hits, 11 local rows, 28 direct Z3 checks and
status UNKNOWN. The recipe stopped on lack of progress. These are
authoring observations only. A new baseline daemon using the ordinary
resume action first reported two disk generation hits and zero verdict
hits, with 1,089 direct starts and 160 completed checks. Floating proof
keys include the full process environment. Equality across separate
launches was unconfirmed. No failed or partial result was used as proof.
With the same saved workspace the subsequent resume requests completed
166, 168, 169 and finally all 362 floating checks. The successful
verification used 1,141 new direct checks, 471 verdict hits and 11 local
rows. The recipe checked 22 lanes and committed exactly the maintained
libm version `a8d5a70d86c5d6d0570a61fd490a5e162ecbf9cfc1adb94796917dffa4313a27`.
This prior work is excluded from the timing totals.

### Paired libm checkpoint

The [libm trace](implementation-073-075-maintained-libm.csv) keeps
separate rows for each arm because of deadline-dependent progress.
Both isolated stores imported that same libm publication, passed the
121-function and 113-binding inventory checks and opened the workspace.
Together with the 11 complete packages that covers 239 functions and
227 bound implementations through import. The first three baseline
and four candidate verification responses all returned UNKNOWN. They
shared the complete projection digest. Each failed only with pending
floating deadline checks. No repeat, commit or restart result is claimed.
The running processes received no seeded receipts.

The first baseline request took 327.743 s with 1,085 direct checks and
724 verdict misses. The first candidate request took 297.101 s with
1,046 direct checks and 736 misses. Each had zero verdict hits. The
projection stage took 37.349 and 5.818 s respectively. The solver took
236.161 and 236.814 s. The next requests each used 11 local rows.
There were no Boogie batches or certificate rechecks. Comparing the
time of one incomplete pass cannot establish a speedup to verification.

To reproduce, run the commands below on a new authoring directory.
If the recipe stops after a deadline-only pass without increasing its
verified count, the same recipe supports the resume command shown.
Use the published tree only after the recipe has written libm.json
with the expected version and checks.

```sh
python -Bu tools/bootstrap/active_size_closure.py "$base" "$out/numbers" numbers --store sqlite
# Only on an interrupted deadline series with an existing staged.json
python -Bu tools/bootstrap/active_size_closure.py "$base" "$out/numbers" resume --store sqlite
# Run the paired driver below with set -- libm and the following root
archives="$out/numbers/state/packages"
```

The 35-function compiler requires the
final guarded launcher publication. A partial compiler is ineligible.

## Proof controls

Both servers emitted identical nine-row cache journals in the separate
[Alethe regression](../build/server/tests/verification_certificate_target.py).
Fresh creation took two direct Z3 checks. Local replay and commit each
rechecked one certificate with zero direct checks. A fresh import with
the producer unavailable rechecked one package certificate and still ran
one independent check. Replacing the checker with a failing executable
caused two checks. The signed-range negative and wrong-range history
controls each used two checks and rejected the candidate. The test now
asserts exact counts for the successful MCP responses, including fallback.

The [package test](../build/server/tests/package_certificates_target.py)
observed two checked shipped Boolean certificates and 18 other sequence
solver checks. With a corrupt payload and a swapped payload the exact
queries reached Z3. These fixtures are separate from the reconstructed
archives. The [generation test](../build/server/tests/verification_generation_target.py)
checks replacement, disk corruption and changed renderer image. The
[reuse test](../build/server/tests/verification_reuse_target.py) exercises
apply and changed solver inputs. For its floating caller it now restarts
a JSON daemon three times, keeping the process environment fixed,
changing one inert variable and restoring it. Both binaries recorded
two disk generation hits at each restart. Verdict hits were 5, 0 and 5,
and direct Z3 checks were 0, 15 and 0, cross-checked against the timing
journal. This isolates the environment sensitivity without attributing
the separate libm outcome to a particular variable.
No new authority attaches to a cache
hit, status field or archive.

The selected repin test, probe guards and reachable-provider controls
also passed, including the stale selected provider, target context,
changed body, public contract and Z3 image cases. The focused Rust
selection from the earlier report plus publication::tests:: passed
35 tests. All seven earlier MCP scripts passed.

## Reproduction

Use the [previous build and tool setup](implementation-073-075-cache.md#reproduction)
on Linux. The measured server SHA-256 values are
`e78d8aa8d1ef1e4fcb4f56988eba7c0fe5158bca70facd8037c4ac4111c58715`
and `6f3df30f0ac91d17719cbe3b1c5c02335403f514ae1a0b660ff8972a843f1300`.
Use a fresh output directory for each invocation. The archive root contains
one directory per package with its published `@unified` directory inside.
The driver never seeds the verifier state with proof cache files.

I used the reviewed Linux providers in
[regenerate_size_roster.author](../../tools/bootstrap/regenerate_size_roster.py),
copied builtin and syscalls into the input file catalog for
[active_size_closure](../../tools/bootstrap/active_size_closure.py)
action `private_consumers`, and took the four consumers from its SQLite
publication tree. The two hosted consumers came from the same Linux
provider recipe as stdlib. The linux_net publication came from
`expand_size_catalog.linux.network.check_backend` with SQLite, equality
and levels (0,). Both arms read copies of these same publications.

```sh
driver=draft/build/server/tests/verification_maintained_cache.py
set -- balance_ops calculator_ops linux_net builtin syscalls libc 0009-syscall-hello-world
python -B "$driver" "$base" "$archives" "$out/base" "$@" &
baseline=$!
python -B "$driver" "$server" "$archives" "$out/current" "$@"
wait "$baseline"
# Repeat with fresh output directories for each of the following groups.
# hosted   set -- stdlib
# hosted3  set -- bootstrap_scalar_stdio 0001-hello-world
# framing  set -- bootstrap_spg_framing
```

This targeted comparison leaves U135 open. No final matrix, target support,
hardware, foreign or native qualification is inferred.
