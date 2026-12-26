# Conditional Linux descriptor ownership for 0006 and 0008

Base `80ce7f5d2ca93ac5b74f13e4f046541b469af593`. The owner accepted
[D alone](../adr/065-affine-resource-contracts.md) against the review at
`fd0f47ac90991fc339db5b570c57fe9698af79f7`. The [paired replay](implementation-074-application-ownership.json)
records ordinary MCP refusals and **private scalar** proofs. Neither
application is admitted. No wrapper, native execution, kernel success,
foreign output or publication has been verified by this replay.

## Conditional checks

Only after matching the complete application block, the server attaches
a separate diagnostic bound to the source hash. The [checker](../src/server/native_resource/affine/application_descriptor.rs)
takes abstract successful acquisitions or failures and exclusive table
slots as premises. A fresh checker domain represents one table. Its
branch-shared allocator distinguishes successive acquisitions of a
slot. Slot numbers stand for distinct locations, including zero for
the pipe reader. The socket example uses representatives 3–5 and
assumes separate stdout. Neither exclusivity nor reservation follows
from an integer, raw result or memory contents.

| Frame | Prefixes grouped by number of owners due for cleanup | Conditional paths |
| --- | --- | ---: |
| 0006 | one empty and five with two owners | 21 |
| 0008 | one empty, four with one, two with two and five with three | 57 |

Each prefix expands all subsets of returned close errors. The model
records failures, consumes each returned close once and continues
with the remaining owners. The counts group equivalent ownership
states. Data mismatches and stdout outcomes add no new owner state.
A single transfer step must preserve the role on success and error
before a repeated iteration can use it. Neither iteration counts nor
progress are inferred. Unknown close disposition blocks reuse and a
clean exit even after peer cleanup. Failed issuance carries no output,
and uncertain or malformed acquisition cannot justify a returning
success arm.

The Rust controls cover generation reuse, cross-table aliasing,
invalid and colliding slots, endpoint order, wrong or overlapping
loans, move, protocol failure, double close, quarantine and divergent
or incomplete cleanup. The MCP replay requires refusal of eight
additional operand, flag, guard and cleanup edits alongside the 18
existing frame mutations per store. The pure comparison checks cover
pair shape, matching table/slot/generation and close classification.
Nine altered bodies must produce proof errors per store. Independent
no-export refusals do not establish these errors. These scalar predicates
cannot issue or consume a capability.

## Still required

All twelve [individual correspondences](../adr/proposal-059-linux-application-roles.md)
remain pending. Pipe needs pipe2 and poll, including actual two-slot
output authority and poll memory. Loopback needs socket, bind, listen,
getsockname, connect and accept, checked address and length loans,
protocol facts and peer isolation. Both need protected owner storage
and independently verified issuer bindings. M still gates foreign
memory, including transfer buffers. P still gates the 0007 process
continuations with fork, execve, exit and wait4. D grants no dup/dup3
replacement, automatic cleanup, durability or liveness.

## Reproduction

Use the pinned toolchain and a fresh scratch directory.

```sh
CARGO_PROFILE_TEST_DEBUG=0 cargo test -j2 --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- native_resource::affine:: application_frames::
CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=256 CARGO_PROFILE_RELEASE_INCREMENTAL=true cargo build -j2 --locked --release --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -Bu tools/bootstrap/check_application_ownership.py draft/build/server/target/release/llmlang-server /tmp/ownership-d
cmp /tmp/ownership-d/ownership.json draft/reports/implementation-074-application-ownership.json
```

The final server built from the code in
`10cc85af15cb0a64f00b1d2347ce80af6e8b8f04` had SHA-256
`6564ecdb60eeb8f7d48b6f0e0f0720e459921df673a138ab586cd8dcea3c3804`.
All 43 focused Rust tests passed, including eight descriptor tests.
File and SQLite produced identical evidence, matching the preliminary
paired run byte for byte. Each store verified six checks across three
private functions and rejected nine altered proofs and 26 source edits.
The evidence SHA-256 is
`a9bf7785c96083e3244db9459164c5e655cb4db23ec1afcef2b4c2a3db6cb658`.
