# Wave 16 focused integration

Each row gives the normal merge, first parent and assigned tip. The first
parent of the first merge is the isolated Wave 15 candidate. No concurrent
shared corrections or unassigned policy implementations entered this wave.

```
8696af1ac52a36257a2216f892efe12963db9ef1 437710024825df7e5b3cd847ae5bae8a0a6a4081 e0c6d3765c3214a93dd3aaee2fddcc5e7615cc58
bf45df6e05bb6fedc60a6c25712c7943387d790b 8696af1ac52a36257a2216f892efe12963db9ef1 08f653105d4b89701d722467869bf174cb674935
316854ae1dfef347315a280605b946741ac3a8e4 bf45df6e05bb6fedc60a6c25712c7943387d790b 56fff0579b2bad96c9d0c8a89d41129565d7e9ea
bde51e6aadbfbf00f466e6e51b2413dc7cbb9892 316854ae1dfef347315a280605b946741ac3a8e4 c0efce1425b40f52213e1c77659c709576afcca3
8e7c2ed12b106b8a6369a05c01445da59f474993 bde51e6aadbfbf00f466e6e51b2413dc7cbb9892 143a84548eba5000d2417bc7c64990bdc2b2bb82
b21f8ee9a77940d43428540607c4d2f32576c3e6 8e7c2ed12b106b8a6369a05c01445da59f474993 95b59803b1c72686cc1849bd7ed578319160e592
bcbdbb36591a47d3965a4b3fa1eea25f6d3a3757 b21f8ee9a77940d43428540607c4d2f32576c3e6 11c925c42ed5ba7698ee657cd0bd9dfe54e4d44b
1621b962a1a47929b0d7b3355c1b3b143d193237 bcbdbb36591a47d3965a4b3fa1eea25f6d3a3757 174a1baae79bb32c0828b3ccc8e54639709a34f7
```

## Selected graph and proof contexts

* The inventory still has 602 labeled rows in 17 selections and 625 unified
  rows in 39 selections. All 92 retired identities stay excluded. The 94
  replacements include two helpers. The named audit binds 640 members, 553
  local calls and 245 external calls. Comparing edge multisets and all other
  fields with Wave 15 isolated changes to 127 call contexts across 12
  selections. The audit now hashes to
  `340a33db620de8cc444b16d817134002a9ecc9c3ab812920bc7b7be4adc05d10`.
* Worker placement changed the primitive runtime. Replaying ordinary MCP
  publication refreshed affected proof tables and indexes. The completion
  wrapper now clears the batch preparation flag before sharing queue state.
  Reversing that delta independently recovered the earlier synchronization
  projection. The current projection and its mutation control bind that change.
* The cached state construction includes arithmetic definedness for managed
  reads. The solver checks those conditions after projected calls. Identical
  wires may share work but separate history premises still require checking.
  The old framing stdlib retains its history and adds one current CString
  obligation and run (64 obligations and 331 runs). The File journal recorded
  14 checks for 13 avoided solver starts in stdlib and 56 for 55 in framing.
  All 12 operations started zero direct checks. The bounded event list dropped
  4, 7 and 44 events in stdlib, restart and framing respectively. Aggregate
  counters retain separate direct, batch and overlapping measurements.
* File and SQLite imports matched libm version
  `a8d5a70d86c5d6d0570a61fd490a5e162ecbf9cfc1adb94796917dffa4313a27`
  with 388 obligations, digest
  `a1753f768312d0db26ff6516f037e0a66c3f8ba716a5499a36603bd83198f572`.
  The original 388 verified results on each store belong to the recorded
  server and authenticated local cache. There was no full solver rerun here
  and no package certificate attribution.

## Compiler

The incoming history included a caller outside the active compiler. Starting
from the current selection, ordinary MCP issued the current layout proof.
The checker matches the strengthened 1,271-byte formula, including count
validity and terminal offset conditions. The wire digest is
`f09036c3f46a280bbf317dca948e2f8f7bb5092946c100a02709d515fa9a6e31`.
The new obligation is
`a7bbb124edb43735deab5d041c12a6ac39b80d4db4468529208f0694cdf8bbeb`.
The 62 call obligations remain separate. Earlier snapshots retain their
original identity. Stage0 reproduced all 814,430 seed bytes after substituting
only eight proof-file pins in the prior seed.

The frozen selfbuild reproduced 35 members and 631,525 owned Rust bytes
(`816db413e0022584de43baeded4131afe09ce4d17a7ce8a0171e32c806eaa5ab`).
File and SQLite cold, restart and rotated-receipt recovery ledgers agreed
on 92 linked calls, 63 obligations and 10 stored runs. Direct starts were
25, 0 and 29. Each pass independently rechecked two package certificates.
The isolated four-leaf check instead measured four cold starts and three
warm verdict hits plus one local certificate. It checked the same proof
bytes with distinct provenance and rejected changed sources. Recorded MCP
tables and replies supplied the ledger and composition comparison, alongside
fresh independent controls and the native oracle. The ledger hashes to
`11eeb5994d02da1e351c2a3d2c4c7067f0a5483f63040868ab525e3086738288`.
The composition hashes to
`96d5aca80959b717b1d69e22985d60f78d71adf221850856f22869fdc5a5b264`.
Compiler verification remains partial.

## Focused evidence and limits

* 34 filtered Rust tests passed, with zero ignored. All 21 selected
  integration invocations passed, covering ordinary schema and discovery,
  canonical pairs, managed reads, record and loan boundaries, placement and
  accounting, resume and hosted helpers, explicit generic forwarding and
  Linux errno. Eight further invocations covered CString ownership,
  corruption, wrong keys and linked records across File and SQLite.
* Both stores passed provider and descriptor bootstrap checks, stale
  imports, descriptor consumer builds at O0 and O3 and descriptor
  executable comparisons. The descriptor framing receipt stayed identical.
  Only the launcher and run-frame link hashes changed in that compiler.
* The separate 44-row stdlib application graph matched byte for byte
  across stores, including O0/O3 observations, 14 balance cases and 27
  calculator cases per level and store, and rejection of stale selection.
* These are scoped checks. Native observations remain unchecked. Mandatory
  SPG, typed callback and feature gates remain in force. The partial C05
  and C08 coverage supplies no broader read, ownership, protocol or hardware
  authority. No concurrent policy work, release matrix, Darwin execution
  or shared CI result is represented here.
