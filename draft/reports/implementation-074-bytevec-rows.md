# Selected byte-output callers

See the [bound derivations and API options](implementation-074-bytevec-decisions.md).
These are review bounds for the pinned bodies. No API changes are selected.

## Selected stdlib providers

- `to_vec` at `2586a4057dfe353139650e34f95ac01cb28ed18d4efc279fd853a9e82444f628`
- `extend_from_slice` at `9293088e7264fc9ac352b2c2a434e5e315c3ec8c8baec69b9550939b5456e6fc`
- `push_value` at `eb4f54d3cf9b690ded8d7dd3fb711368d07a0ef2411b1ab89174a8e15497d159`
- `append_bytes` at `c9272f7797e3d75f84560efffdd7dec6bfcd8e4295d5076bd1cf6a5bb0cfb18a`

## bootstrap_rust_compiller

Version `316b7414f7158e8aa24baf338015e2122d25689f54409987a2faf3f59c1a6e8d`

| Function | Option | Byte bound | Direct callers | Other upstream callers |
| --- | --- | --- | --- | --- |
| `authenticated_source` | rewrite | `272 + 2n` | — | — |
| `command_dispatch` | forward | `392 + 5n` | `main` | — |
| `command_full` | forward | `392 + 5n` | `command_dispatch` | `main` |
| `command_leaf` | rewrite | `392 + 5n` | `command_full` | `command_dispatch`, `main` |
| `command_multi` | rewrite | `323 + 5n` | `command_dispatch` | `main` |
| `emit_join` | fixed | `949` | `row_projector` | `main` |
| `emit_offset` | fixed | `79` | `row_projector` | `main` |
| `emit_read` | fixed | `24` | `row_projector` | `main` |
| `emit_validator` | fixed | `5385` | `row_projector` | `main` |
| `guard_dispatch` | forward | `163 + 2n` | `main` | — |
| `guard_rewrite` | rewrite | `163 + 2n` | `guard_dispatch` | `main` |
| `project_call` | fixed | `53` | `main` | — |
| `rewrite_launcher` | rewrite | `201 + 5n` | `row_projector` | `main` |
| `rewrite_prefix` | concat | `11 + implementation + contract + max(0, source - 13)` | `main` | — |
| `rewrite_renderer` | rewrite | `129 + 1n` | `row_projector` | `main` |
| `row_projector` | forward | `max(5385, 201 + 5n)` | `main` | — |

### Exact rows

Hashes below identify the implementation, semantic body and regenerated named text, in order.

- `authenticated_source(input: ByteSlice, links: ByteSlice) -> ByteVec`
  - `9e3bda55b8cc4ad06520defef84599816c1bcd51b3622fa97458c59a9a5d57b8`
  - `950250e6e50f9b3d74d5bbfd01770cb85dba89a0d529b87d77c385177dab6098`
  - `ffe3111ee8c4b6514922f76658e110b5be2f6a3ec5161a333fc01fc06df70e98`
  - Local calls —
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `command_dispatch(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice, full: Bool) -> ByteVec`
  - `7310bf498ca3c3220e4cfceb4887d46d3cb95d862882ee43ba807fbe04a3de80`
  - `394f01447b89b4c3dba705573a6b1baf221f9925992696c1b2e61eed0d7c1899`
  - `eb36a5ad34ad334caef8dc5a48cb7f3b4bc86358f35194ea17b9c1e883b3c8c8`
  - Local calls `command_full`, `command_multi`, `field_end`
  - Package calls `stdlib.to_vec`
- `command_full(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec`
  - `d01660d614b66ac5fbd6a93ae1e8f09f77b27495760d9441e40c34a1168f625d`
  - `6261fd5e3e640b991ff2bd9353b6a6f2e8bab2b3fe54f9a74a03b6253a5b0cbb`
  - `4ea5b6f87af9b6ca65723c6a51bf01e9019d17177bde24bf8bc1489be3aae684`
  - Local calls `command_leaf`, `field_end`
  - Package calls `stdlib.to_vec`
- `command_leaf(input: ByteSlice) -> ByteVec`
  - `0ea0704368fa71580dd3fe5792d62f094b1b0342776f96fa4ff1725bbacdf2d8`
  - `d0f5c271e3345ae80d7a7ea0e9a3df041d7628dc896fe5a7186dc6ce96146f88`
  - `66fd44e60a4f3f3b396f9188079fa284cf499b71fd46f9015d9895931cc1438d`
  - Local calls —
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `command_multi(input: ByteSlice, source_signature: ByteSlice, implementation: ByteSlice, signature: ByteSlice, links: ByteSlice, full: Bool) -> ByteVec`
  - `583fb6b62bdb2a08f414b8dcc8e7a397ace6eddd5ac0d4e8ed1e259382e8ef12`
  - `b4bc569ff955533c230a5ec5ac3e850af558e10fd375e400579bc90f7d264602`
  - `89bb25a31ace367b5949b3ee18b5dde2de91a48414889c3e396fd43ed03f8a9e`
  - Local calls —
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `emit_join(input: ByteSlice, links: ByteSlice) -> ByteVec`
  - `c9ec9c114f15bd126f6f3c26505c4fe2a40e74d66cd80076d24849786930e0cd`
  - `a2bcbb51647b1b99cc25a956151a9708851b23cf4afcc816a203411cbe58aac4`
  - `aaa8dd9efbf8b4ad0993ce17af29ea86f02bf77c8710d6bbed3a0af3f5b55ed0`
  - Local calls `quoted_pin`, `scan`
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `emit_offset(input: ByteSlice) -> ByteVec`
  - `b8d905f95054bcf29a792d9da102d58adc68d169420cb6652079ab3569d4e40b`
  - `8a45544dce49d224e05919c14c77b4923aeb18bb4d195f724b9959dff458fc1c`
  - `1c3188c49e079ae4f235915df1add139549fe9d5c1371d5f4fc2b64b58a1dff5`
  - Local calls `read_decimal`, `scan`
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `emit_read(input: ByteSlice) -> ByteVec`
  - `d370426b1d98930bc2d4e84bb99aae5c367c7298674741f313bd4cf1e2a70a49`
  - `f7f211ad9325dbeec8c4f958fba70a95bb6a92c5660dd859c8e3aa9788839958`
  - `5f1eb2bdedc6c2da22e3eb96a5d513abd09ac7a9fa9ce186c43962576df0641c`
  - Local calls `read_decimal`, `scan`
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `emit_validator(input: ByteSlice, links: ByteSlice) -> ByteVec`
  - `e28257f3eeada1617ddee15adef2759b5f7ae3a7e3cfa300d44d895094132099`
  - `35575b7d13060c45c37319775e0b460aa67c45366bc68d8caa2781a63b2c63eb`
  - `6f29349a11afad8c55d95d31792054ebffffb89b7161634e8fe12eca86720037`
  - Local calls `quoted_pin`, `scan`
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `guard_dispatch(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec`
  - `eea2a76ee385419bdaee9b5cf323bb28d4f7f1905cf3308d14e5c98b5d0f982e`
  - `ca936fac384dc0f434a24765d6797fe6b0af43408185b30d309c52a781cb2ec9`
  - `15a1acaf611621ebeb12a73311a3d2f8bce1da51c87a58e9c0a1cb015bf01961`
  - Local calls `field_end`, `guard_rewrite`
  - Package calls `stdlib.to_vec`
- `guard_rewrite(input: ByteSlice, source_signature: ByteSlice, implementation: ByteSlice, signature: ByteSlice, links: ByteSlice) -> ByteVec`
  - `ec0d99834857565424b66d5e641c61fb7f6d14d00c758c70b409defbee524aba`
  - `f1dd40b3691732716438c80882cbcadcd31201aa099c13fed0b3a9723925d770`
  - `6d8d1fbd4fdff29f46c357ccd544d81c1598c901f36400af8d331920ad1fc7d2`
  - Local calls —
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `project_call(input: ByteSlice) -> ByteVec`
  - `463cd47a290b3f657aa697aee265e5895444e0c08e374afdc8bf074c36e9843f`
  - `6d07c18378103721e6e3f385b3ce8fa3a2184549e3a07f0d9a6a631dcf07dee9`
  - `50f842cf52202e2e3cf794796e6a095914820e2ac11a20ad18b1c204559fc4be`
  - Local calls `binary`, `call_operands`, `field_end`
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `rewrite_launcher(input: ByteSlice) -> ByteVec`
  - `6a552ca6326529ed858430b7839e7cf0db2989ddd57dfc3e4a2848538a390221`
  - `051c83ff0b7cf6849cc1616e9556f93b6075394cf417c3e3e87a22ad62a25c06`
  - `5c0c3f5b5bf50a3adf5cf16766b5dcb83abe34fe26b128d07cdcdd3f00600dd8`
  - Local calls —
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `rewrite_prefix(source: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec`
  - `53603c8b3b5586b354dfd49bed9b9080e03f4d3daff7bbdaa3c42390abaf8a1d`
  - `874765e44454c4511e4cc4dfcc4caf51add974e4ff66a35830c25eec2bfa7f34`
  - `4886735cb3b7372c6ba80d63142376b9cdf98b1ab4d568a4c882cbfd3938a5e9`
  - Local calls —
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `rewrite_renderer(input: ByteSlice) -> ByteVec`
  - `2e0a55ca3459297643da6f10f0829492e1579b436d9077e7a55ec340cb261efc`
  - `6daffe5a02127b4e6ce2c69b9e39f05911d975e64cf2938357f583957a91dc55`
  - `0a1fe751b8cbb0df84606c4855e3ff8678006b0774cb5608aa440d30861e03ca`
  - Local calls —
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `row_projector(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, source_mode: U8, links: ByteSlice) -> ByteVec`
  - `5d727dccac8afe3e18d159ba970215031d362f477dc8fa7a0e15b31b2eecec50`
  - `f777aa7ccb05557a92eca5e2a3dba14b8f416a8ea244c96cf158c7a404e118aa`
  - `3b72cf618794cd6e138b403f1b461197ac1708e40602161f52c01e9d7d6ce09e`
  - Local calls `emit_join`, `emit_offset`, `emit_read`, `emit_validator`, `field_end`, `operand_guard`, `rewrite_launcher`, `rewrite_renderer`
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`

## bootstrap_spg_framing

Version `f405fb9312b8637d040472a7d3029a339282185fac11d32959e3cc652bca1f0a`

| Function | Option | Byte bound | Direct callers | Other upstream callers |
| --- | --- | --- | --- | --- |
| `helper_0fbb` | prefix | `p + 94 + 51 × min(n,32768)` | `helper_6ec7` | `command`, `helper_511e`, `helper_8004`, `helper_9702`, `helper_df1b`, `helper_e2c7`, `helper_f3e6`, `helper_f899`, `main` |
| `helper_2746` | concat | `44 + key + content` | `command`, `helper_7836` | `helper_b8c5`, `main` |
| `helper_3043` | scratch | `64` | `helper_dcba`, `helper_fec6` | `command`, `main` |
| `helper_445c` | fixed | `84` | `helper_dcba`, `helper_fec6` | `command`, `main` |
| `helper_4c2f` | prefix | `p + 20` | `helper_0fbb`, `helper_511e`, `helper_6ec7`, `helper_8004`, `helper_877d`, `helper_9702`, `helper_a81e`, `helper_c9fc`, `helper_e2c7`, `helper_f3e6`, `helper_f899` | `command`, `helper_df1b`, `main` |
| `helper_4e81` | fixed | `54 + 16 × (30 + 2048)` | `helper_b287` | `command`, `main` |
| `helper_511e` | prefix | `p + 1140 + 208 × min(n,32768)` | `helper_9702` | `command`, `helper_8004`, `helper_df1b`, `helper_f3e6`, `helper_f899`, `main` |
| `helper_5afd` | measure | `count × (4 + min(n, 4294967295))` | `command` | `main` |
| `helper_6ec7` | prefix | `p + 412 + 52 × min(n,32768)` | `helper_9702`, `helper_e2c7` | `command`, `helper_511e`, `helper_8004`, `helper_df1b`, `helper_f3e6`, `helper_f899`, `main` |
| `helper_8004` | prefix | `p + 780 + 573 × min(n,32768)` | `helper_f3e6` | `command`, `helper_df1b`, `main` |
| `helper_8506` | prefix | `p + 2 + 6n` | `helper_0fbb`, `helper_511e`, `helper_6ec7`, `helper_8004`, `helper_877d`, `helper_9702`, `helper_a81e`, `helper_b8c5`, `helper_c1d6`, `helper_c9fc`, `helper_e2c7`, `helper_f3e6`, `helper_f899` | `command`, `helper_df1b`, `main` |
| `helper_877d` | prefix | `p + 202 + 24 × min(n,32768)` | `helper_511e` | `command`, `helper_8004`, `helper_9702`, `helper_df1b`, `helper_f3e6`, `helper_f899`, `main` |
| `helper_9702` | prefix | `p + 752 + 571 × min(n,32768)` | `helper_f899` | `command`, `helper_8004`, `helper_df1b`, `helper_f3e6`, `main` |
| `helper_987d` | concat | `directory + suffix` | `command`, `main` | — |
| `helper_a81e` | prefix | `p + 100 + 24 × min(n,32768)` | `helper_0fbb`, `helper_6ec7` | `command`, `helper_511e`, `helper_8004`, `helper_9702`, `helper_df1b`, `helper_e2c7`, `helper_f3e6`, `helper_f899`, `main` |
| `helper_ac88` | scratch | `64` | `helper_3043`, `helper_dcba` | `command`, `helper_fec6`, `main` |
| `helper_af52` | fixed | `63` | `helper_b287` | `command`, `main` |
| `helper_b287` | scratch | `119 + n + 33302` | `command` | `main` |
| `helper_b8c5` | scratch | `225 + 7 × min(n,8192)` | `command` | `main` |
| `helper_c1d6` | prefix | `p + 26 + 6n + 4 × ceil(min(n,1048576)/3)` | `helper_df1b` | `command`, `main` |
| `helper_c9fc` | prefix | `p + 23 + 12n` | `helper_0fbb`, `helper_511e`, `helper_6ec7`, `helper_8004`, `helper_877d`, `helper_9702`, `helper_a81e`, `helper_e2c7`, `helper_f3e6`, `helper_f899` | `command`, `helper_df1b`, `main` |
| `helper_dcba` | scratch | `213 + 3461 + 34 × min(n,8192)` | `command` | `main` |
| `helper_df1b` | measure | `46 + 6 × (730 + max(26 + 10m, 114 + 574 × min(m,32768)))` | `command` | `main` |
| `helper_e2c7` | prefix | `p + 148 + 207 × min(n,32768)` | `helper_511e` | `command`, `helper_8004`, `helper_9702`, `helper_df1b`, `helper_f3e6`, `helper_f899`, `main` |
| `helper_f3e6` | prefix | `p + 114 + 574 × min(n,32768)` | `helper_df1b` | `command`, `main` |
| `helper_f899` | prefix | `p + 18 + 572 × min(n,32768)` | `helper_8004` | `command`, `helper_df1b`, `helper_f3e6`, `main` |
| `helper_fec6` | scratch | `3461 + 34n` | `helper_dcba` | `command`, `main` |

### Exact rows

Hashes below identify the implementation, semantic body and regenerated named text, in order.

- `helper_0fbb(input: ByteSlice, prefix: ByteSlice) -> ByteVec`
  - `c19e4b06b5761e79d1e807c3b45f487e51ec42e96accc0bc211de0daadc9699d`
  - `c6fc8491b925fc8064082028d0b3b88e75d3a6f3bdb265b9a12b690b24f47951`
  - `f6de06e3573c58d55423273e099b3182fcd6a97798a7b67bceac0f6f25310436`
  - Local calls `helper_4999`, `helper_4c2f`, `helper_55e7`, `helper_8506`, `helper_a81e`, `helper_c9fc`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_2746(key: ByteSlice, content: ByteSlice) -> ByteVec`
  - `22d6b64c657c765756bb55ec86d46d9da29d224a6b449f7c3ca23f06e0522fa2`
  - `8f948f5a36f751ca308de597fe10a099518cd11189ae01645269e1c76eb5a02e`
  - `ad0dccf45bfa6fe13fc7eba0a51d3ace60c8a604c326c55d0f4ac9aa1b3b75cb`
  - Local calls —
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `helper_3043(members: ByteSlice, expected_type: ByteSlice) -> ByteVec`
  - `44c6d2e9c918757f805305f57a73fe85cd2d468fee8527bed78a7691cb4f71a7`
  - `2d2b9443ae26709460c3fa49f5b424f1edc1239ab425ba1bb16b1a612b34c846`
  - `ea7cf82530a00c654d90ad8a4605612acdcfdaefb7cc89c7c94b7a1eb4a18c3d`
  - Local calls `helper_ac88`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_445c(input: ByteSlice) -> ByteVec`
  - `413111cb102e9b5a2e8d30073e7d5a6f727f04565f7ba2089e4de0620f55bd0e`
  - `7fa8e769a7a0c2bda6fe5f5a0043c553ad88d5fee06af59fef55604b294ab67d`
  - `2dc7a367b50b56a55a3e46bb0c5d8c4868fa3db6bc654eeaf98907b399dbc672`
  - Local calls `helper_4999`, `helper_a4a6`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_4c2f(value: U64, signed: Bool, prefix: ByteSlice) -> ByteVec`
  - `30750f1df424836de81a39129740349b6ef8c1ea0391581a71a06702fe4f84ac`
  - `98f06b03d8e4d363edfffba7b330de1a872dcb4843902f1c5e5328370ed5dc82`
  - `00b6535653c168c6e1f898de7297ef43066f8cdda166043a73652125fb467915`
  - Local calls —
  - Package calls `stdlib.push_value`, `stdlib.to_vec`
- `helper_4e81(payload: ByteSlice) -> ByteVec`
  - `289b7810acb9c4f85e4ef499be977ad5a6f1969cb7d316c1de284d3d6b0747b9`
  - `5c65346e6ebef34a8b2f247f2e6e0dee17dab2afbd78a24c881072969e52164a`
  - `12fb22e0ce90f7e84f6577e8369f2ade5d6cfaef6f1579688ae05728ef59c357`
  - Local calls `helper_4999`, `helper_d164`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_511e(input: ByteSlice, prefix: ByteSlice) -> ByteVec`
  - `77c907a88e4b03c21cab2a92a3b5270fa1e266605e9b51df302d016501bd276d`
  - `8f0e2b427e37075ee19f535a22449003305c42277a36b742daa2e32c5c78cc04`
  - `7ee46fb2d0ed46809a4d04c79c992ef8e08a50e35e4b77a63101048bf14f4f6a`
  - Local calls `helper_4999`, `helper_4c2f`, `helper_55e7`, `helper_8506`, `helper_877d`, `helper_c9fc`, `helper_e2c7`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_5afd(record: ByteSlice, fields: ByteSlice, count: U8) -> ByteVec`
  - `709272cb733c1a09ca3f8e0cdb8d8258e9c9ac2012822442ca228f29d11bd96f`
  - `c97bb71ac7850626f3be00ebe395713e45c834b1d04aab1667940dd1d60f1dce`
  - `9c77731deec1789bb304806ad8e01ce9da32ddf722393c8f00b4e05443ad9e06`
  - Local calls `helper_01cc`
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `helper_6ec7(input: ByteSlice, prefix: ByteSlice) -> ByteVec`
  - `7b06146f801f487ff3a89860c6d9c5c2f585ca58b818ee988a004eff41cc4251`
  - `542b39dc7c18ef51979293147b4e44318bcc085854ca99c194129a467f13eda6`
  - `219dfbccf35ec7fb141b51ccd25d19b115a7182bc9dab68659644a8d327e8a39`
  - Local calls `helper_0fbb`, `helper_4999`, `helper_4c2f`, `helper_55e7`, `helper_8506`, `helper_a81e`, `helper_c9fc`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_8004(input: ByteSlice, prefix: ByteSlice) -> ByteVec`
  - `dac66c61ac4728e14761312743b7046df4f1bd2246ddf90d61970ea131bb778a`
  - `776218582766d71529c7dcdff527acde5ee2331c89825774c22cfb27c3f3d722`
  - `fbf045ee7975c8cb6be0ef30d55200206bf29b751e3e8c7ed3ee8d35d50f719a`
  - Local calls `helper_4999`, `helper_4c2f`, `helper_55e7`, `helper_8506`, `helper_c9fc`, `helper_f899`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_8506(input: ByteSlice, prefix: ByteSlice) -> ByteVec`
  - `a8072f7132100f8616c46d43d9f0979d7050455bb8ecb080f108df5add0facb4`
  - `96c887d053cd0f4aeb348af0a63842f70081e2d5b25c328c8899715f3f7f7a9a`
  - `e5f205c39c3ed37e0e7c1e259e97a57a0a6aabb2ac51297282fac1b63ed6ae44`
  - Local calls `helper_a80b`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_877d(input: ByteSlice, prefix: ByteSlice) -> ByteVec`
  - `f0bf3f85051b8f2014c8ca3407be61822a997667534632dc67bcc361b8d999aa`
  - `3492baf4f2b9404ffa62960a69479eb4f5dc47a98d4d1901bf77f813fe1f9b28`
  - `a12270657e13fd514459a3e232d55029f101784f192ca47dad129b1b7826eb3f`
  - Local calls `helper_4999`, `helper_4c2f`, `helper_55e7`, `helper_8506`, `helper_c9fc`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_9702(input: ByteSlice, prefix: ByteSlice) -> ByteVec`
  - `b5fc9632084098dee130645ea482554d859e298b0c13b5f1fe1ada9f013db127`
  - `aaf7a83e4624ec9b8dd5209193d6748581534ab096353b133c76ac80d06ef4cf`
  - `93dd9e79d0dd7c8a41389cf3cc54cae5d3ee633062b575fedd01beb7b404ae80`
  - Local calls `helper_4999`, `helper_4c2f`, `helper_511e`, `helper_55e7`, `helper_6ec7`, `helper_8506`, `helper_c9fc`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_987d(directory: ByteSlice, suffix: ByteSlice) -> ByteVec`
  - `74abb4e6bd87b3a8915192be89c2a47bb4bcb716bacc0ac8b99d1ab18d54de93`
  - `348af19351d9cf143732446229531a80728a3571288b8ef7c953972f5f14d534`
  - `5ba84e1d6f611b4b124c105a7d3affbd027bc23fbc91488163841b9c61ff5edd`
  - Local calls —
  - Package calls `stdlib.extend_from_slice`, `stdlib.to_vec`
- `helper_a81e(input: ByteSlice, prefix: ByteSlice) -> ByteVec`
  - `537cb6e5e7facffb1423dab132f692e68e86fe67fee50e8beccd7096438e2233`
  - `0511c90d55217137b4f39eb283caf704c17aeb77f444c0b2080c83f65cd21ccd`
  - `a9c8793a138eea925450ecd28a328454bd1ed738e9b82b7fb1a75d0d18fc4ee6`
  - Local calls `helper_4999`, `helper_4c2f`, `helper_55e7`, `helper_8506`, `helper_c9fc`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_ac88(domain: ByteSlice, material: ByteSlice) -> ByteVec`
  - `299a77f20c0d044df0ac0191dde20eaca5fd2c2c764f541502f6af6a2ea16564`
  - `3ca8dd575a095986ffd8bb85bfe585bf1982d6f1bffeb57bfea8f84f7db39838`
  - `79cc9fd27c5df848606df78410b15f80214f058d9cd81ee786c994cd5ff823e2`
  - Local calls `helper_b137`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_af52(payload: ByteSlice) -> ByteVec`
  - `56ca7fae9c9605b7ca79c8cb774b5814a54c09b6fdf8c0c5c3db8ea96f095ded`
  - `da7d87cb3fd5ea1269612910d0f9302cc1892e6b122940d817ed2abc9ab8a79b`
  - `a2ed51082684bd210b3068b221f1a2f3eabc3c39e7bebdf3f46181874b0e93ee`
  - Local calls —
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_b287(record: ByteSlice, fields: ByteSlice, stdlib_enum: Bool) -> ByteVec`
  - `00007c546c4a1020657c5077109ac5033da0d93fa84a9e6e6da94e07f441d266`
  - `89509bf0c7ef1278797330b2f997bb1778d9ec77779ee6178f845a9da3546d85`
  - `529333bd6ca7282bd4386c7316c5bb7efa3c6c6c4b5afd6944ad8b80bd1b6153`
  - Local calls `helper_01cc`, `helper_4e81`, `helper_6a0f`, `helper_af52`, `helper_d164`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_b8c5(record: ByteSlice) -> ByteVec`
  - `1de55d2bf13732522fe22aa44d629f557a69956442f6b0f8bf6f05c1fae75ee6`
  - `0aee8989d0b4eba31c8dac8885fe2a78d29500cbbf464a77e6c4654253fdcb98`
  - `40d0fe54c0d593fa9d45b6e56dea1ebc442d82767c89b100b4bdc0b4a1a4b27a`
  - Local calls `helper_4999`, `helper_7836`, `helper_8506`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_c1d6(input: ByteSlice, prefix: ByteSlice) -> ByteVec`
  - `f8efe0473c98edf3b593f975ba28ae4c5083f2c52cd26fe8daf8d7eefc7bd817`
  - `b94044b9ab9ca73e3f9e25ee51dc0eda8684a07add137e19230da0670fd8fe61`
  - `73f0415c4f128d3b85c059761b6b8f5bac35e0ab581dc79c1ef00dd5ffc37ad0`
  - Local calls `helper_8506`, `helper_eb67`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_c9fc(input: ByteSlice, strings: Bool, prefix: ByteSlice) -> ByteVec`
  - `1a1c034c152368b9d09669ed428cf97125e8ca01cd092cfb01f014611d7b3253`
  - `f03dc8b4387691d06a631662a3d98a12c716c49ead96e3410629b612ee8be4e4`
  - `a4732ad51332c04fef2335c7b7dbf7a5a060e00232d94d5cf6daebcfdcc6b6b2`
  - Local calls `helper_4999`, `helper_4c2f`, `helper_55e7`, `helper_8506`
  - Package calls `stdlib.push_value`, `stdlib.to_vec`
- `helper_dcba(record: ByteSlice, declaration: Bool) -> ByteVec`
  - `e4fa40c6b439c0d73c2fcbed266087f2a8667b2953e49f1ccc0ae5a1e18cfd2e`
  - `2e33f2a9e745955d9679eac75880aa8d9996d38ac7aab9ecbb27f1426d7e549a`
  - `674358d92965a21560f8ec414b59798220f2d69ba86cc98f6c02df61b3dd77f8`
  - Local calls `helper_3043`, `helper_445c`, `helper_4999`, `helper_a4a6`, `helper_ac88`, `helper_fec6`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_df1b(record: ByteSlice, mode: U8, fields: ByteSlice, omit_key: Bool) -> ByteVec`
  - `0b9a1cc61c9c48ce044cf70ea240dd61a96e163df38274812002aab6e5d4631b`
  - `22230f9659bb2971b4c85199f18ac755b39dd647bc69350790d88c0a256f1784`
  - `b4af6a1a84e052285535d81ebfe61f1cb8b98baec9e4b97f5a1911ee921ad852`
  - Local calls `helper_c1d6`, `helper_f3e6`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_e2c7(input: ByteSlice, prefix: ByteSlice) -> ByteVec`
  - `75c8d3909de1e288682c6f97350402d56750916590e18eaa426548be2accfb55`
  - `718982167c687fd81f2aa04f2b296f6018734d4f821a13bd6ee79f67d9ee85d5`
  - `cc3da4ec1901241f3cbe1e3e977c1e09f30ea5494c5672f182669d8a7df440f1`
  - Local calls `helper_4999`, `helper_4c2f`, `helper_55e7`, `helper_6ec7`, `helper_8506`, `helper_c9fc`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_f3e6(input: ByteSlice, prefix: ByteSlice) -> ByteVec`
  - `d9de9789a80cc06c4ea301064a4d22db82aa8e1053cc0ea9d32da677421b8ea3`
  - `c3518f436229d6afa794cfa4bd50ad7ea6a8420ef2f6608b801da801a7ff721b`
  - `f6d51f276d5fd74f5701fe52e9c4599fb3ed4a5d9740603413831bfcca5674f2`
  - Local calls `helper_4999`, `helper_4c2f`, `helper_55e7`, `helper_8004`, `helper_8506`, `helper_c9fc`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_f899(input: ByteSlice, prefix: ByteSlice) -> ByteVec`
  - `bc5bfbcaaefd21426f9f9b976a23ec393b475bde215ff043d7dc96081b904fcc`
  - `e462e3e7bcfd68dce3b05bb667c2d84fc337bbeb67ad84c6a613fae45633539e`
  - `63e412f250a735813ce56b44fc5dd78f5d63d71b1f4a3ace47845d0ea496f49c`
  - Local calls `helper_4999`, `helper_4c2f`, `helper_55e7`, `helper_8506`, `helper_9702`, `helper_c9fc`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
- `helper_fec6(input: ByteSlice, type_hash: ByteSlice) -> ByteVec`
  - `863ce6bbd76d75d124cc6588a97004e1746ef7f308f9202c2c31090cfe5b5570`
  - `e0e2570bed1dddbce2d3990b4854f33f359fcc65cdefb1f833bd0a4c7c458473`
  - `7b47c38653d34a098f8874b9f40053bb4c6ec1627fdb0af5a883072476d0e036`
  - Local calls `helper_3043`, `helper_445c`, `helper_4999`, `helper_d164`
  - Package calls `stdlib.extend_from_slice`, `stdlib.push_value`, `stdlib.to_vec`
