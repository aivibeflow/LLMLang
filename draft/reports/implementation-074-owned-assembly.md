# U147 complete owner inputs for inherited records

Base `91aa76095f68c4d99261a689a94d8840677d43cd`. ADR-054 permits a
complete parent value to move into an explicit parent initializer.
A constructor can now take several forbidden-copy records by value,
including repeated parameters of the same revision. Each parameter
must move once into its exact declared parent position. A repeated
type does not resolve the origin on its own. The argument slot and
the destination path identify each transfer.

## Evidence boundaries

* The [named reader](../src/library/named_function_text/parent_record/assembly.rs)
  retains parameter and local spellings. The canonical projection binds
  the ordered owner revisions, input indices, destination members and
  the initialized prefix on failure. Replay checks the canonical bytes.
  The ordinary signature uses logical structure revisions. The Linux
  x86-64 record lowering resolves each selected concrete type and layout
  recursively and checks the enclosing physical slot. No foreign class ABI
  or C ownership transfer is admitted.
* The [server](../src/server/parent_record/assembly.rs) expands each input
  into independent bounded symbols for the state verifier. Only invariants
  of already complete input components become entry assumptions. The
  solver checks satisfiability and proves every applicable construction
  rule, including all new literal components and the derived root.
  Construction evidence and run contexts include the ordered move map,
  rule and layout pins, source projection digest and selected cleanup
  sequence. The native expression retains the original whole moves.
* The existing Result form binds completed prefix members to distinct
  locals. All owned inputs must be staged before the failure guard. On
  failure only these completed members are dropped, in reverse order.
  There is no complete root to destroy. Success transfers the locals
  into a complete owner. ADR-063 explicitly retains the existing
  `2.5.8.1.1` complete-owner order, with cleanup first and then members
  in declaration order. This change does not switch that order.
* The checker refuses extraction of an owned ancestor, conversion of a
  child to its parent, borrowed or duplicate input owners, resources,
  dynamic invariants and arbitrary teardown. An earlier failure with
  unconsumed input owners would also need an explicit model of their
  outstanding cleanup obligations relative to the partial owner.
  No general disposal, method, public result or managed transaction rule
  is added. The test uses existing cleanup bindings only.

## Reproduction

Build the locked unified-conformance server. From `draft/build/server`
run `python3 -B tests/unified_owned_assembly.py target/debug/llmlang-server`.
The test creates an isolated package on each store, verifies and commits
it, imports a clean Git checkout, checks named replay, graph references,
hashes and current obligations, and builds at O0 and O3.

| Identity | File and SQLite |
| --- | --- |
| VersionHash | `b156777516fa24b9df1da7ecdfe6dff15401f7bf68acda7d7e02817660504d0a` |
| Bundle layout | `772658919ed6a5557aed4f22ef2d0dd08e49b069b7ef4c189032c99741b1587c` |
| Direct constructor | `e18234fa6fbae7d8bef213c7a27f900c7ef9eb55363d1ba89e1f58758eab6a11` |
| Fallible constructor | `7d9f4da185d4129a6326d80d1970be4371da451988003226ec2ec7b880a3d993` |

Each verification checks 22 construction rows plus both cleanup bodies.
The two assemblies have eight physical obligations each. Parameter
indices 1, 0 and 2 initialize left, right and middle respectively. The
last parent is a fresh literal created after the guard. The stricter
left-only example demands a positive base amount. A positive literal
there verifies. Putting the complete first input there instead fails
at `owned.p0.base.amount = 0` because its own guarantee is nonnegative.
An invalid suffix literal and a cleanup that writes a negative amount
also prevent commit.

Native observations remain unchecked. The O0 consumer IR shows the
complete owner dropping Plus, Plus, Minus, Tail. The constructor's O0
normal paths show no local drops on success and Minus, Plus, Plus on
failure. The tests inspect neither unwinding nor process abort. Both
optimizations check distinct sibling values and reject duplicate moves.

Focused results were 20 library tests, nine server tests and five MCP
scripts passing. The new script rejected 15 authoring mutations and
three invalid commits per store. Related regressions covered
`unified_parent_cleanup`, `unified_partial_parent`,
`unified_parent_linear` and `unified_explicit_parent`. The managed
protocol tests also passed within the nine server tests.

## Earlier guards with outstanding inputs

The follow-up to `826ff679aff4ce8ce70c5faadb08addc58f79689` relaxes
the all-staged restriction above for the same explicit Result form.
It preserves previous all-staged evidence and package identities.
The checker partitions the success moves at the guard. Every parameter
index must occur once in the success literal at the exact declared
position. At failure it belongs either to a completed prefix local or
to the outstanding parameter set. A fresh prefix literal also counts
as a completed local. There is no root, suffix literal or move into a
future parent on that path.

The projected input digest binds the partition, selected revisions,
physical layouts and cleanup providers. The failure report uses
parameter-relative paths for outstanding inputs. Its parameter list
is indexed by signature position for identification only. Inert
forbidden-copy inputs remain in the inventory even with no cleanup
calls. Static invariants must verify independently for the complete
success value and every component including those dropped on failure.
An invalid initializer prevents commit. It cannot become a dynamic
error return. The verifier checks ownership structurally for this
linear syntax and uses the existing solver for state predicates.

| Completed prefix | Remaining input slots | Cleanup calls on Err(17) |
| --- | --- | --- |
| empty | 0, 1, 2 | slot 2 base |
| left | 0, 2 | slot 2 base |
| left, middle | 0 | middle.base |
| left, middle, tail | 0 | tail then middle.base |

Slots 1 and 0 are distinct inert Plus owners. Slot 2 is a Minus with
an owned Base. Tail is a new literal. The completed Bundle drops
middle.base then tail on the normal complete-owner path.

**Open ordering question.** Given cleanup-bearing inputs a, b and c,
stage a as left and b as right and return Err before moving c.
ADR-063 requires right before left. It does not explicitly place c
relative to that partial construction sequence or order several
outstanding inputs. The server refuses both competing cases. It
allows a single outstanding tree with cleanup when no staged local
has cleanup, or any completed prefix with only inert inputs left.
There is no new explicit disposal syntax or guarantee on unwinding.

Run `python3 -B tests/unified_owner_guard.py target/debug/llmlang-server`
from the same directory as above. File and SQLite selected identical
pins after replacing the Base cleanup provider.

| Identity | Digest |
| --- | --- |
| VersionHash | `16f8eef26ff3826828e5ffce469456060bddf14b83cdf68cb5acc4f5be01bc56` |
| guard1 ImplHash | `d872a1656d11a3b78ee86fba990edc25f246082b46e5f9c1b1d0880d5ff4a6ca` |
| Selected Base.release ImplHash | `47e0bee98ad201a57f805265383da29b02a940b8d716cb4d3644c286bd29d15c` |

Each verification has 38 construction checks. The 32 guarded rows
retain their implementation and physical paths across the rebind
and all change projected input digest. Clean Git import, named
reapplication and repeat verification recover the new selection.
Linux O0/O3 witnesses observe both branches without granting native
verification authority.

Focused rerun passed 20 library and nine server tests, including
receipt and managed protocol controls. The three MCP scripts were
`unified_owner_guard`, `unified_owned_assembly` and
`unified_partial_parent`. The new script rejected ten changes at
apply and three invalid commits per store. O0 normal-path traces
show no local drops on success, one Minus drop for prefixes 0–2,
and Tail followed by Minus for prefix 3. These observations exclude
unwind paths and do not define the missing ordering rule.
