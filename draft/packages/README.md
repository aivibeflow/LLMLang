# Library packages

This directory contains the repository's reusable LLMLang SPG packages.
Each package manifest records its exact edition and dependencies.
Runnable examples are in [draft/examples](../examples/README.md).

| Package | Version | Dependency |
| --- | --- | --- |
| [builtin](builtin/README.md) | `0.3.5` | |
| [builtin libc runtime](builtin/libc-runtime/README.md) | `2.5.8.1.1-libc-runtime.1` | |
| [libc](libc/README.md) | `2.5.8.1.1-io.14` | `builtin` `2.5.8.1.1-libc-runtime.1`, `syscalls` `v6.12-6` |
| [libm](libm/README.md) | `0.5.10` | `builtin` `0.3.5` |
| [syscalls](syscalls/README.md) | `v6.12-6` | `builtin` `0.3.5` |
| [stdlib](stdlib/README.md) | `0.9.2` | `builtin` `0.3.5`, `syscalls` `v6.12-6` |

Import dependencies before their consumers. Follow the
[MCP bootstrap guide](../docs/bootstrap.md) for the import steps.
Superseded historical snapshots remain recoverable from Git history.
