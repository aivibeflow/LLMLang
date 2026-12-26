# Library packages

This directory contains the repository's reusable LLMLang SPG packages.
Each manifest records the language edition and exact dependency pins.
Binding versions are scoped to a package name.
Runnable examples are in [draft/examples](../examples/README.md).

| Package | Binding version | Dependency pins |
| --- | --- | --- |
| [builtin](builtin/README.md) | `0.4.32` | |
| [darwin_io](darwin_io/imports.json) | `0.3.0` | `builtin` `0.4.32` |
| [libc](libc/README.md) | `57` | `builtin` `0.4.32`, `syscalls` `39`, `stdlib` `0.9.42` |
| [libm](libm/README.md) | `0.6.32` | `builtin` `0.4.32` |
| [linux_net](linux_net/README.md) | `0.1.2` | |
| [syscalls](syscalls/README.md) | `39` | `builtin` `0.4.32` |
| [stdlib](stdlib/README.md) | [`0.9.42`](stdlib/manifest.json) | `builtin` `0.4.32`, `syscalls` `39`, `darwin_io` `0.3.0` |

The [Linux framing publication](bootstrap_spg_framing/README.md) and
[bootstrap stdio](bootstrap_scalar_stdio/README.md) share a separate [unified provider selection](profiles/linux-framing)
with exact content-addressed pins. Import that closure into its own
catalog. The table above describes the historical labeled selections.

The [Linux examples](../examples/profiles/linux-x86_64/README.md)
reuse those unified builtin and syscall roots. They select their own
[extended stdlib and arithmetic packages](profiles/linux-examples)
in a separate catalog.

Import dependencies before their consumers. Follow the
[MCP bootstrap guide](../docs/bootstrap.md) for the import steps.
Superseded historical snapshots remain recoverable from Git history.

## Pre-release catalog inventory

[Check the roster](../../tools/check_unified_coverage.py) from the
repository root with `python3 -B tools/check_unified_coverage.py`.
Count stored rows per selection. The 39 product directories contain
824 function rows, including 56 in the Linux application selection and
36 [local syscall example rows](profiles/linux-syscall-examples/README.md).
Each has a single version. The historical comparison still covers 694
rows including 55 framing and four stdio inputs now held in test fixtures.

| Live selection | Rows | Retention reason |
| --- | ---: | --- |
| Labeled builtin, syscalls, stdlib and darwin_io | 425 | Full provider sets, including the 11 macOS stdlib variants and 10 Darwin rows |
| Labeled libc, libm and linux_net | 159 | Native consumers, including the TCP example's exact address layout |
| Hosted bootstrap compiler | 33 | Two public roots, 30 reachable helpers and one authenticated rewrite input |
| Ten labeled examples | 18 | Default native build and process contracts, including eight private helpers |
| Unified Linux providers | 38 | Independent builtin, syscall and stdlib selections of 4, 9 and 25 rows |
| Unified example providers | 51 | 43 stdlib rows plus four each for calculator and balance |
| Unified example programs | 5 | One Linux entry per program |
| Unified syscall example dependencies | 11 | Eight pure decisions, a bounded diagnostic and two address functions |
| Unified syscall example control flow | 8 | Seven local decision functions and the copy argument preflight |
| Unified pipe frame | 5 | Conditional pair, poll and settlement decisions for 0006 |
| Unified child frame | 5 | Local PID, error, retry, status validity and decoding for 0007 |
| Unified stream frame | 7 | Current transfer extents, TCP address metadata and conditional cleanup |
| Unified framing and stdio | 59 | 55 current framing implementations and four replacement forwards |

Across the 635 labeled rows, 582 distinct implementations have selected
bindings. Traversing compatibility obligations from those roots reaches
49 more. The remaining compiler input `184ee038` is used by
[authenticated authoring](../build/server/tests/unified_first_block_e2e.py).
Three syscall implementations are selected by the
[continuation rules](syscalls/contract_rules.json) for vfork, rt_sigreturn
and uretprobe. None of these four is an obsolete duplicate.

The smaller unified dependency closure cannot replace the full labeled
providers. The reviewed Linux-only greeting, raw write and socket
projections leave the [ordinary native builds](../build/server/tests/native_build_e2e.py)
and their pinned dependencies in use. Retiring those selections requires
a replacement for those consumers, including their target coverage.
The eight tool directories under `tools/bootstrap` hold nine further
rows for bootstrap producers, guards, replay and test inputs. The four
server fixture directories hold 111 rows including the atomic publication
and lowering cases. Neither set is a product profile.
