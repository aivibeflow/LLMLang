# Link the freshly regenerated v24 package definitions

This checkpoint extends the [legacy lowerer proof](v24-legacy-lowerer.md).
It takes the 27 retained definitions whose exact current frames match the
historical evidence, exports them again with the maintained reader, and
builds and links their fresh Rust into the actual bound v24 compiler.
The bound entry remains d96ac9d1c2a6cf8c525d8747241dd1a0ac84ea2a63bccd6877d026688a5ab0bb.

Run in the harness checkout with the output of the legacy lowerer proof in
PREVIOUS, the earlier compiled rewriter executables in REWRITERS, and the
pinned O0 and O3 stdio archives in CAPTURES. The runner verifies the exact
legacy proof receipt and the hashes of the captured inputs. READER, RUSTC
and LINKER are the same pinned executables used in the earlier proofs.
OUTPUT must be a fresh directory.

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools python3 -m bootstrap.v24_link_closure \
      --previous "$PREVIOUS" --rewriters "$REWRITERS" --captures "$CAPTURES" \
      --reader "$READER" --rustc "$RUSTC" --linker "$LINKER" --output "$OUTPUT"

The scanner uses the exact implementation and signature as its selector.
The harness checks selected fields, supplied contracts and full frame
hashes before giving the scanner canonical bodies. It derives Rust linkage
headers from the pinned substrate ABI. The generated scanner reads each
body and emits the complete replacement definition. For the bounded
capacity and offset functions it preserves the existing fallible Rust
return type, wrapping the authored scalar result in success. Offset checks
its bounds before arithmetic. The separately named field scanner becomes
an alias for the same newly regenerated definition.

The output receipt records the exact frame, source pins, new emitted Rust,
removed Rust and linked symbol for every replacement, as well as the
executable identities for both runs. The four previous regenerated
definitions are preserved byte for byte. The runner removes each of the
27 new definitions and each of the four previous definitions individually
and requires a missing-symbol diagnostic at both O0 and O3. It verifies
complete emitted Rust parity across optimization levels and matches
stdout, stderr and exit status on the 27 pinned process cases, including 22
semantic frames. The reader rejects a wrong signature pin and the scanner
rejects an unknown implementation selector. The omission controls check
required names at compile time. The process cases cover reachable behavior
on the pinned inputs.

Of the 32 package definitions in the baseline compiler translation, 31 now
come from this proof or the four preceding regenerations. The remaining
125,128-byte full lowerer
820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1
retains its byte-identical Stage 0 definition. The 91,675-byte historical
lowerer belongs to the 27 fresh replacements and has a distinct identity.
Dependency/runtime inputs and the prior artifact prerequisites still
apply. The 41-case example route is outside this v24 checkpoint. The
checkpoint does not complete the cold bootstrap or Stage 2.

## Recorded run

Both builds passed all 27 process cases and all 62 omission checks.
The 15 shared bootstrap controls passed.

- Complete assembled Rust SHA-256 db5bc01a290f46ada12a6ec983aa0d3876d381919e4a1d2f002f7273af58429c
- O0 compiler ELF SHA-256 67e7dc25ba4a5d1f1b1fcf4742ef35655a3733a659a1ce40eb24714d0a8edabb
- O0 producer ELF SHA-256 feea01c03506de03390e71a3d81f1b085023ccfd3085acdbb19588294cc9ab5f
- O3 compiler ELF SHA-256 f649020f5befa30e6a029b03170aba9a511a8034f6b1ebc165654561c82c31fe
- O3 producer ELF SHA-256 c7417e144d0db494ff70f95cc15ef8286a4839fe8e1bfb7216f5e6831eb290c2
- Local run receipt SHA-256 cc8c24febc4441c91a3ac149574c2312922dcc39689fe44dee09099cdff138d7

Each linked symbol is the implementation ID below prefixed with
the v24 ABI prefix llmlang_source_. The exact implementation, contract
and signature are covered by the recorded frame digest.

| Implementation | Current frame SHA-256 | Emitted Rust SHA-256 |
| --- | --- | --- |
| 085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6 | ba66dc3ec2605014451643410c9627df57360122d0b623d78db9bc5bb91e4508 | 7556246546de0471c0894dfff3c91a3b05287a6e6805b56d5777b561ed319789 |
| 3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5 | 2b91913e34db47851572538fccee64b4467de2863d508aa329ad059ff95469b8 | 3c1d27969db490ed9a0d6cf56bd2691ca12e29b1e333212290fa6d70bb1e89cf |
| 40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139 | 995641483077649583c6addfecb8d40dcd10a2de14741960929d4fb81be67c5a | 82f221e52d03ff74ffd625039f51e3c1f63ef5795863049d537f7bd8ea252568 |
| 407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690 | c606ff3ebcd081bd29c430fa4459c85a05a7fae3efabbc5c945a50548d9e95b5 | e4fba9063f1e385c397d04baeadefe8aa3dc69147be84f98a259ffe0a3a426cc |
| 460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db | c5a6a3cd13aa37837b9f7f70594a7ac86cb7973f34198024835923b185140197 | 1976edcbf047f0d30444db0532abfe38482cde801952d55ed4884e4146a5f856 |
| 5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90 | 48d470d573332cdcfc2fffc242c892022f6d35b57d72505d6201f24d0a2d0ef4 | d053fc6190db48c5d674d259b21cb8056368a6dd36bbd87c1e84d75d1882f177 |
| 55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45 | d9d699320a695915700d190b0d24e92dd13cd83a08c9795355600a08b94e9eb4 | df9717de781914cb33ee9c4b6edbcd3a13748ed817077cd667af5f5f1aa86f5e |
| 5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274 | 31515b1f0549b9f9b39de5f35a0cfd64251cb0df2459b54e6e1cd996eb5b8b2d | 42d057dc497a6d0da5e901bce12b7868d53648eac359a78b6eb1581015f4a47c |
| 5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f | 3a0dbf69b8355158f834ede0b3789840c7bb87d7164622cd3bde7a3a18df0380 | 1cff9deb4423b5349cff9c7356aa23347b650e1b6c1cad106063c64c1cee4618 |
| 64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0 | e2d5528f6928daaacfc8cf517a1fe04f171d8cca72c5b0411e1f1605877554e7 | 1b6c14aab298328f3e586a74df20fa715263896bee7af61d01ed35705c45c9c2 |
| 71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0 | f5d53c9541c2c63a567bbe39e40d7c23fdd9a972209c99979c21adaa9cbb26a9 | e4ad31a392ffdf1d87135e4b431e54414beed64279b21073f8978a48d8bfbb66 |
| 747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868 | 9bd1ae5a2e241ff5dbe3886725a810fd3b6063eb837c9c3c1ca4cd78dbd6634e | f906073fac6f3927d74cb325df3fd8cde35ae80eb02c2940c018f6ff15b17ce2 |
| 80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465 | a072ffa96d5b31b2bc608ed7f9cb4843d770688ce5c1142310e5241db15e71bc | 8237d5c7a2454a5ce4cdbbe968692290eec1f7a28d46fae6ffc7a55cee619de8 |
| 8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4 | b699c2f058db1d058fc9cbf02c6ca8ba391023df9aab86c1922e81c3526a5fa7 | 9a48936214a6af0ba3e1876536fcdf54c1533d24d77320b84cab126615f8621c |
| 8c5b6bfe701a47abbd951de209b61b23dcd9de829aed91eaf9b18c5a3cef137b | 75344e0ff47969eaa2aba49ad2fd2223e338b2b8175918879f9783a6ce3f47ad | 4cd4bc39849186e84fb2382112e5d62eea028ad1f74cabcd18a3daf9f73ba4ee |
| 8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4 | a95b861d5a8a44e69ae460c9c32c5b7c0d0a63e21e70d6873f6a0d561f91d383 | 20960dbf66ade36df41a7911afa1c1edd5024801487343edbe82bfe02d0cbc60 |
| a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9 | dfed1959b3a89cb42aea5c15acd36c4a23edc73f66d09c6f4b46d49fbbb7ac7b | 3f507f7bd20fabc7fe1613a78376a983a38befc93347e561f8b1a0e5b8d6aa0b |
| abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338 | 3fce029134da535dd036dece17151e2b0237bd73edee487c3ced2f80a0a7e384 | 63ebc6acb5a1a7b2dc3e57f53cff977591a32c15e66329e7ce9c2f6d128c3b69 |
| b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06 | 5cde5c90045aa658c3d3ba26f51ff9aa248a824c2f4df2b7ae02f82d9c1055fc | 4638e0472380f4e541a9065e46f95a39e8a42106efb9cf3e3ac43919f9607f7c |
| bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3 | 758002c3588815081d3fd1039978b1b734d4a26ad9d24020dc2e96017bcf0b2b | 7a3936f97ad0dab756c0433ab687cff90a047293ef9bc0be651d0d2f6cdbd0c6 |
| bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238 | a888813cc0dec9ab73940e1ffaa3ea9525ea73e1c52bddd1bd784b17e7adb59e | c7d706555b95cdc0e9256fcb557b7a52dceedc97c6472d612d079d870ad73b21 |
| c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c | 8f6f5bf687c296d119a6e9b93097b24aef6e3dc484a18c2723f038bc33bde1df | 9600c430da84f1fb6d0aeb65d0109d288a11e83c593d5f80963cb4bafb7b1587 |
| cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1 | d08288b32fbfe1f364d88ae8eafaf926c549c89b2fea7fcc8cf353cb814e28c7 | 072b9a3f689632603a58d49f01570ab5e53e7d20b1b036cd79766116f3c00684 |
| d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26 | 25eaa344fe25e1cad25915f8d9a337874786fe59ab26741de15af6900637c475 | f161c0517e36fd050254080686806ead2e29213fa648cab53a4dd52f9ddd4f52 |
| d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc | 5987edafe42b1a0dce0c024c823f0976561c4068546bf57482aaa149e0f233f5 | 17dbf87fd526896b58a0beb8c4c4672d1747e8d9b7add5db29d8ee702486b7e8 |
| dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9 | 2fe35e8d77182c5b0b31bf60e499a1ed6a96fcc4798468299c6997023250d6d5 | 7a4110743ab3d6def5678ea6bcc6fad4f3450019909a61c40ebc936dd6e5db22 |
| e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de | 11646b3b902bce4a16f89c60ca4776e21df65ccc127347dccbc56ed2439de0f1 | 52a964d6725bb4432f38f37ec3d84fccd82839f243bc061342a867dceeba8db2 |
