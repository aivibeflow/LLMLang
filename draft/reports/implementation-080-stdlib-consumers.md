# U126 application stdlib publication

Starting at `36baa92acfd5cb56ee0384b8443d8ca84059bcf0`, the maintained
[Linux applications](../examples/profiles/linux-x86_64) now select the
[verified extension](implementation-080-stdlib-selection.md) in place.
The application stdlib contains 44 implementations and selects 42. It retains
the fallible join and the already strengthened and_then. Its only added
implementation is position_iter, which none of the four entry closures calls.
The raw greeting has no stdlib dependency. The framing selection still has
25 rows. Core still uses its returning join.

## Migration

The previous four entry archives failed clean import with
`call obligations disagree with the resolved source`. The old stdlib and raw
greeting imported successfully. Reauthoring the entries from the original
bodies and process contracts against the prior selection changed just the
verification obligations and run histories. The ordinary MCP
[driver](../../tools/bootstrap/current_linux_examples.py) then commits
position_iter and applies one put_import per caller. Verification with
process cases and commit run against the new selection.

| Input | Prior | Current |
| --- | --- | --- |
| stdlib VersionHash | `18fbccda0a2f4c223144aa50397f0948d90263590afcaa12afe0af97680c2438` | `7bbedcb422bac0b005a549133916fd2369bf7778b1efdeec80e34120adf05314` |
| Provider inputs | `8d29bc199c51b47e8c914561aa881c3a0b72ab776876c971bca17ee8b0ac1640` | `744eab834725433824788355aed49764cebb1f348a80201cc3b42e5810e8ec43` |

Both use builtin `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc`
and syscalls `e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d`.
The numeric guard admits this exact pair of imports for the added version.
No other syscall profile was tested or authorized for that version.

Each caller retains its VersionHash, ImplHash, body, signatures, contracts,
process rules and reached implementation bindings. The only changed O0
build inputs were imports, resolved dependencies and capability graph digest.
The driver independently recomputes each stdlib provider input hash.
Source and native comparison queries changed for every caller, as did the
reserved join query for Echo. The generated Rust source stayed identical.

| Caller | ImplHash | Bindings | Process cases |
| --- | --- | ---: | ---: |
| 0001-hello-world | `a7e5f5acb699eef43609d42d92071982584b0173d42a6a36af91f93f1f6ec8c6` | 8 | 5 |
| 0002-echo | `9fa81e123f985371de779b22cbad6603a2e9487a3f063e1966f9b0ed1ef4ef26` | 9 | 9 |
| 0003-calculator | `54ea3d276b84d521d01b303e76dcb10bc447139c7a7c5a2ba352a662282e1591` | 29 | 27 |
| 0010-balance-transfer | `c14e4400d7b64da083bd1f2b28bde8608a6694838892513c0029bf691135a2ca` | 20 | 14 |

## Focused checks

Both backends reauthored the selection with ordinary MCP. The prior and
current caller proof reports and build inputs agreed across backends.
Independent clean Git restores covered nine packages, including the four
callers. At O0 and O3 all 55 original process cases passed on each backend
(220 native observations). The nine-package build input JSON had SHA-256
`944ce68a0ac7f5c97f1e17007bae318b4ba72f71c0dfa7cc4cbf86c36a4d90a6`.
The independent [search audit](../../tools/bootstrap/check_stdlib_search_selection.py)
matched on both stores with SHA-256
`8f9cf81f42899eda219dff6824a0f7dacce6987673cd6ab642755af9eab76c32`.
The search body and public refinement verified. Overall stdlib verification
remains partial, stdio evidence conditional and native builds unchecked.
The original empty and_then contract and File read_exact remain refused.

Each migration rejects the stale import and the old complete O0 build
receipt per caller. Cold builds reject expected imports for the prior,
framing and core selections plus a changed stdlib edge in the receipt.
In disposable stores, switching the actual provider to core rejects Echo
at join signature membership and both numeric callers at the exact graph
guard. The failed edits preserve their workspace revisions.

An unrelated reverse replacement in the deliberately inconsistent graph
was refused by dependency verification because the original consumer pins
were already unavailable. No general in-place downgrade is claimed. The
negative test uses a separate temporary store. The clean replay stores
keep the application selection.

To reproduce, follow the [example instructions](../examples/profiles/linux-x86_64/README.md).
Run with separate work directories for each author store. The driver also
covers the unchanged raw greeting by default. The focused cold run above
omitted that independent program. The per-caller JSON records exact old and
new source, native and binding evidence.
