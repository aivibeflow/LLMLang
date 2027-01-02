# TCP transport after native task cancellation acknowledgment

- **Registry study** `runtime-budget-settlement`, criterion c3
- **Experiment** RT26-TCP-CANCELLED-OFFLOAD-01
- **Baseline** `4d0f9605659a1007f75e8860123c98142083918d`
- **Evidence** Executable Linux loopback socket and ordinary native task observations
- **Status** Bounded transport and delegation evidence, criteria c2 and c3 open

## Question and scope

Can one receive be attributed to a blocking provider after cancellation was acknowledged, while separating TCP transport, the peer's copied bytes, queue consumption, and bytes delivered to the cancelled task? The [ordinary cancelled offload experiment](RT-26-CANCELLED-OFFLOAD-DELIVERY.md) used a Unix datagram and observed that the delegate can finish while the awaiting task receives no result. The [TCP accounting experiment](RT-26-TCP-TRANSPORT-ACCOUNTING-2026-11-25.md) showed that two descriptors can expose one socket counter. This [preregistered experiment](TCP-CANCELLED-OFFLOAD-01/protocol.json) joins those two observations in one ordinary local LLMLang cancellable pair. One task delegates a receive to the blocking pool. Its sibling observes the pending task, requests cancellation in two cases, and calls the fixture's transport observer before releasing the delegate.

The provider ledger grants three logical bytes from a local five-byte allowance. The exact grant is for one research-provider invocation. It leaves two available for a competing provider request and holds credit until a matching delivery. The test independently checks the existing scheduler's cancellation acknowledgment, completion and cleanup signals. It does not convert provider-owned quota into executor admission authority. [ADR-056](../../../draft/adr/056-resource-accounting-and-attribution.md) and [ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md) describe these accounting and authorization boundaries.

## Method

The native [task bodies](TCP-CANCELLED-OFFLOAD-01/bodies.json) use the normal cancellable pair, blocking offload and owned cleanup. The [provider](TCP-CANCELLED-OFFLOAD-01/provider.c) starts its delegated call, then waits for the peer to release a gate. At that point a private TCP loopback connection and its duplicate receiving descriptor are already open. The [TCP observer](TCP-CANCELLED-OFFLOAD-01/transport.h) checks that the two receiving descriptors share a Linux `SO_COOKIE` and that the sender has a distinct cookie. It samples each descriptor's `TCP_INFO` payload count and `FIONREAD` queue length.

The peer checks the actual cancellation acknowledgment or the no-cancel control, while the TCP counters and queue still show zero payload. It then writes two or seven bytes to the connection, waits for the sender-side TCP acknowledgment and receiver queue growth, and peeks two bytes through the alias. A second sample confirms that the whole payload still waits in the queue. The peer checks the peek count in LLMLang. The research provider records the copied bytes. The delegate then calls `recv` once with a fixed three-byte buffer. The task's normal result or cancellation is observed before an outer reader drains any residual bytes.

```mermaid
sequenceDiagram
    participant P as Native sibling task
    participant D as Blocking delegate
    participant S as One loopback TCP connection
    participant L as Fixture ledger
    D->>D: Enter and wait while three logical bytes are held
    P->>P: Confirm actual cancellation request or use no-cancel control
    P->>S: Observe zero and then send fixture payload
    P->>S: Peek on alias, observe unchanged queue and TCP payload
    P->>D: Release gate
    D->>S: Receive once into a three-byte buffer
    D-->>P: Delegate returns before cleanup and native completion
    alt Normal result delivered
        P->>L: Matching source result settles once
    else Awaiting task cancelled
        P->>L: Delegate value alone does not settle
    end
    P->>S: Outer observer drains only the remaining bytes
```

The provider records Linux thread IDs at callback boundaries. The owned witness and fixed invocation label associate the blocking delegate with the correct local task. This fixture does not expose the executor's internal task generation. The local worker runs the sibling, cancellation observations and cleanup, while one distinct blocking worker enters and finishes the receive. CPU brackets cover only that delegate's native receive, including adjacent instrumentation. No dispatcher-wide CPU total follows from them.

## Results

| TCP payload bytes | Task cancellation acknowledged | Sibling peek copied | Delegate copied and dequeued | Delivered to awaiting task | Outer drain | Held / charged / available after terminal check |
| ---: | --- | ---: | ---: | ---: | ---: | --- |
| 2 | No | 2 | 2 | 2 | 0 | 0 / 2 / 3 |
| 7 | No | 2 | 3 | 3 | 4 | 0 / 3 / 2 |
| 2 | Yes | 2 | 2 | 0 | 0 | 3 / 0 / 2 |
| 7 | Yes | 2 | 3 | 0 | 4 | 3 / 0 / 2 |

![Audited socket payload, alias copy, delegated consume, and source delivery in the four cases](TCP-CANCELLED-OFFLOAD-01/transport.svg)

All four cases reproduced across two fresh builds and eight total native processes. The sender's TCP-acknowledged payload and both alias observations showed the same two or seven bytes after the write. TCP transport did not advance during the peek, delegate receive or final drain. The delegate consumed two or three bytes and no sender retransmission was recorded. After cancellation the TCP payload still advanced and the delegate consumed its prefix. The awaiting task delivered zero bytes, leaving the fixture's hold unsettled. The observer's later drain and the sibling's earlier peek belong to their respective fixture scopes. Neither contributes to the delegate's logical delivery charge. Identical alias counters represent one socket-scoped payload count.

The [independent audit](TCP-CANCELLED-OFFLOAD-01/audit.py) checks raw counter deltas, exact payload prefixes, FIFO residual, task delivery markers, provider credit balances and one-shot settlement. It also rejects 48 in-memory mutations of archived observations across the eight process receipts, covering alias identity, early transport, wrong worker, queue consumption during peek, wrong terminal outcome and early refund. These controls test the audit's discriminators. The native route executes its own incorrect invocation, incorrect receipt word and repeat-settlement controls. The [summary](TCP-CANCELLED-OFFLOAD-01/summary.json) reports the eight measured receive CPU brackets and their extrema in nanoseconds.

## Limits and reproduction

This experiment provides c3 evidence for one loopback connection and one local cancelled or uncancelled invocation. No delivery exceeded the observed three-byte provider buffer. The fixture imposes no TCP payload cap or validated bound for generalized authority, overshoot, contention or detection latency. TCP payload counters supply no wire, device or process-wide traffic accounting. Virtual and resident memory stay outside this experiment. Criterion c2 still requires the five-byte case through maintained quota-aware admission and settlement. Criterion c3 still requires runtime-owned identity, broader worker boundary and provider coverage. No verification gate or maintained implementation changed.

The [runner](TCP-CANCELLED-OFFLOAD-01/check.py) checks exact prepared server and source pins, verifies and publishes through ordinary Toolchain commands, freshly imports the snapshot, and binds the built ELF to that same snapshot. The verifier records `ASSUMPTIONS_RECORDED` for foreign primitives and the native artifact remains `unchecked`. The [first](TCP-CANCELLED-OFFLOAD-01/raw-37.json) and [second](TCP-CANCELLED-OFFLOAD-01/raw-91.json) receipts pin executable, source and tool identities on Linux x86-64. Use the prepared Toolchain, Boogie, Z3, .NET and Rust paths. Linux kernel 6.18.64, GCC 14.2.0, Rust 1.85.1 and CPython 3.12.14 describe the archived replays.

```sh
d=research/runtime-and-systems/RT-26/TCP-CANCELLED-OFFLOAD-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$d/check.py" --checkout "$PWD" --server "$LLMLANG_SERVER_RESEARCH" > "raw-$seed.json"
done
python3 -B "$d/audit.py" raw-37.json raw-91.json > summary.json
python3 -B "$d/chart.py" summary.json transport.svg
```
