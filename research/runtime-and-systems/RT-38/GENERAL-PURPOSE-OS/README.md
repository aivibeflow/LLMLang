# RT-38 · A general-purpose OS with a seL4-compatible LLMLang kernel

**Research plan · All studies open.** [Stage 6.5.2](../../../../PLAN.md#652-general-purpose-os-on-a-sel4-compatible-llmlang-kernel) · [Study records](../../../research-management/registry/stage-6.json) · [RT-38](../README.md) · [X64 verification roadmap](../RT-38-SEL4-X64-END-TO-END.md)

Can an LLMLang microkernel preserve the behavior of a pinned seL4 specification while letting two applications use different file systems, network stacks and system call interfaces at the same time? The decisive test is an open file. Change what its path names, crash the server during a read and deliver a late reply. The original client must get the right version with its original authority or an explicit error. A new open must see the new binding.

The implementation target includes **privileged kernel code written in LLMLang**. Run the same LLMLang services on upstream seL4 first to separate language, protocol and kernel defects. This plan proposes tests. It contains no implementation results, new proof claims or changes to the language specification.

## Architecture and alternatives

The proposed boundary keeps threads, address spaces, capability checks, scheduling primitives, interprocess communication (IPC), faults, interrupts and mapping operations in the kernel. User processes choose allocation policies and supply the system services. A capability is a kernel-protected reference carrying specific rights. A path names a resource, while a capability authorizes an operation.

```mermaid
flowchart TB
    A["Native and POSIX clients"] --> N["Per-client namespace roots"]
    B["Unmodified Linux ELF"] --> L["Linux ABI service"]
    L --> N
    N --> F["File and network servers"]
    N --> G["Graphics and audio servers"]
    F --> D["Isolated drivers or driver VM"]
    G --> D
    R["Root task and resource manager"] --> S["Supervisor and service registry"]
    S -.-> F
    S -.-> G
    S -.-> D
    R --> K["Kernel interface under test"]
    F --> K
    D --> K
    K --> U["Reference run on upstream seL4"]
    K --> T["Candidate run on LLMLang kernel"]
```

Solid edges show selected dependencies and the two alternative test runs. Dashed edges show supervision. A client can use an authorized channel directly after lookup. The supervisor stays off the ordinary data path. Drivers, services and the initial authority configuration each have their own trust boundary.

**Selection rule.** Favor the design that can change a policy for one client without rebuilding the kernel, granting unrelated rights or disturbing a sibling. Compare the privileged code touched, new trusted dependencies, application changes, resource cost and proof obligations invalidated by the same changes. Record which alternative wins each workload and where the evidence is insufficient.

| Reference design | Idea to test | Cost or competing option |
|---|---|---|
| [seL4](https://sel4.systems/About/FAQ.html#resource-management) and [Fiasco / L4Re](https://github.com/kernkonzept/fiasco) | Delegate authority over physical memory, including storage for kernel objects. Mix time-sharing, real-time work and guests. | Compare explicit placement and reclamation with [factory quotas](https://github.com/kernkonzept/l4re-core/blob/master/l4sys/include/factory.h) that hide allocation details. |
| [Genode and Sculpt](https://genode.org/documentation/articles/sculpt-26-04) | A parent supplies resources and routes service requests. Change the component graph at runtime. | Reconfiguration needs an ownership and session protocol. Sculpt 26.04 on PC uses a NOVA derivative. Its [seL4 variant is experimental](https://sel4.systems/tools.html). Compare dynamic routing with a [static Microkit configuration](https://github.com/seL4/microkit). |
| [QNX](https://www.qnx.com/developers/docs/8.0/com.qnx.doc.neutrino.sys_arch/topic/proc.html) and [HelenOS](https://github.com/HelenOS/helenos) | Compare POSIX resource managers and synchronous request/reply with separately replaceable servers. | QNX bundles process management with the microkernel in `procnto`. A new interface like HelenOS adds porting work. |
| [Zircon](https://fuchsia.dev/fuchsia-src/reference/kernel_objects/objects) and [Managarm](https://github.com/managarm/managarm) | Combine handle-carrying messages, event delivery and asynchronous operations. | Rich kernel objects simplify applications. User-level protocols let us change queuing, memory and process policies. |
| [GNU Hurd](https://www.gnu.org/software/hurd/hurd/translator.html) and [Redox](https://doc.redox-os.org/book/schemes.html) | Export resources through user-defined servers, paths or named schemes. | Compare multiple lookup hops and delegated trust with a single virtual file system (VFS). |
| [MINIX 3](https://github.com/Stichting-MINIX-Research-Foundation/minix/tree/master/minix/servers/rs) | Monitor services, reconnect clients and migrate state. | Restart alone can lose state or duplicate an external effect. |
| [Starnix](https://fuchsia.dev/fuchsia-src/concepts/starnix) and [Neptune OS](https://github.com/cl91/NeptuneOS) | Implement an application binary interface (ABI) in user space. Consider Linux first and an NT-style executive later. | Compare the compatibility burden with porting source or operating a guest VM. Neptune is an experimental precedent on a seL4 fork. |

**Workload coverage.** Use a sandboxed browser, a background build and interactive audio as the desktop case. Use a concurrent file service as the server case and a sensor with a bounded control period as the embedded case. For mobile devices add suspend, resume and a changing network route. Start with synthetic loads on PC99 and record the available driver and application coverage for each workload. Repeat on a named device before extending a claim to another platform. A working desktop, an architecture supported by seL4 and a verified target are three separate claims.

## Execution order

1. **Start with a discriminating pair.** OS-01 compares the reference kernel and one privileged LLMLang transition. On the control system, launch two isolated tasks, transfer a read-only page, reject a write and settle the page lease. This is the first point to stop and report an unrepresentable ABI, missing primitive or unverifiable assumption.
2. **Build outward.** OS-02 establishes ownership for OS-03. Once the synchronous control works, branch into CPU policy (OS-04), names (OS-05) and recovery (OS-06). Test the OS-07 syscall entry independently before connecting it to those servers. Bring up OS-08 first with a simulated device.
3. **Integrate progressively.** Run OS-09 with a native client and an in-memory store, then with the Linux binary. Repeat on the LLMLang kernel as its executable coverage grows. Add load, SMP and device variants separately. Preserve the result for each earlier profile.

The OS numbers identify tests within RT-38. KRN numbers refer to [kernel work packages](../README.md#2-work-packages) and X64-M numbers to [verification milestones](../RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria). The [registry](../../../research-management/registry/stage-6.json) holds their stable IDs and closure criteria. Each section gives its controls and a way to disprove the candidate.

## OS-01 Kernel and language boundary

**`os-kernel-boundary` · KRN-01–06, 10–12 · X64-M0–M3.** The planning baseline is LLMLang `dee9cf9e6024dabe69e74587fa616e13ca99aa63` with the [seL4 17.0.0 and l4v pins](../RT-38-SEL4-X64-UPSTREAM-BASELINE.md). Use PC99 x86-64, one core, non-MCS, fast path and VT-x disabled, with no DMA-dependent devices. Inspect the generated configuration and actual ELF image as in the [build study](../RT-38-SEL4-X64-BUILD-SCOPE.md). The existing [RV64 pilot](../README.md) supplies methods for testing isolation and IPC within its own scope.

**Reference path.** Preserve the [two-thread BootInfo control](../PC99-TWO-READY-QUEUE-01/REPORT.md). The original fixtures exposed no ordinary untyped descriptor for a child. Record that refusal and run a separately identified capacity profile when required. Decode the initial capability ranges independently before creating the child's address space, thread, stack and endpoint.

Check client/server pairs C/C, LLMLang/C, C/LLMLang and LLMLang/LLMLang on that kernel. Compare message registers, IPC buffer layout, argument widths, alignment, errors and returned rights with the pinned `libsel4` headers and an independent decoder. Account for each C or assembly adapter, its privilege and its size. Deliberately shift a field and introduce a hosted import. Either must fail admission.

**Implementation path.** Express the privileged operations in the LLMLang Semantic Program Graph (SPG). Start with [capability lookup and a wrong guard](../PC99-OWN-CNODE-GUARD-01/REPORT.md), then an endpoint send to a waiting receiver. Compare the caller, receiver, queues, authority, error and next runnable thread before and after success, denied access, cancellation and empty queues. Check permitted outcomes against the pinned abstract transition relation. A matching return value with a wrongly awakened thread fails. Extend to allocation, mapping, revocation, scheduling, exceptions and boot under the existing X64 gates.

Audit entry, initialization, cleanup and all reachable dependencies against [ADR-076](../../../../draft/adr/076-target-profile-capability-bitset.md) and the [RT-37 freestanding work](../../RT-37/README.md). Check `only_features`, stack bounds, hidden allocation, blocking and runtime calls. Keep package bodies in SPG records. Log unsupported compiler features and compare explicit state machines with `lang.task_stackless` only where admitted. Separate language feature flags from runtime authority over kernel objects.

## OS-02 Components and resources

**`os-resource-domains` · KRN-02, 04, 07–10.** Can a parent confine a misbehaving child while another child still runs? Compare a central allocator with hierarchical delegation. The initial task partitions untyped memory. Authorized managers retype it into frames, thread control blocks, capability tables (CNodes), page tables and endpoints. Count physical bytes, slots, pinned buffers and CPU time separately. Charge the allocator's own metadata. Use [RT-25 ownership](../../RT-25/RT-25-COMPONENT-ALLOCATOR-OWNERSHIP-2026-11-25.md) and [RT-26 delegated quota reclamation](../../RT-26/RT-26-DELEGATED-QUOTA-RECLAMATION-2026-11-25.md) to distinguish available, reserved and unsettled resources.

Give a browser a display, selected files and a filtered network service. Withhold microphone access. Replace the network service for this client only. Test a broker that forwards only an attenuated right, a stale handle, an existing writable alias and attempts to obtain the device through another path. Compare observed access to a separately constructed authority graph. A numeric slot in shared memory cannot transfer a capability. Use kernel-mediated transfer into a reserved receiving slot with the intended rights.

Repeat allocation, partial failure, exhaustion, cancellation, revocation and reuse for 10,000 cycles per policy. Track sibling progress, leaked slots, peak bytes, fragmentation and p99 reclamation time. Reject residual authority, premature accounting credit or a page containing the previous owner's data. The [frame and IPC model](../RT-38-COMPOSED-MAPPING-AND-IPC-2026-11-25.md) motivates a lease that binds a frame to an owner and generation. Reuse requires all relevant mappings and accesses to be quiescent.

After the basic allocator, compare demand paging, copy-on-write and swap with resident private pages. Inject a fault under memory pressure in the pager itself. Reserve a bounded recovery pool and trace circular waits. Consider NUMA placement only on a separately specified multi-node machine.

The [Linux descriptor lease study](LEASE-FD-01/REPORT.md) recorded both quota policies through teardown. Its independent checker stopped on reordered evidence, leaving the comparison inconclusive. The [replacement ledger](LEASE-FD-AUDIT-01/REPORT.md) reconciled the eight archived traces and rejected ten original evidence changes plus one missing-field control.

The [paired Linux trace](CQ-LEASE-01/REPORT.md) settled 20,002 loans per policy across 10,000 normal epochs and one exit each. Physical frame and capability accounting remain open. The [booted PC99 allocation attempt](OS-02-ALLOC-01/REPORT.md) captured BootInfo and timed out before the terminal receipt dump. Neither policy has a verified balance. The [VKA integration](OS-02-VKA/REPORT.md) observed a sibling frame lookup after first-helper cleanup in two separate process CSpaces. The [paired replacement trial](OS-02-PAIR-01/REPORT.md) recorded both arms but its checker stopped before applying the pressure edit. Policy selection and authority tests remain open.

## OS-03 Asynchronous IPC

**`os-async-ipc` · KRN-05, 09, 10, 14.** Can asynchronous delivery improve throughput for independent requests without losing cancellation, ownership or a short-call latency budget?

| Arm | Exchange | What wakes the client |
|---|---|---|
| Synchronous control | seL4 endpoint call and reply, one outstanding call per waiting worker | The reply or a supervised failure |
| Readiness | Two ordered message queues, each carrying bytes and references to transferred rights. Multiplex channel, socket, timer and peer-close signals in one event loop. | A subscription key identifies a ready source. Drain messages, dispatch by transaction ID and rearm the one-shot wait. |
| Completion | Submit a bundle of actions to a submission queue (SQ). A completion queue (CQ) carries the context and results of the exchange. | A completed operation resumes a waiting task. Check transport status, server status and actual byte count separately. |

[Zircon channels](https://fuchsia.dev/fuchsia-src/reference/kernel_objects/channel) permit both asynchronous writes and synchronous calls. [Port waits](https://fuchsia.dev/fuchsia-src/reference/syscalls/object_wait_async) report readiness. A [FIDL transaction ID](https://fuchsia.dev/fuchsia-src/reference/fidl/language/wire-format) pairs a reply with a request. For two replies in reverse order, one event can suffice.

In [Managarm's Thor](https://github.com/managarm/managarm/blob/aa774147325297cb0297960c7ac7c3639ae8489f/kernel/thor/generic/stream.cpp#L72-L165), two stream ends called lanes match send/receive and descriptor push/pull actions. Offer/accept opens a conversation. Model [File::readSome](https://github.com/managarm/managarm/blob/aa774147325297cb0297960c7ac7c3639ae8489f/protocols/fs/src/client.cpp#L186-L224) as a request, caller credentials and two receives for status and data. The [Helix dispatcher](https://github.com/managarm/managarm/blob/aa774147325297cb0297960c7ac7c3639ae8489f/hel/include/helix/ipc.hpp#L709-L747) associates the bundle with a context. Test partial failure explicitly. Credentials identify the caller, and separate rights authorize access.

**Candidate on seL4.** Bootstrap with endpoints. Map bounded single-producer/single-consumer rings and transfer data via checked offsets into authorized frames, analogous to a [Zircon VMO](https://fuchsia.dev/fuchsia-src/reference/kernel_objects/vm_object). Keep writable queue metadata under one owner per field. Validate bounds, lengths, indices and generation before use. For an untrusted peer, import descriptors through kernel IPC or remove write access before inspection. Race validation with a mutation. Publish initialized slots and return consumed slots with release stores, pair both with acquire loads and test the emitted instructions against [ADR-052](../../../../draft/adr/052-ownership-and-memory-model.md). Use coalescing [notifications](https://github.com/seL4/seL4/blob/master/manual/parts/notifications.tex) to wake a consumer. Drain and recheck the queue before sleep.

```mermaid
sequenceDiagram
    participant C as Client
    participant S as File server
    participant Q as Completion queue
    C->>S: Submit reads 101 and 102
    S->>Q: Publish result 102
    S->>Q: Publish result 101
    S-->>C: Notify once
    C->>Q: Drain both records
    C->>C: Resume each task by generation and ID
```

The diagram illustrates a legal completion order. The queue holds the count. Notification bits may merge. For each accepted request, require exactly one client-visible terminal outcome, which may include cancellation or an unknown external effect. Keep the buffer lease until all readers and writers finish or their access is demonstrably withdrawn. Reserve completion capacity before accepting work. Apply backpressure on full rings.

**Discriminators.** Force index wrap, duplicate IDs, sleep races, peer death and a reply racing cancellation. In a separate 128-slot run accept 100 requests and publish all completions before a single wakeup. Compare the trace with a separate state machine using the [RT-26 cancellation study](../../RT-26/RT-26-CANCELLATION-ACCOUNTING.md) as background. A missed wakeup, stale write or double settlement rejects the protocol.

Sweep 16 B, 4 KiB and 1 MiB at depths 1, 8 and 64. Match useful work and offered concurrency across arms. Charge worker stacks and queue storage separately under the same memory limit. Compare fragmented copies and pre-mapped buffers at sizes requiring them. Separate setup, mapping and steady-state transfer. Record p50/p99/p99.9 latency, useful bytes/s, CPU time per operation, copies, wakeups and retained pages. Keep the simple call where the alternatives show no reliable benefit.

The [single-slot model](CQ-ARM-01/REPORT.md) used three conditional signals versus six unconditional signals across six schedules. Both policies directly woke the client twice. The stock seL4 comparison remains open. In the [two-generation model](CQ-ARM-02/REPORT.md), four of six histories required another wait cycle after an empty inspection. Omitting the recheck left a blocked client with a ready reply in the rearm-gap control.

In the [Linux eventfd prototype](CQ-EVENTFD-01/REPORT.md), one counter read returned 1 for 100 shared replies after producer exit. Using that value as queue depth stranded a reply in a two-slot control.

The [Linux lease and completion run](CQ-LEASE-01/REPORT.md) checked reversed replies through 79 wraps per policy and settled two outstanding loans on each peer exit.

The [Linux wake experiment](CQ-WAKE-01/REPORT.md) observed a sleeping waiter drain 100 records from 128 slots after one signal. Omitting the recheck stranded both records in the paired gap control.

The [interrupted publication study](CQ-CUT-01/REPORT.md) recovered 65 committed replies and retired the remaining 63 requests after a producer exited before signalling. The [independent review](CQ-CUT-01/REVIEW.md) closes c1 for the [registered Linux schedules](CQ-CUT-01/protocol.md). The c2 comparison of three transports on named hardware remains open.

## OS-04 CPU policy and scaling

**`os-scheduling` · KRN-05, 09, 13, 14.** Mix periodic audio, interactive input and a background build sharing a server. Compare fixed priorities with round robin among equals, a user-level weighted policy and a separate mixed-criticality scheduling (MCS) build. Test a deadline policy with explicit admission control. Include an overloaded run, priority inversion and a blocked high-priority client using a passive server. Track scheduling-context donation and return across reply, timeout and failure.

A [seL4 MCS budget](https://github.com/seL4/seL4/blob/master/manual/parts/threads.tex) limits consumption. Measure minimum service independently. Compare [Zircon's fair and deadline policies](https://fuchsia.dev/fuchsia-src/concepts/kernel/kernel_scheduling) and [Genode base-hw scheduling](https://genode.org/documentation/release-notes/25.08#Kernel_scheduling_for_fairness_and_low_latency) as policy references. Reconstruct time shares, maximum wait, deadline misses, jitter and input-to-response p99 from dispatch traces. Reject a policy for a profile if it starves a runnable client or breaks a preregistered limit. Hard real-time claims require separate worst-case analysis.

On symmetric multiprocessing (SMP) hardware compare one server with per-core workers and queues on 1, 2 and 4 physical cores where available. Fix affinity, topology and frequency policy. Vary local versus remote IPC, migration and fixed versus proportional load. Report throughput `T(n)`, efficiency `T(n)/(n × T(1))` and tail latency. Instrument queue wait and [kernel lock contention](https://sel4.systems/About/FAQ.html#does-sel4-support-multicore) separately. If sharding fails, compare one kernel instance per core as a later design with explicit cross-core ownership and revocation obligations.

## OS-05 Namespaces and translators

The [live lookup costs](OS-05-COST-01/REPORT.md) cover 3,040 queries and 128 updates. Caching saved packets in every pair. Elapsed time fell in five of eight central pairs and seven of eight delegated pairs. The [lookup cost review](OS-05-COST-01/REVIEW.md) closes c1 for the registered serial Linux workloads.

[Registered model protocol](OS-05-C1/protocol.md) for c1. [Two-root results](OS-05-C1/REPORT.md) cover serial model traces. The [retained descriptor protocol](OS-05-C2/protocol.md) covers c2 on Linux. The [Linux trace](OS-05-C2/REPORT.md) separates retained access from new opens. The [activation protocol](OS-05-ACT-C1/protocol.md) tests paired opens during startup. The [activation trace](OS-05-ACT-C1/REPORT.md) records an interrupted checker run. The [prospective amendment](OS-05-ACT-V2/protocol.md) separates archive and fresh checks. The [amended results](OS-05-ACT-V2/REPORT.md) report both checks separately. The [live lookup protocol](OS-05-LIVE-01/protocol.md) and [live descriptor results](OS-05-LIVE-01/REPORT.md) cover the c2 comparison across two process topologies. The [independent review](OS-05-LIVE-01/REVIEW.md) closes c2 for the registered resolver comparison. All 104 requests matched the reference. Both registered criteria are met. Cancellation before readiness, concurrent lookup costs and kernel integration remain separate work.

**`os-namespace-routing` · KRN-08, 10.** Compare one VFS with [Hurd-style distributed lookup](https://www.gnu.org/software/hurd/hurd/virtual_file_system.html). A translator is a user process that serves a node or subtree. An active binding names a live server. A passive binding stores a launch description. Test concurrent first access, failed activation and cleanup. Constrain the launcher to the binding owner's delegated resources.

Start an absolute lookup from the client's root and a relative lookup from its authorized directory. Each server consumes a prefix, returns a restricted object reference and the unconsumed suffix, or ends the lookup with an error. Bound retries, path expansion and activation depth. After `open`, use the returned object directly for `read`. Remapping a name does not revoke an existing capability.

| Test | Expected observation |
|---|---|
| Resolve `/data/report` in two roots | One client gets `ABC`, the other `XYZ`. Rebind only the first root. Check both old handles and the next two opens. |
| Chain a [host selector and remote file server](https://www.gnu.org/software/hurd/hurd/translator/ftpfs.html) | Resolve a host under a local mock, then expose an archive or a generated file below it. Check each hop and credentials. |
| [Remap](https://www.gnu.org/software/hurd/hurd/translator/remap.html) an interpreter and a socket service independently | One process uses a different interpreter and filtered network stack. A sibling retains the original routes. Existing descriptors remain explicitly accounted for. |
| Supply cycles, parent traversal, escaping symlinks and a server returning excessive authority | Lookup stops with the registered error or stays within the applicable root and policy. Reject any authority gain or unbounded retry. |

Compare each trace with a separately authored resolver over a frozen binding graph. Measure IPC count and cold, warm and invalidated-cache lookup time. Check cache keys against namespace generation, credentials and rights. Record whether the common path is worth caching after charging invalidation and revocation costs.

## OS-06 Recovery and live update

[Counter and append protocol](OS-06-APPEND-C1/protocol.md) for c1. The [Linux process results](OS-06-APPEND-C1/REPORT.md) compare recovery at three exit boundaries. The [quarantine protocol](OS-06-QUARANTINE-C1/protocol.md) covers incomplete and repeated records. The [setup failure](OS-06-QUARANTINE-C1/REPORT.md) prevented all paired observations. The [second protocol](OS-06-QUARANTINE-V2/protocol.md) pins a qualified interpreter. The [sealed input comparison](OS-06-QUARANTINE-V2/REPORT.md) covers six pairs. The [journal and handoff protocol](OS-06-HANDOFF-C1/protocol.md) adds a standby process and planned migration. The [handoff results](OS-06-HANDOFF-C1/REPORT.md) distinguish abrupt exits from planned transfer. The [progress watchdog protocol](OS-06-PROGRESS-C2/protocol.md) tests c2. The [watchdog results](OS-06-PROGRESS-C2/REPORT.md) separate detection from restoration for orderly exit and stalled progress. The [uncertain effect protocol](OS-06-RETRY-C2/protocol.md) tests a one-retry budget against an independent kernel counter. The [retry results](OS-06-RETRY-C2/REPORT.md) compare caller uncertainty and actual increments after delivery loss. The [process exit protocol](OS-06-GAP-C2/protocol.md) tests the interval between a direct effect and cache insertion alongside the other c2 cuts. The [process exit results](OS-06-GAP-C2/REPORT.md#criterion-to-evidence-review) map the five traces to the c2 obligations. The [recovery and retry review](OS-06-GAP-C2/C2-REVIEW.md) closes c2 for serial private Linux processes. The [matched protocol](OS-06-MATCHED-C1/protocol.md) compares six policies on a counter and a Linux pseudoterminal. The [matched results](OS-06-MATCHED-C1/REPORT.md#criterion-to-evidence-mapping) separate service rollback from delivered effects. The [matched policy review](OS-06-MATCHED-C1/C1-REVIEW.md) closes c1 and completes the registered study for the serial Linux fixtures. Hardware durability and concurrent fencing remain open engineering questions.

**`os-recovery` · KRN-05, 08–10.** Can a service change process identity while clients keep their sessions? Adapt three MINIX 3 roles. A [supervisor](https://github.com/Stichting-MINIX-Research-Foundation/minix/blob/master/minix/servers/rs/request.c#L991-L1039) watches exits, heartbeats and progress. A registry publishes a stable service ID, current generation and endpoint. A lifecycle library provides fresh start, restart, quiesce, save and restore hooks. Compare a responsive but stalled service with a dead one. Bound retries, add backoff and expose a failed state.

```mermaid
stateDiagram-v2
    [*] --> Running
    Running --> Draining: planned upgrade
    Draining --> Staging: save state
    Staging --> Running: upgrade rollback
    Running --> Fencing: crash or stall
    Fencing --> Staging: revoke and rebuild
    Staging --> Published: commit new generation
    Published --> Running: reconnect clients
    Staging --> Failed: no safe instance
    Failed --> [*]
```

Rollback to the old instance is available only on a planned update while it remains safe to resume. After a crash, quarantine outstanding buffers, withdraw old authority and reconstruct from information outside the failed process. Before publishing a replacement, fence the previous writer at the resource itself. Check the generation when committing each effect. Give clients a fresh endpoint through an authorized broker. Reject completions from the previous generation even when a request ID repeats.

Use the [MINIX counter example](https://github.com/Stichting-MINIX-Research-Foundation/minix/blob/master/minix/drivers/examples/hello/hello.c#L77-L143) to distinguish loss on cold restart from migration during an upgrade. Extend the fixture to block reads and a non-idempotent append. Compare cold restart, reconstruction from authoritative objects, a checkpoint, a journal, a standby replica and planned transfer. Corrupt a snapshot, change its schema and fail the new instance before publication. Freeze the expected recovery point and permissible loss for each policy.

Inject failure before an effect, after the effect but before acknowledgement, and after reply publication. Model [block-device reopening and bounded retries](https://github.com/Stichting-MINIX-Research-Foundation/minix/blob/master/minix/lib/libbdev/NOTES) separately from [invalidated character-device handles](https://github.com/Stichting-MINIX-Research-Foundation/minix/blob/master/minix/servers/vfs/dmap.c#L274-L312). Retry a versioned read only when identity and authority survive. For an append, require durable deduplication tied to the effect or report an ambiguous outcome. The supervisor cannot infer committed work from a timeout. A heartbeat also cannot establish that a live driver returns correct data. Include a responsive driver returning a corrupt block and check whether end-to-end validation detects it.

Compare against an external log of actual effects. Report detection and restoration time separately, lost and duplicated effects, stale admissions and outstanding resources. Reject silent rollback beyond the registered recovery point, duplicate appends or overlapping writer authority across generations.

## OS-07 Compatibility environments

The [fixed ELF comparison](OS-07-ELF-01/REPORT.md) matched all four Linux and emulated service pairs on the [registered inputs](OS-07-ELF-01/protocol.md). The [review](OS-07-ELF-01/REVIEW.md) closes c2 for this static ELF and Unicorn file service. The [PC99 dispatch test](OS-07-ENTRY-01/REPORT.md) found that eight controls select ordinary dispatch before a fault-only service can mediate. Native seL4 entry remains open under c1.

**`os-linux-abi` · KRN-03, 05, 08, 10.** Keep a native API and [source-level POSIX support](../../RT-10/POSIX-RUNTIME-ARCHITECTURE.md) independent of Linux binary support. The [LLMLang libc plan](../../../../plan-libc.md) concerns a library calling Linux. This study asks how an OS can service the calls made by an existing binary.

In [Starnix](https://fuchsia.dev/fuchsia-src/concepts/starnix/syscalls) a Zircon thread runs Linux code in a restricted region. On a syscall Zircon saves registers and returns the same thread to user-space Starnix code with access to shared container state. The handler computes the result or negative errno, processes pending signals and resumes restricted execution. A separate IPC round trip per syscall is optional. A [container](https://fuchsia.dev/fuchsia-src/concepts/starnix/containers) defines its file systems, libraries and initial process.

**First decide whether interception is sound.** Tabulate the x86-64 entry instruction, number register, argument registers, clobbers, restart PC, return value and all native seL4 entry paths. [UnknownSyscall](https://github.com/seL4/seL4/blob/master/manual/parts/threads.tex#L434-L450) forwards only calls the kernel does not recognize. Check collisions and the rights reachable from guest code. Reject a route if a necessary call escapes handling or can exercise unintended native authority. Compare fault IPC, a separately specified restricted mode extension and guest virtualization. Track a recompiled adapter as a source-only fallback. A kernel extension changes the specification and reopens affected proofs.

**Then test behavior.** Load one unchanged static x86-64 ELF using direct syscalls. Run the identical bytes on Linux and on the candidate. Start with `openat`, `read`, `pread64`, `dup`, `close`, `write` and `exit`. Independently check stdout bytes, raw return values (including negative error numbers) and final file positions, including missing files, invalid descriptors and invalid pointers.

| Operations on a file containing `ABC` | Required result |
|---|---|
| Open, then `dup` | Two descriptors refer to one open file description. |
| Read one byte through the first descriptor | `A`, shared position 1 |
| Positioned read at offset 2 through the second | `C`, shared position still 1 |
| Read one byte through the second | `B`, shared position 2 |
| Close the first and read from it again | `-EBADF` from the raw syscall, second descriptor still usable |

Expand coverage in separate cohorts for the `PT_INTERP` loader and libraries, `fork/clone/execve`, memory mapping, signals, `futex`, sockets, `epoll`, mount namespaces, [VFS and procfs](https://fuchsia.dev/fuchsia-src/concepts/starnix/vfs), then device-specific `ioctl`. Publish a support matrix by architecture, flags, calls and programs. Track unsupported cases and Linux kernel modules separately. A later NT/Win32 study would need its own loader, object, process and compatibility tests.

## OS-08 Drivers and virtualization

**`os-driver-isolation` · KRN-04, 05, 08, 13.** Use the same block-service contract for a simulated device, a user-mode LLMLang driver with restricted memory-mapped I/O and IRQ rights, and a [Linux driver in a VM](https://sel4.systems/About/how-to-use.html). Compare this with adapting an existing driver to a user-space runtime. Keep ported code, privileged shims and guest dependencies visible. Extend to a network device, then graphics and audio only with matched device support.

Exercise an interrupt masked across reset, driver death mid-transfer, a late write and a stale acknowledgement. Compare payloads and reset events with a separate device model and hardware trace where available. Direct memory access (DMA) can outlive the driver. Bind each buffer to its frame, lease generation and detach epoch. Stop submissions, drain device activity and obtain the exact CPU and I/O translation invalidation acknowledgements before reuse. A missing drain must leave the buffer quarantined. Reuse the [conditional acknowledgement model](../RT-38-SCOPED-SMP-DMA-REUSE-2026-11-25.md) and try a wrong generation with the same frame.

Report reset latency, interrupts, copy count, throughput, CPU cost, adaptation effort and trusted code per configuration. Keep Intel VT-x/EPT guest isolation separate from VT-d/IOMMU device translation. Test a combined profile only with explicit composition under X64-M7. A VM that boots establishes neither device isolation nor safe reclamation.

## OS-09 Integrated read across replacement

The [host protocol](OS-09-READ-C1/protocol.md) registers the two-client matrix for c1 and a direct Linux control. The [host results](OS-09-READ-C1/REPORT.md#criterion-to-evidence-mapping) map ten paired schedules and the direct rebinding control to c1. The [host matrix review](OS-09-READ-C1/C1-REVIEW.md) closes c1 for the native broker API and interpreted ELF. Direct Linux covered normal rebinding only. The admitted kernel and upstream comparison remains open under c2.

**`os-integrated-read` · KRN-10–14.** Use a local, deterministic store behind `/cloud/report`. Run this schedule first with native clients, then with two single-threaded instances of the OS-07 ELF. Both open v1 before rebinding. Each submits one blocking positioned read. Synchronize them at the server so both requests are outstanding without requiring `clone`. Track a stable open object ID, version, rights and explicit offset separately from the current route to its server.

```mermaid
sequenceDiagram
    participant C as Client pair
    participant N as Resolver
    participant A as Server 41
    participant H as Harness
    participant S as Supervisor
    participant B as Server 42
    C->>N: Open v1 twice
    N-->>C: Read-only handles
    C->>A: Read offsets 0 and 2
    H->>N: Rebind path to v2
    A-->>H: Hold one completion
    H->>A: Stop server
    S->>S: Detect exit and fence 41
    S->>B: Restore v1 access if valid
    C->>B: Resume eligible reads
    H-->>C: Deliver old completion
    C->>C: Discard stale reply
    B-->>C: Return v1 bytes or errors
    C->>N: Open path again
    N-->>C: Handle for v2
```

The diagram shows the harness withholding a published completion until the new generation takes over. In a separate run, kill the server before publication. The independent oracle reads a version ledger, binding changes, rights and the accepted request set without consulting the implementation's verdict.

| Variation | What the oracle requires |
|---|---|
| No fault, then rebinding | The old object contains `ABC` and the new object contains `XYZ`. Offsets 0 and 2 yield `A` and `C` on the old handle. |
| Restart with retained v1 and valid authority | Return the same v1 bytes after recovery. Reject a stale completion once the generation changes. No writable right appears. |
| Purged v1, revoked read authority or failed restoration | Return the registered failure for the affected requests. Never silently reopen by name or return v2 data on the old handle. |
| Cancellation, full queue, out-of-order replies and a repeated crash | Every accepted operation settles once at the client. Check refused admissions separately. No leased frame returns to the allocator while access is possible. |

Classify lost objects, stale generations and ambiguous external effects in the internal trace even when the Linux interface maps several cases to `-EIO` for a raw Linux syscall. Check authority and resource balances after each run. A faster system that returns the wrong version fails the experiment.

Repeat on the same admitted target with the privileged LLMLang implementation. Compare three changes separately — a service upgrade, a per-client routing change and a kernel transition change. Record affected SPG nodes, invalidated proof dependencies, changed trusted code and time to reproduce independently. List unavailable runs explicitly. A native-only pass leaves the Linux and candidate-kernel comparisons open.

## Evidence and decisions

The planning baseline supplies prior work and proposed inputs. **Before collecting observations**, publish a separate reachable protocol commit for each experiment following the [registry guide](../../../research-management/registry/README.md). Freeze the fixture bytes, independent oracle, allowed outcomes, mutations, workloads, fault points, seeds, repetition and timeout budgets, cost limits, and the threshold that would change the design choice. Tie each artifact to a study ID and criterion. Record amendments and repeat affected cases. The numbers in this plan are proposed workload settings.

* **Build record.** Pin the resolved SPG, contracts, providers, toolchain, seL4 and l4v revisions, theorem statements, machine model, CPU features, policy, configuration, boot inputs and linked and loaded bytes. Include exact commands, foreign adapters and the trusted computing base. Reject a stale proof or mismatched profile in a negative control.
* **Independent checks.** Keep the oracle separate from the producer. Preserve raw event order, accepted and refused requests, missing attempts, timestamps and clock source, versions, generation, rights, effects and buffer ownership. Inject an omitted, duplicated, reordered or wrong-subject event and check detection. A missing prerequisite leaves a named rerun open.
* **Performance.** Use emulation to discriminate behavior. For physical measurements pair runs by machine and workload, randomize arm order and separate warmup, startup and steady state. Publish sample counts, trial-level uncertainty, tail sample support, failures, cost and memory use. Choose a more complex variant only where it meets safety and service limits and shows a reproducible advantage under the frozen rule. Retain inconclusive comparisons.
* **Proof scope.** Follow [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) for LLMLang-owned semantics, verification IR, obligation generation and independent checking. Isabelle/l4v replay is an explicit research route. Keep [ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md) proposed. Re-establish initialization and step refinement for the LLMLang implementation, translation to the exact image, and separate integrity, access-control availability and confidentiality properties. Require matching premises for boot, fast paths, scheduling, concurrency and devices. Upstream proofs do not transfer automatically.
* **Handoff.** Publish each scoped result with the [report template](../../../templates/REPORT-TEMPLATE.md), raw data, reproduction commands, controls, exclusions and remaining assumptions. Link the report to the exact registry criteria and refresh the indexes. Distinguish a refuted design from an unperformed test. No RT-38 proof milestone closes through these service experiments alone.

The first decision is whether the pinned interface can support an isolated LLMLang service pair and a corresponding privileged transition. If it cannot, identify the smallest missing compiler, machine or kernel mechanism before expanding the service set. Revisit new kernel primitives only when a measured cost or a demonstrated enforcement gap warrants a change to the specification.
