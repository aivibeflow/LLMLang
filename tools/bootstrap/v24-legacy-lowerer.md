# Bound v24 legacy lowerer regeneration

The [v24 proof runner](v24_entry_rewrite.py) uses the same command and pinned
inputs as the [entry-and-checkers proof](v24-entry-rewrite.md). It now reads
the exact selected legacy lowerer implementation
b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af from the
maintained reader. Its 9,418-byte frame has SHA-256
07013e09dfcad0722d37ff90845ca8c9102751336a022c742a6ab31f37350129.
The authored scanner recognizes the lowerer's signature and copies line
comments verbatim. That keeps the apostrophe in the canonical guard comment
from opening a character literal. The scanner emits 9,175 Rust bytes with
SHA-256 c30b84d3ec4e5fcd1c2b97b4adf09d047e8b8681e8c1b21c4acfb8664ffd9a14.
The harness removes the hashed Stage 0 lowerer span and links those emitted
bytes. The legacy guard case invokes the lowerer through the existing
regenerated checker. Omitting the definition makes rustc report E0425 at
both optimization levels.

All 27 raw outcomes, including 22 semantic frames, match both pinned oracles
and the previous proof. O0 and O3 produce identical assembled Rust. The
previous entry and checker Rust hashes match, and all eight omission
controls and 15 shared conformance tests pass.

## Remaining package definitions

The historical join requires equality of the implementation, contract,
signature and full selected-frame hash. Its evidence comes from the pinned
live receipt used by the harness. For source-projector outputs the join
checks exact invocation pins, frame and stdout for both generations and
optimization levels. For launcher projections it checks the output ELF
provenance and the pass-one output linked into pass two. The generated
receipt records the historical Rust hash and executable identity for each
pass. The historical paths emit their own Rust interfaces and may rely on
different admission and linkage conventions. Each of these definitions
still uses its Stage 0 version in the current v24 translation. The linked
field scanner additionally has a generated alias used by the full checker.

Twenty definitions have exact source-projector evidence. Seven have exact
launcher-projection evidence. The sole retained definition with no matching
historical row is 820eee7c… (125,128 bytes). Historical bf5eb11b… (91,675
bytes) is a different implementation and appears in the table in its own
right. The current bound d96ac9d1… entry and historical b1deebc6… entry
also have distinct identities.

| Retained implementation | Frame bytes | Historical route and role |
| --- | ---: | --- |
| 085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6 | 2,970 | source projector / project_read |
| 3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5 | 5,427 | source projector / row_projector |
| 40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139 | 428 | launcher projection / offset |
| 407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690 | 4,616 | source projector / parse_caller |
| 460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db | 8,949 | source projector / validator_emitter |
| 5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90 | 379 | launcher projection / capacity |
| 55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45 | 2,985 | launcher projection / launch |
| 5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274 | 1,276 | launcher projection / span |
| 5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f | 1,120 | source projector / token |
| 64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0 | 3,567 | source projector / project_call |
| 71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0 | 1,247 | source projector / link_helper |
| 747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868 | 820 | source projector / name_source |
| 80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465 | 714 | source projector / quoted |
| 820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1 | 125,128 | Needs authored support |
| 8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4 | 989 | source projector / operator |
| 8c5b6bfe701a47abbd951de209b61b23dcd9de829aed91eaf9b18c5a3cef137b | 9,615 | source projector / active-checker |
| 8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4 | 6,763 | launcher projection / validate |
| a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9 | 1,899 | source projector / parse_helper |
| abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338 | 14,292 | source projector / emitter_projector |
| b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06 | 5,543 | source projector / frame_emitter |
| bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3 | 11,794 | launcher projection / emit |
| bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238 | 91,675 | source projector / active-lowerer |
| c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c | 490 | launcher projection / read |
| cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1 | 1,453 | source projector / read_i32 |
| d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26 | 5,928 | source projector / launch_projector |
| d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc | 702 | source projector / field_end |
| dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9 | 2,870 | source projector / parse_guard |
| e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de | 5,574 | source projector / project_offset |

The 41-case package suite follows its existing historical route. This
checkpoint reruns the 27-case v24 proof and does not qualify the suite
against the v24 package or complete Stage 2.

## Recorded artifacts

- Assembled Rust SHA-256 acdb52b7294ae5730b4ba7eec97fd9470520ad77fcc352c7523dc9562981035e
- O0 ELF SHA-256 0caaaa2d212b83b15195ed16b760f2a36a58f048a9cfddc2c7fa039b565739fd
- O3 ELF SHA-256 18732347df519e7329bd6bdeebf0aced776f7722494c0d964678090b9a1edab6
- Local run receipt SHA-256 e7124cfa15fd528741c8e33ebceefc78837acb4f9f54869c6cc2d407781a557d
