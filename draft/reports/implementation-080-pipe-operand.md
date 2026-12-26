# Private scoped ABI lowering for 0006

Base `7aa7686f2ef5b090e3d54e300beaece552a949cd`. The two closed internal
[operand roles](../src/server/changes/application_abi/whole.rs) use the
existing exclusive nominal borrow at slot zero. No new public syntax,
address value, generalized scalar cast or publishable wrapper is enabled.

The server resolves the current builtin through the existing selected
dependency check, including interface, required contract, signature,
implementation, target, binding and provider inputs. It checks exact
syscalls-local declaration pins, registered types, unique host layouts,
geometry and source grammar. The canonical query contains the typed
signature, primitive edge, registers, role, memory frame, scalar adaptations
and guards. Lowering decodes the operand and compares it with the freshly
derived operand before generating the private Rust tail.

| Role | Write bytes | Query SHA-256 |
| --- | --- | --- |
| PipeSlots | [0,8) | `f71b2c929ab34ab03a53ebd8d932660c51f51e5ea523b88c6a296134ee347480` |
| PollFd | [6,8) | `c8a9ca2ac47f90bcb8ef36fa34d589131dfb1264c6e5f08e455a74fc9b70c618` |

Run `python -B tools/bootstrap/check_pipe_pod.py SERVER FRESH_DIRECTORY`
and `python -B tools/bootstrap/check_pipe_root.py SERVER OTHER_FRESH_DIRECTORY`
with the unified-conformance server. File and SQLite independently check
the [storage control](implementation-080-pipe-pod.md), stage the exact
syscalls records, refuse public binding attempts and compare private results.
The scoped candidate uses a plain contract and a single put_function.
Missing registrations, shared, different nominal type, wrong number,
field, cast, repeated and swapped operands yield no scoped lowering.
Both stores replayed the two exact queries after daemon restart and
excluded target, role and explicit restart substitutions.

The mock compiles the two emitted tails with stand-in C-layout records
and a replacement for the resolved primitive symbol. Eleven calls per
store check all seven words, unchanged signed returns, partial output
on error, both timeouts and nonzero hangup revents. Five invalid scalar
or frame requests per store fail before primitive entry. No kernel call
is executed by the mock. Native observations remain unchecked. The
separate root replay is byte-identical to the base, including the raw
primitive register and clobber checks and the private exclusion of 219.

**Remaining boundary.** This is a private checked projection on the
existing authoring refusal path. It provides no durable SPG wrapper,
caller proof or verified native executable. The exclusive reference is
used only for the synchronous call and the emitted code stores no address.
The Linux memory and dispatch facts remain conditional assumptions.
An admitted caller still has to prove initialized exclusive origin and
lifetime through final return, live reader applicability, discard on
error, D acquisition and consuming cleanup, and process-wide exclusion
of subsequent explicit restart access. The private root uses the earlier
array comparison. It does not link these two record candidates into a
deployed process. No proof or ownership can be inferred from the mock.
