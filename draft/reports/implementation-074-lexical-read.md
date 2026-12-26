# Linux File read in a closed caller

Base `ce234a560935ada87e40a377fa12e8d477ffb8c4`.
[Actual LLMLang source](../../tools/bootstrap/check_lexical_read.py#L9-L36) ·
[paired refusal receipt](implementation-074-lexical-read.json) ·
[conditional provider replay](implementation-074-read-caller.md).

**The pilot is refused at descriptor stability.** No public permission,
new syntax, six-byte language limit or restriction on the generic signature
is proposed. This supersedes the earlier question about permission to try
a closed caller. Generic File.read_exact remains refused separately.

## What the source establishes

The [ordinary MCP edit](../../tools/bootstrap/check_lexical_read.py) attempts
a Linux x86-64 function, interface and binding together. The only argument
is a path. Its plain result is Unit or TransferError. The
[refusal analysis](../src/server/memory_read/lexical.rs) checks an exact
statement sequence. The open failure returns zero progress before any
read. The success arm moves the selected open result into a fresh local
owner. It uses ReadOnly, OpenExisting, no truncate and no append.
[Selected open](../src/server/file_open_native.rs) constructs flags without
O_DIRECT and checks the regular-file mode before returning success.
These are facts about the selected branches, conditional on provider
correspondence. The public plain open contract supplies no stability fact.

The fresh six-byte array is initialized before taking its whole exclusive
slice. The receiver borrows the distinct local File. No other local reference
or call can escape the matched statements. The remainder of the actual
block goes through the existing typed exact-loop projector with those two
local types. It must reproduce the same suffix, progress, release and
history obligations as the standalone candidate. The staged and committed
open, reader and disposal bindings must agree with the replayed providers.
The attached result describes a source check on a failed edit. There is
no staged semantic function, emitted caller or reusable verification run.

On each applicable synchronous return the [kernel assumptions](../adr/059-linux-syscall-result-domains.md)
end the child loan. EINTR retries the identical suffix. Only reported
positive bytes advance. EOF and error preserve prior progress and the
earlier prefix under isolation. Unreported bytes can be dirty after errno.
Every returning success-arm exit leaves the owned input to one implicit
disposal. These implications use the existing conditional affine replay.
No eventual exit or guaranteed close success follows.

## Indispensable missing fact

[ADR-052](../adr/052-ownership-and-memory-model.md) requires applicability.
[ADR-060](../adr/060-stdlib-io-sync-files.md) limits exclusive access to
the File value. The ordinary entry has no evidence about other users of
the descriptor table or aliases able to change relevant status flags.
The protected number can remain unchanged even if another actor closes
the slot, rebinds that number, or changes the mode. Checking fstat once
cannot exclude a later transition. The three satisfiable abstract controls
exhibit these missing implications, without predicting actual interference.
Three unsatisfiable checks cover the local extent, retry and the conditional
stable case in that model.

The minimal missing attachment is evidence tied to this acquisition
and execution scope that the slot denotes the acquired readable object
and keeps an applicable synchronous mode through use and disposal.
It must exclude interfering agents, including shared table users and
flag-changing aliases, across metadata checks and retry gaps. A closed
execution context with checked effects could discharge it if independently
established. No such context is bound to this ordinary function. An
unchecked assertion, the kernel read axioms or a launch observation cannot
supply it. A new trusted execution premise would require separate review.
No exclusive stream position, isolated contents, durability or retry
bound is needed for the stated prefix property.

## Reproduce

Use the [focused build and test commands](implementation-074-read-caller.md#reproduction)
on this branch. After the paired run, compare the additional receipt
on the same solver and toolchain.

```sh
python3 -c 'import json,sys; print(json.dumps(json.load(open(sys.argv[1]))["lexical"],indent=2,sort_keys=True))' "$out/retry.json" | diff -u draft/reports/implementation-074-lexical-read.json -
```

Ten focused Rust tests passed. File and SQLite restored clean Git
publications. Both rejected the attempted edit and 14 altered sources
without changing the revision, verified the selected providers, refused
stale build bindings for open, reader and disposal, committed unchanged
stdlib and reproduced the refusals after restart. Both receipts matched.
The existing frame and caller summaries matched byte for byte. The 24
regular-file observations and separate interruption sequence used the
private Rust witness at O0/O3 and remain **unchecked**.
