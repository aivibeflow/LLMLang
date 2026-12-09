# Bound v24 entry and checker regeneration

This records the entry-and-checkers checkpoint. See the [legacy lowerer
follow-up](v24-legacy-lowerer.md) for the current runner and closure inventory.

This checkpoint builds a hybrid from the actual bound compiler at
37f892bddf5784d157f67dae25dbc2eda120424a, package
47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37.
It builds on [the previous own-package proof](v24-own-package.md), including
the regenerated legacy checker and its linked field scanner.

Run from the harness checkout with Python 3.12 or newer and the captured inputs
from the previous own-package proof and live two-pass run. CHECKOUT is a Git
checkout containing the pinned package and test revision. PRIOR is the output
of the previous own-package proof. CAPTURES contains its pinned O0/O3 stdio
archives. LIVE_RECEIPT identifies the authenticated rewriter and archive
inputs. Set READER, RUSTC, and LINKER to the pinned absolute executables. OUTPUT
must be a fresh directory.

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools python3 -m bootstrap.v24_entry_rewrite \
      --checkout "$CHECKOUT" --prior "$PRIOR" --captures "$CAPTURES" \
      --live-receipt "$LIVE_RECEIPT" --reader "$READER" --rustc "$RUSTC" \
      --linker "$LINKER" --output "$OUTPUT"

The runner seals the exact package and dependency files against the Git tree.
The maintained reader supplies the canonical selected fields. The prior
measured LLMLang rewriter translates an extension of its authenticated
184ee038… source. The extension adds two signature headers and the specific
operand substitutions required by the admitted bodies, with the exact call
contracts verified. Its generated scanner translates those original bodies,
and the harness links its emitted Rust in place of the hashed seed spans.
The host assembles the translation and supplies the byte-buffer ABI.

| Implementation | Selected frame bytes | Origin in hybrid |
| --- | ---: | --- |
| d96ac9d1c2a6cf8c525d8747241dd1a0ac84ea2a63bccd6877d026688a5ab0bb | 4,625 | Generated entry |
| 6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3 | 4,300 | Generated full checker |
| 557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0 | 2,272 | Prior generated legacy checker |
| b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af | 9,418 | Retained Stage 0 legacy lowerer |
| 820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1 | 125,128 | Retained Stage 0 full lowerer |

The two lowerers retain their original definitions in the pinned Stage 0
translation. The full lowerer still needs its signature and input size
admitted by an authored producer. Other v24 compiler definitions remain in
the same substrate. The generated receipt inventories all package definitions
with exact IDs, selected frame sizes and hashes, and origin. The separately
linked field scanner used by the regenerated checkers retains its prior
provenance. The pinned stdio archive and the byte-buffer adapter are host
inputs.

A passing receipt requires identical regenerated scanner and assembled
compiler Rust across O0 and O3, independently linked O0 and O3 binaries, and
identical raw stdout, stderr and exit status across both hybrid binaries and
both seed oracles. It runs the 22 upstream semantic frame cases, legacy guard
and full rewriter emission, truncated-frame rejections for both routes, and a
wrong selected implementation. Removing each of the three regenerated
definitions must cause the expected unresolved-symbol compiler error at both
optimization levels. The scanner also rejects an unsupported signature.
The proof depends on the captured prior rewriter and the retained seed
substrate. Full own-package regeneration and Stage 2 remain pending.

## Recorded run

The O0 and O3 binaries matched the seed oracles on all 27 raw process
cases. Six omission builds failed for the expected symbols. The 15
shared bootstrap controls also passed.

- Complete assembled Rust SHA-256 927c154750f3cad567a73a1dc453abde0c59668be7647c9a81493bfde9aa8fbd
- O0 ELF SHA-256 65db4709037ea70b35b0cc9636032e253a9707b771cbf87c70befdcbbea67ede
- O3 ELF SHA-256 3aac03a46128f7cc5eb3cc507e9c5f9a2f2ba58b374fc498137a12c9ab7363d1
- Local run receipt SHA-256 e1c2d828d6422d75f158159c91f570457975bd9b257eeced8cc2482803e69b58

The following 29 v24 definitions enter the hybrid translation through
Stage 0 Rust c17c045497153c94a63bd86e3123687d35a43034f676a11b161b80303058cb93.
Frame sizes below come from the authenticated Git debug rows encoded as the
eight selected fields. The runner verifies that encoding against the six
maintained-reader outputs for the bound entry, helpers, and guard.

| Retained implementation | Selected frame bytes |
| --- | ---: |
| 085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6 | 2,970 |
| 3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5 | 5,427 |
| 40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139 | 428 |
| 407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690 | 4,616 |
| 460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db | 8,949 |
| 5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90 | 379 |
| 55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45 | 2,985 |
| 5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274 | 1,276 |
| 5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f | 1,120 |
| 64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0 | 3,567 |
| 71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0 | 1,247 |
| 747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868 | 820 |
| 80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465 | 714 |
| 820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1 | 125,128 |
| 8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4 | 989 |
| 8c5b6bfe701a47abbd951de209b61b23dcd9de829aed91eaf9b18c5a3cef137b | 9,615 |
| 8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4 | 6,763 |
| a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9 | 1,899 |
| abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338 | 14,292 |
| b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06 | 5,543 |
| b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af | 9,418 |
| bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3 | 11,794 |
| bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238 | 91,675 |
| c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c | 490 |
| cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1 | 1,453 |
| d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26 | 5,928 |
| d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc | 702 |
| dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9 | 2,870 |
| e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de | 5,574 |
