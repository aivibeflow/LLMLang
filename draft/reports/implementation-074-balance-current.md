# 0010 current Linux entry and C05/C08 transfer boundary

Base `c872ca7b07f9bfca5c14b72227de3caca2f25934`. The maintained
[Linux x86-64 executable](../examples/profiles/linux-x86_64/0010-balance-transfer)
already used the unified numeric entry and portable helpers. Clean import
failed with `call obligations disagree with the resolved source`. Both
stores reproduced this against the original package. Ordinary MCP
reauthoring against the current selection changed only the obligation
and verification run dumps and their two indices. The publication in
this checkpoint is the File author output. SQLite independently
reproduced all files except run history. No source, contract, edition,
binding, provider, descriptor profile or archived example was rewritten.

| Selection | Exact identity |
|---|---|
| 0010 VersionHash | `b4f3e7a1f908b699440282ecc60d7d24d39888233302ac755bbf55b4fe71ed88` |
| main ImplHash | `c14e4400d7b64da083bd1f2b28bde8608a6694838892513c0029bf691135a2ca` |
| main BodyHash | `86f10149bc3683c2aaa8bf578f9a3b5d270b30f99963eb293b39c04b2452fc14` |
| balance_ops | `a14da9b7fd12483eda671351ac7acda8740f37743bd2685490cfc9d8fa015335` |
| stdlib | `7bbedcb422bac0b005a549133916fd2369bf7778b1efdeec80e34120adf05314` |
| syscalls | `e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d` |
| builtin | `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc` |
| entry source query | `d9ce211aee0274fe48ac1153365ce2296b40d82e3004599c2d47c46a2227068b` |
| native comparison query | `8ec165db61923ddb5634c85eddc8cfb5aa92328c2f69736eb73d3bc5f074b4bb` |
| helper verification program SHA-256 | `a1a002df746402e13c789b9cf3e9e94945fcf43db1ef7d1244df65a058b8115c` |

## What passed

* File and SQLite each applied the original source and 14 process rules,
  verified and committed. Ten changed bodies per author were refused,
  including swapped arguments, wrong recipient, mismatched credit,
  nonempty refusal journal, wrong audit inputs and swapped publication.
  Each fresh store restored five clean Git checkouts. The default
  process-case status remains pending until explicitly requested.
* The four helper bodies and refinements were verified. The recovered
  reports reused four checks and ten obligations each. The entry remains
  `CHECKED_CONDITIONAL`. Of 28 stored entry obligations, 14 are process
  cases and 14 are compatibility edges. Seven stdlib edges have no separate
  historical run here. No graph edge, pending case or conditional File
  premise is counted as a proof of the whole executable.
* Both stores reached the same 20 Linux bindings. O0 and O3 build-input
  files were byte-identical across stores for each level. The four
  unchecked builds passed all 56 process observations including refusal
  priority, sums beyond U64, invalid inputs and report failure.
* The optional Z3 4.13.3 checker consumes the selected helper contract IR,
  checks exact call and private helper identities and matches ordered
  transaction sites in the pinned source and emitted Rust. It models the
  valid positive input path using mathematical integers. It first proves
  that a simultaneous witness satisfies the public postconditions for
  every input. Then arbitrary postcondition results must satisfy the
  settled receipt, including rollback, status priority, amount, range
  and conservation. All seven original runtime domain predicates hold
  on commit. A mismatched credit cannot pass audit. Each backend gave
  13 UNSAT checks and 6 SAT controls, including three bad publications.
  Changed helper verdict, provider and obligation evidence were refused.
  This independent model assumes correct translation of the fixed sites,
  typed helper returns and the verified helper contracts. It neither
  checks arbitrary Rust nor issues a server certificate. Parser, File,
  process and native evidence retain their own limits.

## Separate structure fixture and remaining gate

The real CLI constructs a private tuple and selects the old state or an
audited candidate. It has no mutable Account API. The supplemental
[settled_balance fixture](../build/server/tests/unified_balance_loans.py)
uses the same settlement predicate checked above. It copies a settled
view into a distinct exclusive output or updates and transfers the sole
owned output. The structure retains initial and final amounts, status,
entries, debit and credit. The full invariant applies at operation exit
and the journal count bound applies after every count write. Each store
committed and restored VersionHash
`45b394ea62a9f2c301d60d63031650bf8f3069548457d36102ff9cf579a5b88c`
with 24 checks per report. Wrong destination, transient count 2, broken
credit and a nonempty refusal journal all failed verification and commit
on both stores. Materialization assumes a valid input receipt. It does
not implement a managed atomic update.

The separate exact managed package requests edition 2.5.9.1.1. Unified
creation returns `UnsupportedProfile`. On the admitted 2.5.8.1.1
profile the same declarations with explicit Linux layout selection
and domain `041369a6fc2515e28c103b8f9489f8ed62f4f45249874e27c14040a0fd0b4779`
stage successfully. The original transfer first fails on the conditional
`let initial_status = if ...` in the record constructor reader, which
accepts scalar copies or literals there. Isolating the
`match region_admit(...)` tail fails with `expected a returned record literal`.
A duplicated source/destination member mapping fails independently.
Supporting the managed body needs admitted typed admission, scoped
update and read nodes with transaction-commit and rollback coverage.
A component exit check cannot establish this publication guarantee.
No managed variant was built, and C05/C08 remain partial.

## Reproduction

From the repository root with the unified-conformance server and the
existing test toolchain, including optional z3-solver for composition

```sh
server=draft/build/server/target/debug/llmlang-server
work=$(mktemp -d)
name=0010-balance-transfer
git archive c872ca7b07f9bfca5c14b72227de3caca2f25934 draft/examples/profiles/linux-x86_64/$name | tar -x -C "$work"
for store in file sqlite
do
    python3 -B tools/bootstrap/check_current_balance.py "$server" "$work/$store" --store "$store" --stale "$work/draft/examples/profiles/linux-x86_64/$name" || exit 1
done
python3 -B draft/build/server/tests/unified_balance_loans.py "$server"
python3 -B tools/bootstrap/check_balance_composition.py "$work/file" "$work/sqlite"
```

The stale check is optional. The scripts require fresh state directories.
No full release matrix or retired managed driver is involved.
