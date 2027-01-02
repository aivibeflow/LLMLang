# RT-38 ordinary self-priority changes on exact PC99

- Study `x64-m2-source-refinement/c2/c3`, experiment `RT38-PC99-SELF-PRIORITY-01`
- LLMLang baseline `8b162e7541b5c85ab3c05909d80cb536e8c660c5`, protocol `0d7e447d14ea349666b5d3869b2bd2fc0b747e33`
- seL4 17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`
- Updated 2026-12-20

## Question and contract

The [two-thread ready-queue observation](../PC99-TWO-READY-QUEUE-01/REPORT.md)
checked the order of two runnable tasks at one priority after a Yield and
used SetPriority during setup. This study checks a different operation:
can the exact boot root task use ordinary `seL4_TCB_SetPriority` on
its own boot-granted thread-control-block (TCB) capability, with the
same capability supplying authority, and does the stock kernel distinguish
the two sides of that authority's priority bound?

On this non-MCS PC99 profile, the source decoder accepts a complete
notification containing one priority word and an authority capability of
TCB type. The released API supplies the invocation and parameter layout.
The authority's maximum controlled priority (MCP) bounds the requested
priority. In the measured valid-capability slice, a request greater than
MCP returns `seL4_RangeError` with lower bound `seL4_MinPrio` and upper
bound MCP before the priority update. Otherwise the priority changes
through the linked non-MCS thread-control update. The root already has
the capability needed to invoke this ordinary operation. The workload
does not create an additional TCB, synthesize an authority or test a
different task's rights.

```mermaid
flowchart LR
  U["Boot root invokes generated TCB_SetPriority on self"] --> C["Linked comparison · requested priority vs own MCP"]
  C -->|At most MCP| S["Linked store updates current TCB priority"]
  C -->|Greater than MCP| R["RangeError reports lower and upper bounds"]
  S --> E["User records generated API reply"]
  R --> E
  E --> N["Next comparison independently samples preserved or updated priority"]
```

The diagram separates the generated-library call, the C contract and
linked instruction observations. An API success value alone would not
show that the exact TCB was updated. A non-success value alone would
not establish the unchanged priority or the bounds returned to the caller.

## Method and results

Both unchanged stock single-core ELFs boot with a new freestanding
root fixture built against generated libsel4 headers from the exact
source archive. The toolchain verifies all 1,010 archived regular Git
blobs. It also checks the named C sources and XML API symlink and
input by their exact Git hashes. The monitor reads ordinary runtime
registers and the two linked TCB fields. It steps through the exact
unsigned range branch and, on success, the linked priority store. A
user breakpoint captures the library reply and the range bounds read
from IPC message registers on refusal. The target and authority pointers
at the sampled comparison equal the current TCB `0xffffff800f008400`.

| Request | Authority MCP | Priority before | Priority after | API reply |
| ---: | ---: | ---: | ---: | --- |
| 250 | 255 | 255 | 250 | Success |
| 256 | 255 | 250 | 250 | RangeError, bounds `0…255` |
| 255 | 255 | 250 | 255 | Success |

Both ELF profiles give the same three results. The linked compare checks
the MCP loaded from offset `0x350` against the requested word. The
unsigned branch reaches the range path for 256. For 250 and 255, the
actual store at offset `0x358` is observed before and after one
instruction. MCP stays 255. The store breakpoint stays installed
through the failed request and does not fire there; the next comparison
reads the previous priority of 250. The user replies match generated
ABI values, including numeric status 4 for the range error.

The [auditor](audit.py) independently decodes the signed branch
displacement, checks operand and pointer agreement, derives the
range predicate, and compares the live store bytes and normal user
reply. It rejects five offline changes per profile covering authority
identity, MCP, rejected branch, state change on rejection and the
reported upper bound. The [raw receipt](raw-observation.json)
preserves the dump bytes and register text, and the [derived receipt](evidence.json)
contains the reconstructed transitions. The table and diagram show
discrete results rather than timing measurements.

## Reproduction and decision boundary

Use the unchanged source archive, tree, ELF and unpacked tools from the
[PC99 two-thread setup](../PC99-TWO-READY-QUEUE-01/REPORT.md), with the
original stock 50-descriptor images. This fixture only uses the
initial task capability and requires no retyping or enlarged capacity.
The program has no child task. Commands run from this directory.

```sh
PYTHONHASHSEED=37 python3 -B check.py "$archive" "$tree" "$build_tools" "$images" "$grub_tools" "$bochs_tools" --raw seed37.json
PYTHONHASHSEED=91 python3 -B check.py "$archive" "$tree" "$build_tools" "$images" "$grub_tools" "$bochs_tools" --raw seed91.json
python3 -B audit.py seed37.json --images "$images" --compare seed91.json
```

The two replays agree after excluding the serialized ISO packing digest.
All other kernel, probe, tool and monitor identities match. The runtime
scope is the stock Bochs single-core profile. This evidence makes the
source predicate and effect independently observable under a concrete
nonvacuous input on each side of the range check. A checked refinement
for the corresponding LLMLang operation would need an admitted abstract
operation and state relation, coverage of authority lookup, other
targets, runnable queues and all reachable errors, and compatible proof
obligations. No such theorem or Isabelle session was run here. Criteria
c2 and c3 remain open. [X64-M2 roadmap](../RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria)
