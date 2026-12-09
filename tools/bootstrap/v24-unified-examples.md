# Measure v24 and the checked-in example suite on the same compiler

Add the two example inputs to the [v24 enclosing-run command](v24-support-regeneration.md).

    --example-suite "$reference/package-suite/unified-package-cycle.json" \
    --example-publications "$reference/package-publications"

The input receipt is the recorded unified reproduction at
`909da1358fddb243fc46b1fa2c90a38e8a7e6f67`. Its comparison SHA-256 is
`fe284ad118c966864f2c9dd1d2dd1d52469209b10677d994396e1ac7a542892c`.
The original route and evidence audit are at
`675e644e0f5aa1ae55420be05a040ac0f3e152fe` and
`e337feaa42798768a0347e68eef6c4e05742944c`. The example publishers'
canonical SPG rows are replay inputs. The runner checks their identities,
byte-exact frames, package authority files, dependency closure and
checked-in process contracts.

For each generation at O0 and O3, the same compiler path and SHA-256
emit the 32 authenticated v24 definitions, regenerate the three v24
support modules and the three example projector modules, and emit
complete Rust for all three absolute example package directories.
The runner builds the emitted programs to execute their 5 Hello World,
9 Echo and 27 Calculator process contracts. The contract runner
records raw byte arguments and streams, including the special stdout
sinks, and process status. It compares those observations with the
checked-in contracts and with the pinned unified authored observations.

The v24 scanner produces the initial example modules during
preparation. The second measured compiler links the exact outputs of
the first. The final witness links the exact outputs of the second.
A missing example projector fails linkage at each optimization level.
The example transport reuses the existing filesystem adapters. It
routes the three exact package declarations, assembles byte inputs,
and uses the shared SHA-256 primitive. Admission, selected-field
projection and executable program translation run in the measured
compiler's authored example modules.

The runner checks wrong package selections, wrong dependency
snapshots, malformed SPG indices, and an unknown package. It also
checks stale argument pins, truncated and oversized frames, and
changed same-length example module frames. All these compiler controls
expect status 1 with empty stdout and stderr. The existing v24 package
and frontend evidence remains in the same receipt.

The enclosing native frontend and authored example SPG publications
were recorded earlier. The run uses those inputs and reference hashes
without linking any example-only v22 launcher or importing example
compiler Rust. Native program executables were not replayed. A clean
invocation that produces the enclosing frontend and example SPG
publications and then executes this entire proof remains open. The
package harness uses the prior authenticated v24 module operation for
the own-package proof. It emits the 32 definitions from the package's
selected frames.

## Recorded result

All four configurations linked and passed 41 process contracts each.
The 12 full program Rust outputs matched their pinned references and
each route's other three configurations byte for byte. All four
regenerated compiler Rust outputs and both linked witnesses matched.
Each pass refused 97 wrong module requests and 10 wrong package
requests. The two witnesses retained the earlier 27 raw runtime
observations, including 22 semantic cases. All 76 definition omissions
and both selected-row admission omissions failed linkage. The 35
shared tests passed.

| Configuration | Compiler ELF SHA-256 |
| --- | --- |
| O0 pass 1 | `945a0b4ffc84e6333248fff82f4aa62b8a799f428a904f71b3d27114429a34b2` |
| O0 pass 2 | `a3f2e8f66eb2fd55700103d4d950bc09418283079dd78c85047367372164e423` |
| O3 pass 1 | `9681194a98fda11bc056dddf501e919481b50758154af7f3d900c34fa3fbe85b` |
| O3 pass 2 | `6a58b42a41829e62d822528a80b84edf79e1fac2e380da99e498de005c4f1960` |

- Regenerated linked Rust SHA-256 `ee08a089b869a0386fa0afb2505a667ed02d3114aa60a8fc85d6ae3a60ba936e`
- Unified v24 receipt SHA-256 `a2c4390b4b033540e5f55ae28cdd492a09432eef6b5dbc4701c6f8576d9f19ed`
