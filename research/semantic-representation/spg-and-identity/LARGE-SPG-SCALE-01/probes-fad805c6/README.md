# U135 verification tool overhead

[Protocol](protocol.md) committed at d60c3e3c. A is the isolated
fad805c6d43b4164f02b52794607b7dd62224a76 server. B is
51759e3cd00b08178c5fafe78ed051c94b1ebb96. This study keeps U135 open.

## Results

**Repeat verification improved in both pairs.** Across 101 reachable
functions the median fell 23% and across 107 with eight selected
providers it fell 53%. All verification results, identities and cache
counts agreed across arms. [Per-stage medians and differences](observations.md)
are in milliseconds except counts and KiB. With two runs per arm the
median is the midpoint. The raw gzip SHA-256 is
`c240dccb73dedb6a17474a78c94bb210e7728c98fb9120a9a5576c9cc738f83f`.

| Median measurement | A | B |
|---|---:|---:|
| 101 first caller verify | 4004.052 | 3594.202 |
| 101 repeat verify | 2159.287 | 1653.848 |
| 101 repeat Boogie version total | 618.374 | 172.268 |
| 101 repeat additional input validation | 0 | 12.036 |
| 101 total over 25 requests | 58288.100 | 54199.586 |
| 107 first caller verify | 6748.173 | 3684.325 |
| 107 repeat verify | 4160.567 | 1946.195 |
| 107 repeat Boogie version total | 1996.322 | 203.972 |
| 107 repeat additional input validation | 0 | 26.533 |
| 107 total over three requests | 15606.174 | 8567.249 |

Ordinary Boogie version probes fell from 55 to 25, wide from 27 to 3.
A single caller verification or commit issued one instead of three or
nine. Z3 probe and solver counts did not change. On the 101 graph the
first caller verify recorded 6 generation hits and 102 misses, 2 verdict
hits and 99 misses. Repeat and commit each saw 7 generation hits, 101
verdict hits and no misses. Substitution cost one new body verdict.
Repinning changed exact provider contexts and forced 104 generation
misses while retaining 101 valid verdicts. The wide arm had 8 hits and
99 misses initially, then 107 verdict hits and no misses. Both clean
imports per run preserved provider checks. Nine further altered
observations were refused by `python -B falsify.py raw.json.gz`.

There were costs. Median largest sampled daemon RSS rose by 378 KiB
on the ordinary arm and 668 KiB on the wide arm. Single-provider repeat
rose 18.466 ms with no probe saved. Ordinary consumer commit improved
409.748 ms in one pair and regressed 281.012 ms in the other. Every
certificate arm generated one proof, replayed it on repeat and rechecked
it on commit. Replay and commit were respectively 4.437 and 5.225 ms
slower at the median. Certificate total time moved in opposite directions
across pairs. This path does not use Boogie and no causal attribution
is warranted. No release or broad workload conclusion follows. Deep
graphs, large deployments with other tool layouts, helper RSS and
long-lived memory remain open.

## What can be shared

Every selected scalar provider is verified independently before the
caller. Even when all verdicts hit, each Boogie check originally ran
both version tools, discovered the managed deployment, started a live
Z3 process to fingerprint its loaded dependencies, derived the proof
keys and restored only admissible evidence. The new
[probe scope](../../../../../draft/src/server/boogie_verify/probe.rs)
shares one successful Boogie version response within one synchronous
verify_revision. A new verify or commit always starts empty. A nested
scope saves and restores its predecessor. The guard cannot move to a
different thread. Imports outside this scope retain the original behavior.

Only a recognized Linux x86-64 .NET tool launcher with the embedded
Boogie 3.5.5 driver location is eligible. The two executable digests
in the source restrict eligibility for sharing. Neither digest grants
permission to verify, sets the version string or admits a proof. Unknown
wrappers, missing managed inputs, unrecognized runtime overrides and
unavailable identities take the ordinary probe path. Only successful
complete responses with the recognized version prefix can populate the
slot. Before and after a fresh probe the complete input snapshots must
match. A hit requires re-creating an identical snapshot. Snapshots keep
native paths, working directory, environment, discovered file roster,
tracked content digests, device, inode and change timestamps. The existing
digest layer also validates length and modification timestamps on file
cache hits. No clock-based expiry or persisted version memo is involved.

Arbitrary Z3 launchers can report a different command-line version from
the running solver. Each plan retains its own Z3 version probe and loaded
Z3 fingerprint. Boogie and .NET file discovery and fingerprinting for
verdict eligibility, environment and server digest binding, post-search
revalidation before saving, exact proof inputs, provider checks, receipt
integrity and replay of domain evidence remain unchanged. These checks
are independent of the version observation. Toolchain installation and
the host are trusted as in the original verifier. This mechanism does
not freeze a filesystem against concurrent privileged modifications,
establish a hermetic dynamic loader, or make an untrusted tool safe.
Other launcher builds should remain on the fallback until independently
reviewed. The data do not support sharing observations across requests.

## Matched workloads

The existing [101-function run](../reachable-1fdbc716/run.py) performs
25 measured HTTP operations including two clean recoveries, a provider
replacement and dependency repin. Two qualified calls and 98 exact local
calls reach a total of 101 implementations. The [wide arm](extra.py)
keeps 98 local leaves and raises qualified calls to eight, with 107
reachable implementations and 112 target-specific selection records.
The wide arm times the first caller verification after publishing its
providers, repeat and commit. Its providers already have local proofs.
The separate certificate arm uses the existing unsigned balance
construction test via ordinary HTTP and JSON state. The two graph arms
use file state. Each process has private state and receipts. A fresh
daemon does not imply a flushed host page cache.

The original A executable was retained and matched the digest of the
server built at the preceding checkpoint. A1 ordinary was measured before
B compilation. The driver resumed from A1, then ran its additional arms,
B1, B2 and A2. Preliminary runs to test the wide and certificate fixtures
are excluded. No measured outlier was removed. The extra fixtures use
explicit certificate tool paths. The 101-function runs use the initial
environment without those overrides. Matched executable hashes, raw ns,
journal counts and per-operation daemon RSS in KiB are in
[raw.json.gz](raw.json.gz). Largest sampled RSS is a lower bound. It
excludes child processes. Nested measurements overlap. In particular a
cold probe-input validation can warm the shared tracked-file digest
cache before the normal toolchain interval. Compare whole requests as
well as nested intervals. Two pairs in one debug environment do not
estimate production latency or statistical confidence.

## Controls

The [replay](replay.py) compares the exact public projection, selected
provider evidence, closure, proof source, verification counts and versions
to the prior checked records. Across matched arms it checks the same
journal counts for every event other than the Boogie version and new
input validation. The prior 42 mutation refusals still pass.

The [guard test](guards.py) works on private copies. Between the first
Boogie observation and the next provider it adds harmless whitespace to
the managed runtime configuration. The next plan probes again. All four
old verdicts miss. An appended byte changes the launcher image without
changing its reported version. This disables sharing and misses four
verdicts. Stable repeats can hit independently. Broken launchers and
invalid managed configuration fail verification with two independent
failed provider probes. Four corrupted local proof files cause four
misses. The earlier body, contract, provider and changed Z3 executable
controls also pass. The complete certificate target exercises signed
range refusal, wrong-range history, checker failure and clean import.

## Reproduction

Use rustc 1.85.1, Linux x86-64, .NET 8.0.34, Boogie 3.5.5 and Z3
4.13.3. Build each checkout at the same path with
`cargo build --locked --offline --features unified-conformance --bin llmlang-server`
from draft/build/server. Save the two binaries separately. Configure
BOOGIE, Z3 and DOTNET_ROOT as absolute paths. For the extra workloads set
LLMLANG_CERTIFICATE_CVC5 to cvc5 1.4.2 (282d5e0), SHA-256
`6aecddf466552b83bb5883756c7955e0c9d5ddcc6d7f45b48c2f6e06a741b102`,
and LLMLANG_CERTIFICATE_CARCARA to
[Carcara 1.1.0](https://github.com/ufmg-smite/carcara/releases/download/carcara-1.1.0/carcara-linux)
(5d817d8), SHA-256
`fcd06852931d36b13e6d3f7965c81a068f5cfe2f3c5e7da2d91af500f8f1bfda`.
Run from this directory with the repository Python environment.

```sh
work=$(mktemp -d)
bash pairs.sh /tmp/server-a /tmp/server-b "$work"
python -B replay.py "$work" "$work/raw.json.gz"
python -B replay.py raw.json.gz | diff -u observations.md -
python -B guards.py /tmp/server-b
python -B ../reachable-1fdbc716/controls.py /tmp/server-b
python -B ../reachable-1fdbc716/compare_mutations.py ../reachable-1fdbc716/raw.json.gz
python -B ../../../../../draft/build/server/tests/verification_certificate_target.py /tmp/server-b
```
