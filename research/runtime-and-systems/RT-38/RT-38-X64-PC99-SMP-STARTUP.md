# RT-38 exact two-core PC99 startup, CLH enqueue and scheduler entry

**Registry study** `x64-m5-smp-refinement`, criterion c2.

**Experiment** `RT38-PC99-SMP-STARTUP-01`.

**Baseline** Repository `6b5302ce55425fd1a172938040e2d907486f6428`, upstream seL4 `62e345c240a15671484530b4e6e069ce266c28d7`.

**Evidence** Stock upstream ELF rebuilds, two-vCPU emulator observations and independent instruction-byte checks.

**Decision status** Exploratory under proposed [ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

## Question and scope

The [two-core acknowledgement model](RT-38-X64-TWO-CORE-ACK.md)
records a bounded relationship between a remote request, completion
and later reuse. The [profile composition audit](RT-38-X64-PROFILE-COMPOSITION-AUDIT.md)
shows that a two-core configuration request can be masked when a
scheduler configuration has more than one domain. The previous
[Bochs endpoint](RT-38-SEL4-X64-BOCHS-BOOT.md) exercises exact
single-core ELFs. This study asks whether a separate two-node
configuration actually boots a secondary processor on PC99 and
reaches its normal lock acquisition and scheduler startup path.

The [protocol](PC99-SMP-STARTUP-01/protocol.json) fixes two controlled
builds from unchanged upstream source. They use one scheduler
domain and the same settings for PCID, printing, non-MCS, fast path,
VT-x and IOMMU. A one-node image tests a different configured
maximum using the same two Haswell vCPUs and the same inert boot
probe. Configuring two vCPUs alone leaves the distinction between
the emulator topology and the kernel's admitted core count open.
The matched control checks that distinction with a normal boot.

## Mechanism and checks

The primary bootstrap processor starts the secondary application
processor using the local APIC. The primary initializes the
global queue lock before it starts secondary cores. In a CLH
lock, each contender exchanges its request into the queue tail,
then waits for the preceding request to be granted. The upstream
secondary entry `boot_node` sets its local CPU state, signals
startup progress, performs CLH acquisition, initializes its
scheduler state and calls `schedule`. A scoped code observation
looks for the memory exchange and the subsequent call in that
exact linked function. The emulator then stops at those exact
addresses without changing the kernel or boot media.

```mermaid
sequenceDiagram
    participant G as GRUB
    participant P as CPU 0
    participant A as CPU 1
    G->>P: Enter the pinned kernel ELF
    P->>P: Initialize CLH queue
    P->>A: Start application processor
    A->>A: Enter boot_node and announce startup progress
    A->>A: Exchange CLH tail and acquire lock
    A->>A: Initialize per-core state and reach schedule call
    P->>P: Reach inert probe in ring 3
```

The diagram shows the measured SMP progression. The primary
endpoint is an independent observation on CPU 0. Its relative
timing with the secondary's progress is outside the claim.

| Criterion slice | Falsifier | Observation | Remaining work |
| --- | --- | --- | --- |
| Realized topology | Configuration masks two nodes, or another generated option changes. | The generated configuration and CMake cache show one and two nodes. The generated configuration changes only `MAX_NUM_NODES` and `ENABLE_SMP_SUPPORT`. | Keep this profile distinct from the single-core verification target and the combined VT-x/VT-d candidate. |
| Linked code | No AP path, CLH exchange or exact scheduler call in the two-node image, or the AP and CLH symbols appear in the one-node image. | The two-node ELF contains `boot_node`, `start_boot_aps`, `big_kernel_lock` and `clh_lock_init`. Its AP code has a memory `xchg`, predecessor polling and a call of `schedule`. All four AP and lock symbols are absent in the control ELF. | The complete machine semantics of the CLH path and its lock invariant remain open. |
| Ordinary SMP startup | A secondary breakpoint belongs to the wrong CPU, an expected stage is missing or the primary does not reach the probe. | CPU 1 hits AP entry `0xffffffff80811a20`, CLH exchange `0xffffffff80811ad2` and scheduler call `0xffffffff80811ba3`. CPU 0 reaches `0x40000a` with a ring-3 selector and the expected probe register marker. Serial reports nodes 0 and 1 with matching APIC IDs. | The stops establish progression to the call site. They supply no coverage of the scheduler's later transitions or IPI handling. |
| One-node control | The same emulator reports startup of the second node or the control fails to boot. | Bochs has two vCPUs and the kernel announces only node 0. CPU 0 reaches the same ring-3 marker. | No inference about every possible firmware or vCPU topology. |

The [receipt](PC99-SMP-STARTUP-01/evidence.json) records the exact
192,208-byte control ELF, 207,384-byte SMP ELF, decoded configuration,
tool hashes and sampled instructions. The [independent auditor](PC99-SMP-STARTUP-01/audit.py)
interprets the displacement of the observed seven-byte exchange
and independently derives its target at `big_kernel_lock + 0x140`.
It decodes the five-byte relative call and computes the exact
`schedule` symbol address. A separate clean build of the SMP ELF
with the same digest also supplied the program headers and file
bytes. The auditor mapped each AP stop from its linked virtual
address to the reported physical location and matched all three
instruction byte sequences. The debugger stops before each
instruction. Reaching the downstream breakpoint observes progression
past the enqueue along the linked path. It supplies no observation
of a specific contended wait or memory visibility ordering.

## Reproduction

Prepare the [pinned build tools and exact seL4 source tree](RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction)
and [GRUB and Bochs tool roots](RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction).
The runner checks all 1,010 regular seL4 files against the pinned
Git tree and verifies the reused sources and tools by digest.
The environment was CPython 3.12.14 for replay, build Python 3.13.5,
CMake 3.31.6, Ninja 1.12.1, GCC 14.2.0, GNU binutils 2.44, GRUB
2.12-9+deb13u4 and Bochs 3.0 on Linux x86-64. The [runner](PC99-SMP-STARTUP-01/check.py)
uses the existing hash-pinned sparse-media recipe and verifies
the extracted kernel and probe. Two seeded replays each build
both ELFs and boot each once.

```sh
study=research/runtime-and-systems/RT-38/PC99-SMP-STARTUP-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    "$SEL4_SOURCE" "$SEL4_GIT_TREE_JSON" "$SEL4_BUILD_TOOLS" \
    "$GRUB_TOOLS" "$BOCHS_TOOLS" "$out" > "$out/smp-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/smp-$seed.json" || exit 1
done
python3 -B "$study/audit.py"
```

The read-only audit additionally accepts `--smp-elf` to check
physical mappings and file bytes against an independently built
copy with the exact recorded digest. Seed outputs match byte for
byte. The table and diagram show categorical effects, with no
timing or throughput estimates. Hosted Mermaid rendering was
outside the check.

## Limits and implications

Both builds emitted 50 untyped-region notices before reaching
the inert probe. Untyped-memory accounting is outside the test.
The result adds an exact two-vCPU startup observation and a
scope-limited CLH and scheduler evidence chain for X64-M5. The
observations depend on one emulator, firmware and loader profile.
Lock correctness and hardware ordering require separate checks.
The next experiment needs checked lock transitions
under contention and cross-core completion under explicit
memory-ordering and progress assumptions, with independent
hardware observations. The existing two-core acknowledgement
model remains separate. [X64-M5 c2 and c3](../../research-management/registry/stage-6.json)
remain open.
