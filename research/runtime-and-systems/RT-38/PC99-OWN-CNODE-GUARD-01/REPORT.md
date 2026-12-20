# RT-38 owned CNode guard resolution on exact PC99

**Study** `x64-m4-security-properties/c1` · open

**Experiment** `RT38-PC99-OWN-CNODE-GUARD-01` at baseline `b7613b228c28ca207c9b0a1570a987d4fd9a68c7`
**Protocol** [workload and falsifiers](protocol.json) frozen at `2faa9bb734b188f28c99e7bda3592137131898f6`
**Evidence** [raw observation](raw-observation.json) · [recomputed result](evidence.json) · [source anchors](source-anchors.json)

## Question and authority scope

Does an ordinary copy resolve through the guard on the root task's
own derived CNode capability, and does a different prefix return the
specific source-lookup error while leaving its destination available?

A CNode is an indexed table of capability slots in a capability space
(CSpace). A CNode capability includes a guard, the required prefix for
a lookup path at that level, and a radix, the bit count used to choose
a slot. Two capabilities may reference the same table with different
guards. The fixture reads the BootInfo empty range and uses only three
of its owner's empty slots, the root CNode, and its own thread control
block (TCB) capability. The user observer reads ordinary libsel4 replies.
A separate read-only Bochs monitor records the linked execution and
slot bytes. The workload uses no other task's capability.

~~~mermaid
flowchart TD
  Boot["Boot root owns CNode and TCB capabilities"] --> Mint["Mint same-table alias with guard 1"]
  Mint --> Resolve["Copy own TCB through alias"]
  Resolve -->|Guard 1| Insert["Insert derived TCB cap and return success"]
  Resolve -->|Guard 0| Refuse["Return source GuardMismatch"]
  Refuse --> Retry["Retry same destination with guard 1"]
  Retry --> Insert
~~~

The retry uses the previous refusal's destination. The monitor also
reads that slot as empty immediately before the successful retry.

## Observations

The runner verifies all 1,010 regular blobs of seL4 17.0.0
at `62e345c240a15671484530b4e6e069ce266c28d7` and generates matching
libsel4 headers. It packs the pinned upstream-default and
fastpath-disabled kernel ELFs unchanged beside a separate freestanding
fixture. GRUB media extraction compares packed and input bytes.
The pinned CNode decoder checks destination emptiness, looks up the
source, then derives and inserts the capability. The monitor observes
the decoder's source call with both capability words and records
`cteInsert` and user-mode reply stops. ELF segment mappings, captured
addresses and runtime instruction bytes tie the kernel stops to each
exact linked image. The first observer trial timed out at the
out-of-line source wrapper. The retained replays observe its actual
inlined call site in the stock decoder with the same workload.

Both images gave the same four outcomes. BootInfo supplied a 19-bit
radix and first empty slot 76. The alias therefore uses a 45-bit
guard within a full 64-bit lookup depth.

| Operation | Source path | Destination slot | API result | Insertion |
| --- | --- | ---: | --- | --- |
| Mint the alias | Boot root CNode, slot 2 | 76 | Success | Observed |
| Copy with matching guard | Alias, `0x80001` | 77 | Success | Observed |
| Copy with mismatched guard | Same alias, `0x1` | 78 | FailedLookup | Absent between lookup and user reply |
| Retry with matching guard | Same alias, `0x80001` | 78 | Success | Observed |

FailedLookup returned status 6 and words `[1, 4, 64, 1, 45]`,
encoding source lookup, GuardMismatch, 64 bits remaining, expected
guard 1 and guard width 45. The auditor derives the request guard
from the captured path and decodes the capability with the pinned
64-bit CNode layout. It checks the source and destination pointer
stride and confirms that both copies use the same owned TCB capability
words. It rejects six offline changes to the minted guard, source
authority, insertion order, error side, loaded opcode or reply ring
per profile. Replays 37 and 91 match after excluding the ISO packing
digest. The extracted kernel and root module digests, GRUB core and
tool identities continue to match.

## Reproduction and M4 boundary

Use the original stock 50-descriptor inputs of the
[ordinary self-priority fixture](../PC99-SELF-PRIORITY-01/REPORT.md).
From this directory run:

~~~sh
PYTHONHASHSEED=37 python3 -B check.py "$archive" "$tree" "$build_tools" "$images" "$grub_tools" "$bochs_tools" --raw /tmp/pc99-guard-37.json
PYTHONHASHSEED=91 python3 -B check.py "$archive" "$tree" "$build_tools" "$images" "$grub_tools" "$bochs_tools" --raw /tmp/pc99-guard-91.json
python3 -B audit.py /tmp/pc99-guard-37.json --compare /tmp/pc99-guard-91.json --source "$archive" "$tree" --images "$images" > /tmp/pc99-guard-evidence.json
cmp evidence.json /tmp/pc99-guard-evidence.json
~~~

This records a concrete authority configuration and an observable
decision for one owner and one CNode level. The
[upstream policy audit](../RT-38-SEL4-X64-SECURITY-SCOPE.md) covers the
separate policy proof route. Formalizing the M3 binary's full initial
authority, permitted flows and observer relation remains required for
c1. The policy proofs in c2 and physical observations remain open.
