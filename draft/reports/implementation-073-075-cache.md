# U135 verification cache regression

This engineering checkpoint compares `92b052d5cdba7fbbe350cd54a429d079dce674a3`
and `77d63a7bc0e9cecff81b4b6f1e0fefe3526d89aa`. It leaves the
[previous probe measurements](../../research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/probes-fad805c6/README.md)
and research criteria unchanged. The [request observations](implementation-073-075-cache.csv)
give wall times in nanoseconds. Empty cells mean that metric was unavailable.

## Scope and trust

The local generation tier uses existing domain-separated generator keys plus
the running server image digest. It stores resolved calls, scalar projections,
Boogie chunks and state composition jobs. Recovery and publication replacement
discard in-memory selections and plans. Disk entries require the complete
current key and integrity digest, even on a slot collision. The owner-private
state directory remains trusted. The digest detects corruption and does not
authenticate a malicious local owner. An unavailable entry regenerates through
the normal path. The maximum payload storage is 4,096 slots times 512 KiB.
The full workspace plan, native cleanup evidence and floating point queries
stay outside this disk tier.

The request can reuse the digest of identical Boogie proof settings after
checking current inputs. The certificate route uses the existing file identity
tracker for executable digests. Proof admission still checks current public
requirements, direct pins, platform premises and selected providers. The
existing sequence marker binds the entire run row and proof key. The
certificate routes check their current queries. No history status becomes
a proof by itself. A disk generation hit conveys no verdict.

## Scale and timing

The [MCP driver](../build/server/tests/verification_cache_scale.py) reads the
[13 package widths](implementation-073-075-live-named.json). It creates
274 distinct scalar bodies and 262 bindings in SQLite. These are stand-ins
for the row and binding counts. They do not reproduce the maintained bodies,
cross-package topology, native builds or actual build selections.
Each binary runs once, baseline first, with a fresh store. Cold means the
first verify after apply. Warm repeats the revision before commit. Restart
reopens each package on a second daemon over the same state. Each cell
sums 13 HTTP requests. Process startup, apply and opening workspaces are
outside these times. In particular, the first generator lookup can move
server image hashing into apply. This single ordered run cannot establish
a general wall-time improvement.

| Phase | Base ms | Candidate ms | Base generation misses | Candidate misses | Candidate disk hits / attempts | Boogie batches per arm |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Cold | 23434.527 | 21481.077 | 287 | 287 | 0 / 274 | 13 |
| Warm | 8973.438 | 10238.810 | 0 | 0 | 0 / 0 | 0 |
| Commit | 14378.750 | 13337.980 | 0 | 0 | 0 / 0 | 0 |
| Restart | 16142.641 | 17618.774 | 326 | 26 | 300 / 300 | 0 |

Both binaries reported 274 verdict misses on cold verification and
274 hits without misses in each subsequent phase. All 39 generated source
digests and 13 publication versions matched across binaries. The driver
checks each candidate proof batch count against the timing journal.
Direct Z3 checks were zero throughout this scalar workload. The remaining
26 misses are in the memory-only plan tier. Restart generation work fell
but the request took longer. Warm verification was also slower in this
sample. Further profiling should separate disk decoding and hashing from
the cost of fresh generation and the SQLite and publication work.

## Controls

The [101-function replay](../../research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/reachable-1fdbc716/run.py)
uses two providers and 99 caller-side checks. It ran alongside other tests,
so its times are diagnostic only. Replacing one provider generated one
new function chunk and required one new verdict. Repinning changed the
selected dependency while preserving the caller's generated source. The
request reported 101 disk hits, three total generation misses, zero
function regenerations and 101 verdict hits. Repeating the old publication
in each of two clean stores ran two Boogie batches during client import and
one during the first verify. Each first verify had 99 verdict misses.
Repeat and commit then had 101 hits each and no proof batches. Import
batch counts come from the timing journal. Import has no workspace
cache response.

The [generation test](../build/server/tests/verification_generation_target.py)
restarts the daemon, corrupts local entries, changes the Linux ELF image
with an inert trailer, edits a binding and reopens the replacement.
The image control changes the conservative renderer fingerprint without
changing emitted source. Corruption caused regeneration with zero proof
batches. Image drift caused both generation and proof search. An intermediate
implementation disconnected disk lookup when clearing in-memory caches
after replacement. This test reproduced that failure and passed after
reconnecting the disk tier on reset.

The [package checks](../build/server/tests/package_certificates_target.py)
observed two checked Boolean certificates and 18 other sequence solver
checks on fresh stdlib import. A local verdict survived a new daemon with
only private markers and history. Changed row and solver image controls
required fresh checks. The [Alethe test](../build/server/tests/verification_certificate_target.py)
covered generation, local and imported replay, signed-range change and
checker failure. The [selected repin test](../build/server/tests/unified_selected_repin_e2e.py)
checks distinct target contexts and selected Linux receipts. No full cold
matrix, foreign or hardware qualification, or new platform support is
claimed. This checkpoint leaves U135 open.

## Reproduction

Linux x86-64, rustc 1.85.1, Python 3.12.14, Z3 4.13.3, Boogie 3.5.5
and .NET 8.0.34. Use the absolute tool paths and the cvc5 and Carcara
digests from the previous probe report. Build both revisions separately
with the command below. Set `base` and `server` to the saved binaries and
`out` to an empty output directory. Run the candidate tests from the
repository root.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
tests=draft/build/server/tests
scale=research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01
export PYTHONPATH="$tests:tools/bootstrap:tools"
python -B "$tests/verification_cache_scale.py" "$base" "$out/base.json"
python -B "$tests/verification_cache_scale.py" "$server" "$out/current.json"
python -B "$scale/reachable-1fdbc716/run.py" "$server" 100 "$out/repin.json"
for test in verification_generation_target verification_reuse_target verification_certificate_target package_certificates_target unified_selected_repin_e2e
do
    python -B "$tests/$test.py" "$server"
done
python -B "$scale/probes-fad805c6/guards.py" "$server"
python -B "$scale/reachable-1fdbc716/controls.py" "$server"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- proof_derivations:: cache_stats:: proof_receipts:: verification_runs:: proof_platform:: proof_certificates:: boogie_lower:: boogie_verify:: z3_solver:: transaction_tests::
```

The measured server SHA-256 values were
`18f3c3d5fe7592c33d2d98b9f9512cb53fe8adfe4ce12aec05da5b63b9c95603`
and `e78d8aa8d1ef1e4fcb4f56988eba7c0fe5158bca70facd8037c4ac4111c58715`.
