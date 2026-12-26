# Same-store proof replay and signature validation

Measured base `c7c5ef3fbd239d4dad047f3155e6020c16748046` and implementation
`188fe62106a57213f4df6f0b0ba5436086deee7b`. The
[bounded trace](implementation-069-ci-proof-identities.md) identifies
repeated work. It supplies no proof authority.

## Admission boundary

In each backend a fresh HTTP daemon imports the maintained Linux framing
selection (builtin, syscalls, stdlib and bootstrap_spg_framing). The test
pins all four VersionHashes from the active fixture, verifies twice and
commits stdlib and framing, then reopens both after a process restart.
Each binary has its own empty store. Numeric and authoring controls have
a separate store. Only the daemon restart reopens existing data.

The existing verifier already eliminates every measured warm, commit and
restart solver start. The repeated derivation is in package admission.
A single synchronous record-check scope now remembers successful named
text vs resolved signature checks by the complete serialized JSON pair.
Each reference still resolves against its manifest and checks its hash.
The scope retains at most 512 keys and 2 MiB of encoded key bytes. Full
budgets fall back to ordinary validation. Failures never populate it.
Nested operations start empty. No table, proof identity, verification
decision or durable format changed.

## Reproduction

Build each checkout in `draft/build/server` on Linux with the repository
solver environment and retain the two binaries at separate paths.

```sh
CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=128 \
  cargo build --locked --features unified-conformance --bin llmlang-server
work=$(mktemp -d)
python3 -B tests/verification_same_store.py "$base" "$candidate" "$work" file &
file_pid=$!
python3 -B tests/verification_same_store.py "$base" "$candidate" "$work" sqlite &
sqlite_pid=$!
wait "$file_pid" && wait "$sqlite_pid"
```

The driver keeps the CI journal and phases.json per store and build.
Timing covers the eight verification and commit requests, excluding
startup, import, opening workspaces and the separate controls. Wall
time includes subprocesses. Server CPU uses Linux process ticks and
excludes solver children. One paired run per backend, both backends
running concurrently, gives a work-count regression check and indicative
timings only. Both journals were enabled throughout.

## Exact work per store and binary

| Journal group | Direct Z3 | Boogie batches | Local history | History misses | Secondary hits |
| --- | ---: | ---: | ---: | ---: | ---: |
| Import build verification | 10 | 0 | 0 | 0 | 0 |
| stdlib, four requests | 3 | 0 | 0 | 36 | 36 |
| Framing, first verification | 52 | 0 | 0 | 54 | 2 |
| Framing, warm, commit and restart combined | 0 | 0 | 156 | 6 | 6 |
| F80 preview and commit | 5 | 0 | 0 | 0 | 0 |
| Deliberate F80 mutant commit | 10 | 0 | 0 | 0 | 0 |
| Scalar authoring preview and commit | 0 | 1 | 0 | 0 | 0 |
| Total | 80 | 1 | 156 | 96 | 44 |

Of 96 history misses, 88 had unadmitted candidates and eight had no
candidate. The 44 secondary hits are included in those misses. There
were zero package rows reused and zero certificate rechecks in this
selection. No new solver avoidance is claimed. The F80 commit reused
both floating receipts, and the ordinary scalar commit reused the two
procedure receipts. The mutant commit includes valid and invalid work.

For sequence events the driver checks exact obligation, context and
toolchain equality across phases within each replay. It compares only
obligation and context across executables. The 32-event cap exposes
all nine stdlib keys on each request, 16 framing keys during the cold
solve and 32 on each subsequent request. All 16 recur, and all three
later samples agree. Full counters cover rows outside these samples.

One repeated framing sequence key in the candidate, in field order:

```text
obligation  0bf6643648885cfdc1d7062d179a23b8d81c10ac254c4b6a3b0a41adb616527a
context     a3915d5d93918a3dc408c3eea231a890f59f1d38d4927fad21df5e4075ebbf80
File tool   4baafbb131e87213fb67bdc8da747c19b97c186c734b76568c611fb15e49737d
SQLite tool 836521effdd320a4420c873a55c0d0f38a6134a5b3753ef646671fd60b42a689
```

## Observed costs

| Store | Wall seconds before → after | Server CPU seconds before → after | Full signature checks before → after | Signature check seconds before → after | Key encoding seconds |
| --- | ---: | ---: | ---: | ---: | ---: |
| File | 54.758 → 37.722 | 54.100 → 37.120 | 36,880 → 579 | 11.164 → 0.206 | 0.403 |
| SQLite | 54.433 → 38.066 | 53.540 → 37.500 | 36,880 → 579 | 11.089 → 0.230 | 0.390 |

Each candidate resolved 36,301 repeat checks inside individual requests.
Warm framing fell from 5,461 validations to 93. Restart framing fell
from 6,748 to 93 with a fresh scope. Key encoding excludes tree operations.
The end-to-end difference also includes checks outside the timed scopes
and machine variability. The isolated check timings alone cannot explain
the entire wall delta.

## Refusal and overhead controls

* Both binaries and stores refused a live stdlib manifest with appended
  noncanonical bytes after restart, with the framing workspace open.
* `verification_record_checks_target.py` observed direct starts 1, 0, 1,
  1 on each backend. Damage to the ordinary receipt still allowed intact
  local provenance. Damaging or removing both forced fresh verification.
* `verification_proof_trace.py --pairs 1` checked the unchecked import,
  changed premises, incompatible refinement, changed toolchain and
  restored receipts. The numeric diagnostic sample took 316 ms without
  trace events and 465 ms with them (1,642 and 8,803 journal bytes).
  Both runs retained identical counters. This single pair measures
  diagnostic cost separately from the signature optimization.
* In the independent shipped stdlib fixture in
  `package_certificates_target.py`, two package certificates were
  rechecked. The intact case recorded 21 direct starts, 17 history
  misses and one Boogie batch. Damaging both certificates gave zero
  package hits, 23 direct starts, 19 misses and one Boogie batch.
  This fixture uses the JSON store and is excluded from the table.
* Four record-check unit tests and eleven CI statistics tests passed.
  No full CI matrix was run.
