# Wave 15 focused integration

The isolated candidate starts at Wave 14 `80ce7f5d2ca93ac5b74f13e4f046541b469af593`.
Each line lists the merge, first parent and assigned tip, in order.
No concurrent shared corrections are included.

```
33f02fdc2849b8cae39cd05366eef832557bf3d9 80ce7f5d2ca93ac5b74f13e4f046541b469af593 10a24e1b37c7885a00aead355ddde84421daedfe
edf40446e5c1cdd10d1c30ea1b6a44f9c0e2a40e 33f02fdc2849b8cae39cd05366eef832557bf3d9 f60763be3f0b1c884112774b9bc9129802d0cb5a
a0106fee9bc2e50bc7f60e5416495c26199ab26b edf40446e5c1cdd10d1c30ea1b6a44f9c0e2a40e 619ed9ea8e0e484e6f0276efff42a28dd842967b
bbc6fe44fef464e09e2ff1eb31df4943a6718c89 a0106fee9bc2e50bc7f60e5416495c26199ab26b 7a92f64f902423d2fe1490fa90f593271cdae08b
d28d00b4b9a63ab51209be96369e61c61dc04793 bbc6fe44fef464e09e2ff1eb31df4943a6718c89 501aad038fae8281c62eb0f7f797bf241248923c
b0a8b620b23b7025eec6f89fae8cc7424c53ae9a d28d00b4b9a63ab51209be96369e61c61dc04793 d9ef42b35f0d4e598da932593166128ee593e2b0
529c4d915859e80792c4b00e5ee44d02a80c2af3 b0a8b620b23b7025eec6f89fae8cc7424c53ae9a 63e89cb371f8fd7a311e211c856d391643d087e7
```

## Scope and checks

* The selection inventory matches the Wave 11 JSON byte for byte. It covers 602 labeled rows across 17 roots and 625 unified rows across 39 roots. All 92 retired identities remain excluded. There are 94 current replacements including two helpers.
* Rust checks passed for the frame receipt (1), graph and record checks (11), and focused server cases (23 including the USize consumer check). Python checks passed in groups of 70 and 1. Both conformance and verified scalar host builds succeeded.
* Public MCP projected arithmetic, calls, groups, parent construction, USize, target word and cast suites passed. Decimal suffix and the ordinary schema passed on File and SQLite. The decimal test initially exposed missing record result proofs. Replay now reconstructs the selected request and history and checks exact fields. Damaged and substituted receipts require local repair. Clean CString replay issued zero direct checks and damage or a wrong key required one. Both stores recovered 55 linked proofs at startup and restart with zero direct checks. The graph remains partially verified.
* The CI backend emitted 34 rows per store. Both integrated same-store journals passed paired operation and counter checks over 12 package operations with zero direct solver starts. The 32-event limit dropped 1, 4 and 42 events in the affected stdlib, restart and framing traces. Counts use aggregate statistics. Direct Z3 attempts, Boogie batches and overlapping events remain separate. The File journal was checked from its capture against the final assertions.
* The current compiler version is `6efa9576f5f6ed87c30d1c502cf2dcfdd7236d65b305af57d66b31629b890704` with 49 bindings. The initial Stage0 process exceeded 900 seconds. A standalone run reproduced the MCP seed byte for byte (814449 bytes, SHA-256 `652bbc57c833dc0af63251daa7d47d5ca38abbe1fb38a216baeebc99b83f76b5`). Both generations produced 631525 identical bytes for the 35 owned outputs, SHA-256 `816db413e0022584de43baeded4131afe09ce4d17a7ce8a0171e32c806eaa5ab`. Reversing the USize feature index and four stdlib proof files in the seed restored the prior hash. No source identity changed.
* Paired compiler proof and composition checks used captured MCP responses, with a longer startup wait for File recovery. The 35 selected rows and 92 linked rows had 62 obligations and six historical runs. Cold, warm and rotated checks observed 25, 0 and 30 direct starts respectively. The ledger is `0e80093ad90339202f5f54577f3188a18436d29a44f79daffd78243fdfe58c63`. Named receipt recovery and scalar input, semantics and acceptance tests passed on both stores including the position, null and installation controls. These observations do not prove the runtime or grant general compiler input authority.
* Native parent record changes changed the runtime source digest. The framing archive retains the original 329 runs and 62 obligations and adds one ordinary MCP CString run and obligation for the new trap context. Historical evidence cannot authorize the changed premise.

## Runtime-dependent receipts

A Wave 14 control accepted the prior descriptor libc archive. The integrated server refused its call obligations. Ordinary publication under the integrated binary reproduced the same version and non-proof files, with new identities for all 53 obligations. The affected live archives were regenerated through MCP. The audit below compares both versions of the selected graph. After removing only the context field, the complete multisets of caller, callee and required contract match. All other audited columns match. The 127 changed contexts produce digest `a190b092fe0d8f59a14be86f02e121cf55a83e303ab0af648d99a41cb133d73f` over the 39 selected roots with 640 bindings, 245 external and 553 local edges.

```
examples/profiles/linux-descriptors/0001-hello-world 2
examples/profiles/linux-descriptors/0002-echo 3
examples/profiles/linux-descriptors/0003-calculator 22
examples/profiles/linux-descriptors/0010-balance-transfer 14
examples/profiles/linux-x86_64/0001-hello-world 2
examples/profiles/linux-x86_64/0002-echo 3
examples/profiles/linux-x86_64/0003-calculator 22
examples/profiles/linux-x86_64/0010-balance-transfer 14
packages/bootstrap_scalar_stdio 3
packages/profiles/linux-core/libc 12
packages/profiles/linux-descriptor-bootstrap/bootstrap_scalar_stdio 3
packages/profiles/linux-descriptors/libc 27
```

* File and SQLite passed hosted waits and atomic publication, core providers and iterator controls, four stdio forwards with missing and stale controls, descriptor bootstrap, six descriptor consumer receipts and both descriptor executables. The 73-binding framing receipt is unchanged. The 49-binding descriptor compiler changed its source, input digest and three linked receipts (main, project_helper and run_frame). Its unchecked generated source digest is `32459ab2705d42dd17dc557d8b4780c40c452c8b536c938c000f83be3af0b5dd`.
* The descriptor consumers use the separate 43-row predecessor. The 44-row application publication was regenerated separately from the 25-row open provider. Its File and SQLite receipts matched byte for byte (SHA-256 adc0a2e198a1215b9f4746f3aeebac5f0ac548b1e055eddc3a598ee4df860c63). Both stores passed O0 and O3, including 14 balance and 27 calculator process cases per build and the separate provider selection controls.

## Limits

The inherited numeric report remains 155 of 388 verified and 233 UNKNOWN. The broader 34/119 run and cold F64 timeouts remain unresolved despite isolated warm and restart observations. No broad numeric retry, release matrix, shared branch change or native Darwin run was performed. Linux File read_exact remains refused. Descriptor ownership, foreign protocols, hardware and other pending policies retain their existing boundaries. Native execution is unchecked.
