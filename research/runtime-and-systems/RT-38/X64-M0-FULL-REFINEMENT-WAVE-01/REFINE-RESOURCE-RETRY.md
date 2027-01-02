# Refine resource retry

The preregistered launcher reached a new failure after successfully
replaying AInvs under one Isabelle thread, serial proof scheduling and
a 2 GiB Java heap. The worker's 16 GiB cgroup killed Poly/ML while
processing `Refine.ArchEmptyFail`. The failure is recorded in
[attempt 02](attempt-02/receipt.json), its
[JUnit record](attempt-02/junit.xml) and
[cgroup counters](attempt-02/memory-events-after.txt).

Repeat the unchanged ordinary launcher within the remainder of the
six-hour budget. Use the same worker, release inputs, strict settings,
Java cap and one Isabelle thread from attempt 02. Set the available
Poly/ML option `--maxheap 12200` alongside `--minheap 500`.
The proposed cap is in Poly/ML's own MB units. It bounds the ML heap
allocation while retaining headroom for the JVM and other process
memory. This attempt measures whether earlier garbage collection
lets Refine finish within the existing cgroup. It does not make a
numerical claim about the proof's required heap size.

Reuse is restricted to exact heaps independently produced in attempts
01 and 02. Check all four local heap digests before the launcher.
The expected control is readback of the same false proof options and
the new Poly/ML option, followed by normal Refine theory progress.
Accept a completed Refine only after a successful session finish
and a new heap. A kernel kill, an allocation failure under the stated
cap or failure to produce a heap leaves the current profile incomplete.
Retain launcher and JUnit outcomes and any new session and theorem
receipts. No sources or proof options change.
