# Wave 13 focused integration

Base `6823558e4713a20935fa24850a5cd8ec0311afbd` includes the shared Wave 11
correction. The isolated merge checkpoint was
`c6ab53850e1abe9c5c474f4d91449afe4e26f289`. The checked receipt and test
updates are in `8304a9f08e69b69a955e825d1d5eb2373a76182f`.

| Scope | Second parent | Merge |
| --- | --- | --- |
| Local compiler proofs and handoff | `1aff06f9df7d9e0519a39806ab2ab6a2f381635f` | `4181214e7` |
| Independent audit | `1186a3aaa1b3285d05d15f487e4bd468a3f94392` | `9ce09b4f9` |
| Generation and decode caches | `e2095c0640e17420300c7b20ac5c7387f0342eaa` | `653558f77` |
| Record contract boundaries | `584dd988e3eb1048a00ab09038475fe0b275c395` | `9b947f209` |
| Linked certificate replay | `b3f9d076bdec4cdcfc12d145d3e825fd52bab431` | `63714bdf1` |
| Portable float calls | `5809c080709f52c858e323e19da16c85ec9defe5` | `70fa4c0cb` |
| Linux role proposal and guards | `fd0f47ac90991fc339db5b570c57fe9698af79f7` | `432100b93` |
| Transfer retry | `d65697e73d1a4bb2e7f8fc17f5603532438096a0` | `e76bc9b1b` |
| Response schema | `a39694052581bc798035594a674097b2cfe60046` | `c6ab53850` |

The [inventory](implementation-073-075-integration-wave11.json) reproduced
byte for byte. The 17 labeled selections have 602 rows (580 bound, 19
private, three detached). The 39 unified selections have 625 rows (615
bodies, 348 distinct implementations, ten declarations). All 92 retired
identities remain excluded (55 framing, four stdio, 33 compiler). The
94 current implementations include both new compiler helpers. Compared
with the base, only the Linux framing stdlib verification run dump and
its index changed among packaged data files.

## Compiler and schema

The hosted File build and launcher selected the same 35 members. Of the
stock compiler build inputs, only the generated source hash changed.
Replacing the two changed verification file pins and sizes in a scratch
copy recovered the Wave 12 seed exactly. The current seed is
`75dc567f7e88bf1af8acc819e4a93bbecb01f4c85e9cf5098a6f422f753bc0a1`.
The new runtime and handoff hashes are in the
[selfbuild fixture](../build/server/tests/fixtures/compiler_selfbuild.json).
Both reproductions emitted the same 631,525 owned bytes
(`816db413e0022584de43baeded4131afe09ce4d17a7ce8a0171e32c806eaa5ab`).
Only the stock compiler fingerprint changed in the descriptor report.
The separate combined descriptor build was outside this replay.

The full ledger on File and SQLite matched across cold verification,
daemon restart and misplaced local receipts. The cold pass started 25
direct checks with ten hits, restart reused 35, and rotating 32 local
receipts forced 32 checks. All phases independently replayed the one
selected stdlib append certificate, including its obligation, current
implementation and exact query. The ledger digest is
`7e9af3b6d3b444925773db398e53a75b1bb73e6b38acaa9ba58203c86262adfd`.
The 27 newly classified local steps cover 16 emission, eight parser and
three frame steps. Two members still lack behavioral obligations.
The checks on captured replies were resumed after correcting stale
receipt counts and fixture pins. Frame, emission and parser native
oracles passed 342,385, 7,151 and 79,368 comparisons respectively.

Both stages were frozen before independent input authoring. On both
stores the hardened host validated complete successes and refusals
against the advertised schemas before removing counters for comparison.
Missing or malformed `cache_stats` failed validation. The stores produced
byte-identical counter journals. The same-revision input, independent
input and replacement produced these Rust SHA-256 values respectively.

- `35abdab29c233d63b044870b1d16e0c535300247ec79a8c52d998b56cc42189f`
- `6e39425f21c6aca6a8601008fc6372bf8a417036106af88fd3b6d89017967917`
- `ba59e0ae5ed3dced04861557a269da714baf1cdd677e8e6987d018584fcffc72`

The independent audit describes the earlier schema. The approved input
route remains confined to import-free verified scalar units on the Linux
host. The unchecked input and changed-proof controls retain their refusals.

## Provider and certificate replay

The integrated server SHA-256 was
`498c0c610f856efc95c61fd5d94e9d7e00232810e924031c06f422332f5f652d`.
Fresh and damaged import captures each agreed across stores. Direct
starts for builtin, syscalls, stdlib and framing were 0/0/2/0 intact
and 0/0/3/0 with the search certificate damaged. Exactly one certificate
digest changed with its query and obligation intact. Only the search
query was added to solver inputs. All five avoided witnesses matched
the [standalone replay](implementation-073-075-downstream-replay.json).
The current stdlib file digest differs from that capture. The only
file difference in that profile from the standalone branch is the
derived discovery index `function_features.pb`.

The current framing projection
`356922f525bb7df8f4c049c80f70e261398bd385f54e6a3cf1663e5ac2186978`
differs from the standalone report and matches the actual Wave 12
captures. Versions, checks, status and query sets also matched Wave 12
on File and SQLite. Framing remains `PARTIALLY_VERIFIED`. Cold, warm,
commit and restart started 1/0/0/0 direct checks. Each phase rechecked
53 package certificates including both selected stdlib witnesses,
with one local row after cold verification. The prior isolated reader
was not rerun.

On each store, `verification_provider_generation.py --integrated`
compared the Wave 12 and integrated servers, including stale requirements,
misplaced receipts, changed environments and changed renderer images.
The integrated header control rederived one query after a renderer
change and independently replayed its portable certificate with zero
direct solver starts. Each store refused eight damaged opens and one
damaged commit. For reproduction, copy the completed same-store state
into a fresh control directory under `before/state` and call
`verification_condition_generation.header(binary, root, store, integrated=True)`.
Run `verification_live_decode.damage` only on a disposable state copy.

The integrated same-store driver passed on both backends. All 17
operations agreed on counters and traced sequence obligation/context
pairs. Eleven operations carried different toolchain IDs between runs.
Receipt reuse was checked within each store and toolchain. The stdlib
restart with framing installed showed three extra sequence identities,
all present in the framing trace.

## Focused checks and limits

- 24 library and 46 server Rust tests passed, including the authenticated
  scalar host, exact decode, certificate and retry controls. The 68 Python
  tests passed, along with unified coverage and 296 tasks plus LL-020
  across 14 plans.
- Four record drivers passed, covering input and result boundaries,
  nested records, an invalid provider exit, component joins and signed
  and unsigned values. Supported examples ran on Linux at O0 and O3.
- The frame, guarded connect and transfer retry drivers passed on both
  stores at O0 and O3. The interrupted read retained the byte offset.
  File `read_exact` remained refused for lack of the required all-return
  confinement, release and isolation guarantees.
- Both stores passed the historical float inventory, 70 bit-operation
  checks and 22 half-conversion checks, including commit, native checks
  and reopen for the latter two groups. Wrong guarantees and wrong
  bindings retained their rejection paths.
- F16 square root passed File. The first SQLite attempt verified both
  provider checks and four of five caller checks. Body conformance
  returned `UNKNOWN` at the verification time limit. A single fresh
  SQLite rerun without other jobs passed 2/2 provider and 5/5 caller
  checks, native execution and restart. Both stores published
  `2b18b526b9428e59a94a052570d9ea5ac4f12937208af8943e1b3925cd562f54`.
- All six runs of `check_numeric_repin.py` and the paired comparator
  passed for the core, helper and descriptor search routes. Each pair
  produced byte-identical proof files. Each run passed 14 balance
  transfer and 27 calculator process cases, 246 observations across
  routes and stores. The selected proofs remain conditional.

The broader `unified_numeric_e2e.py` run stopped when progress repeated at
34 of 119 checks with `UNKNOWN` time limits. This remains unresolved.
No adverse F64 experiment was merged. The twelve Linux roles remain a
proposal. Layout, foreign access, termination, ownership and hardware
gates are unchanged. Native Linux observations carry no verification
authority. No Darwin native run or full release matrix was performed.
