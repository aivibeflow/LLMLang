# OS-02 VKA development integration

[Registered result](REPORT.md) — one PC99 boot completed the sibling lookup and both tracked releases. The following notes describe the earlier development stage.

[OS-02](../README.md#os-02-components-and-resources) · os-resource-domains/c1,c2 · both open.
Base 3ea0cc1181545f2a4d770d5d7ec8cc3eccb81a89. Development only. No registered
collection, policy selection, guest observations or changes to ADR-084.

The [Bochs attempt](../OS-02-ALLOC-01/REPORT.md) retained no rows. The
[QEMU development audit](../OS-02-ALLOC-02/development/e2e/audit.out)
verified 32 pairs in one task. Neither exercises separate service CSpaces.
Before comparing policies, can the actual allocator expose one outstanding
frame lease per process and keep the sibling's lease usable across teardown?

## Integration boundary

[domain_vka.c](domain_vka.c) extends upstream sel4test-tests. Its main.c
installs allocman_make_vka. Like upstream VSPACE0000, the test creates
helpers with separate CSpaces and VSpaces. The first is suspended until
cleanup. The second starts after that cleanup. Both are trusted helpers.
For each, reserve one 4 KiB ordinary untyped with VKA, retype it into one
frame, query the physical address, then copy a read-only capability into
the next free child slot. The child performs only Page_GetAddress and
compares against the parent's address. No mapping or further delegation.

```mermaid
flowchart LR
  U[Parent untyped] -->|retype| F[Parent frame slot]
  F -->|copy| C[Child slot]
  C -->|cancel| E[Empty reserved child slot]
  E -->|helper cleanup| D[Process teardown]
  E -->|delete parent frame| R[Return frame slot]
  R --> B[Delete untyped and return slot and cookie]
```

A parent never adds frame bytes to their backing charge. The same settlement
path handles partial issue and cancellation. A failed delete stops settlement.
Upstream libsel4vka/include/vka/object.h vka_free_object ignores delete
errors, so this path explicitly checks the kernel result first. The VKA
free callbacks and helper cleanup return void. Their records show return
from a call, without independent proof of reclamation. The child slot remains
reserved after deletion until cleanup returns. Accounting excludes helper
infrastructure, allocator metadata and internal splitting, CPU and pinned
buffers. It cannot establish authority confinement or zeroed reuse.

Each flushed VKA line gives generation, operation, return code, child CNode
and slot, parent CNode and untyped slot, frame slot, VKA cookie, physical
address, charged bytes, parent untyped and frame slot flags, live frame,
outstanding loan and child slot reservation. Identities persist after release.
Zero on a void operation denotes return only. The parent assigns generations
within one test. [check.py](check.py) trace requires 26 ordered successful
records, stable identities and distinct live objects, derives balances from
operations and checks the sibling at teardown. It trusts the producer and
cannot authenticate a log or recover a missing suffix. No successful guest
input has been evaluated. Do not treat the build check as runtime evidence.

## Development reproduction

Use [sel4test-manifest 17.0.0](https://github.com/seL4/sel4test-manifest/blob/655b1f2a67de058571b5f653688aa55440745192/default.xml)
(default.xml SHA-256 8aab16b785485ec1dd8b5061f8e45cd892e72bcc4ed1016f5efb4d3a63abd747).
Check out each project at its declared path and revision with the linkfiles.
OpenSBI is unnecessary on PC99. Use a gitfile for musllibc as repo does.
Exact kernel 62e345c240a15671484530b4e6e069ce266c28d7,
seL4_libs 262a34dcb2f3285be01df9e5404d911132d567a6,
sel4test f27e4f4cdd020ef9b37f15ded76a3b38477761f0.
Use GCC/G++ 14.2, Python 3.12.14, CMake 3.31.10, Ninja 1.13.2,
xmllint from [pinned packages](../../SEL4-X64-BUILD-SCOPE-01/packages.json),
Jinja2 3.1.6, ply 3.11, six 1.17, future 1.0, pyelftools 0.33,
Tempita 0.6, pyfdt 0.3, packaging 26.4, protoc-wheel-0 30.2 and protobuf 6.30.2.
From this directory set UPSTREAM to the absolute disposable source root.

```sh
set -eu
study=$PWD
cd "$UPSTREAM"
cp "$study/domain_vka.c" projects/sel4test/apps/sel4test-tests/src/tests/
mkdir build
cd build
../init-build.sh -DPLATFORM=x86_64 -DSIMULATION=ON -DLibSel4TestPrinterRegex='^DOMAINVKA0001$'
ninja -j4 sel4test-tests
python3 -B "$study/check.py" elf apps/sel4test-driver/sel4test-tests/sel4test-tests
```

Debug x86-64 non-MCS PCID off. The ELF check verifies registration symbol,
allocator symbols and static direct call order only. The unrelated real
libsel4allocman.a fails at TEST_DOMAINVKA0001 and an empty trace fails at
receipt count. Local SHA-256 identities include build path and debug data.

| Artifact | SHA-256 |
| --- | --- |
| domain_vka.c | 906d2c3fa3dc940b4c432d5a4e14946a77a5f8be758efdcca846a58e4733c2ba |
| check.py | 3badb22b843c2536e083592bfb5decf3d03ebcd1cc1ea9f9bf8a90b51bf9ae0d |
| domain_vka.c.obj | 1bd0824781cf85be80e04cc7b295a4eef94a3740e4a195c28c211d816e75c9df |
| sel4test-tests | a64d3d56c4924a2317bd427681a9754dc8a7210f24700a2f8b6e3884e2ab59cf |
| kernel/gen_config/kernel/gen_config.h | 371fb6b0bb95271bd007c2f514ea28215ee3275362f103f1bde9ef5876dc09c6 |

## Stop boundary

The test ELF requires the sel4test-driver CPIO image and booted PC99 kernel.
At initial compilation cpio and qemu-system-x86_64 were absent. Both were
subsequently provisioned for the [prospective protocol](protocol.md). After
coordinator authorization qualify one isolated
development boot with per-event serial capture and a 120 second deadline.
Run python3 -B check.py trace on the complete serial log. Reject omissions,
duplicates, reordered releases, changed balances and sibling substitutions
on copies of actual receipts. Stop at any mismatch or missing event.
Before registered measurement publish a separate reachable protocol with
exact driver, kernel, emulator, controls and budget and await coordinator
approval. Neither paired policies, pressure and partial rollback trials nor
replacement, authority graph, fragmentation or reclamation costs are covered.
