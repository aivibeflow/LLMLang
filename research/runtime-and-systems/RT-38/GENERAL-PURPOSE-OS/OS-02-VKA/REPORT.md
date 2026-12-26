# OS-02 VKA — Sibling frame lookup succeeded after first helper cleanup

One authorized PC99 boot produced all 26 expected receipts. After cleanup
of the suspended first helper, the second helper used its own capability
to check its frame address. Both tracked balances reached zero. All six
altered logs were rejected. Admit this instrumented path for future
paired allocator work. [OS-02](../README.md#os-02-components-and-resources)
`os-resource-domains/c1` and `c2` remain open. No architecture decision.

## Subject and registration

The prior [one-task development trace](../OS-02-ALLOC-02/development/e2e/audit.out)
could not show a sibling using its own process CSpace. This check used
the [upstream seL4 17.0.0 manifest, VKA and sel4test](README.md) and
[one added test](domain_vka.c) on LLMLang base
`3ea0cc1181545f2a4d770d5d7ec8cc3eccb81a89`.
The coordinator verified the published [protocol](protocol.md) on
`research/os02-vka-db46d377` and authorized the exact commit
`782c7719e9074a2ef48acd11d4e93cc2b82c73b5`, tree
`4fa41959b88ce5c685bdaf2e9bee416320e15138`.
Remote tip, clean detached checkout and tree matched before collection.
One attempt out of one, no amendments or retries.

[Preflight](raw/preflight.json) recorded Debian 13 x86-64, Python 3.13.5,
binutils 2.44, 15,823,704,064 bytes of available memory after the cgroup
limit and 30,949,498,880 free disk bytes. The [preparation](prepare.py)
checked [pins](pins.json), including the exact test ELF inside the CPIO
archive inside the driver. [QEMU identity](raw/identity.json) records
one TCG CPU, 3 GiB guest RAM, no network interface and QEMU 10.0.13.

## Observed operations

The [serial capture](raw/serial.log.gz) contains 9,184 bytes. Lines 195–213
contain 19 failed allocation messages before the suite started. The
[upstream driver](https://github.com/seL4/sel4test/blob/f27e4f4cdd020ef9b37f15ded76a3b38477761f0/apps/sel4test-driver/src/main.c#L128-L172)
tries progressively smaller untyped sizes. These messages precede
DOMAINVKA0001 and provide no evidence of service quota exhaustion.
Lines 218–243 contain the 26 lease receipts. All returned status zero.
The three suite passes include two framework checks and one study case.

| Loan | Child CNode | Child slot | Parent untyped slot | Parent frame slot | VKA cookie | Frame physical address |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 218 | 8 | 3835 | 3830 | 268824592 | 15130624 |
| 2 | 2084 | 8 | 3829 | 3820 | 268825616 | 15138816 |

The same slot number belongs to different child CNodes. Both parent paths
use root 1. Each retyped frame consumes its own 4 KiB untyped backing,
so adding the frame size again would double count. Each cancellation
removed the child capability. The empty child slot remained reserved
until helper cleanup. In each sequence the parent deleted the frame,
returned its slot, deleted the untyped capability and returned its slot
and cookie. The child lookup at receipt 19 returned success only after
comparing its own Page_GetAddress result to the parent's expected address.

| Receipt | Charged bytes | Parent untyped slots | Parent frame slots | Live frames | Open loans | Reserved child slots |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 11 · both pending | 8192 | 2 | 2 | 2 | 2 | 2 |
| 18 · first helper cleaned up | 4096 | 1 | 1 | 1 | 1 | 1 |
| 19 · sibling lookup | 4096 | 1 | 1 | 1 | 1 | 1 |
| 26 · second helper cleaned up | 0 | 0 | 0 | 0 | 0 | 0 |

## Checks, costs and limits

The [ledger](check.py) reconstructed resource sets from operation order
and compared every reported balance. The [audit](audit.py) matched
identities, driver roster, termination and boundaries. It [rejected](raw/audit.stdout)
omission, duplication, reversed release order, changed charge, another
child's identity and a reversed suite verdict on copies of the actual log.
These checks trust the guest, serial path and host. They cannot independently
observe physical reclamation. VKA free callbacks and helper cleanup return
void. Their zero status records only that control returned.

| [Command](raw/commands.jsonl) | Deadline (s) | Exit | Host wrapper elapsed (ns) |
| --- | ---: | ---: | ---: |
| prepare.py | 30 | 0 | 613157502 |
| collect.py | 155 | 0 | 20534515511 |
| audit.py | 30 | 0 | 367187766 |

The commands took 21,514,860,779 ns combined. The [collector](raw/stop.json)
saw the success marker inside the 120-second guest budget and requested
[termination](raw/stderr.log). QEMU exited zero. The 20,056,849,889 ns
collector interval is included in the command total. These are budget
records only. No hardware performance inference follows.

For offline reproduction run `/usr/bin/python3 -B recount.py` here.
It checks [raw hashes](raw/SHA256SUMS) against original bytes after
decompressing serial.log.gz, replays the frozen receipt verifier and
recounts balances. The [recording wrapper](raw/record.py.txt) is archival
only. Raw files include empty streams. The original audit required the
prepared bundle and tool root. Offline recount does not revalidate external
images or repeat the boot.

Only the second helper ran borrower code. The first remained suspended.
No claim covers allocator metadata, the complete helper resource graph,
process isolation, replacement, mapped data, zeroing, or LLMLang.
Next compare identical pressure and partial-construction traces under
both policies with independent reuse checks. The separate authority graph
and replacement work still requires its own scoped evidence.
