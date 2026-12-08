# Library packages

This directory contains the repository's reusable LLMLang SPG packages.
Each manifest records the language edition and exact dependency pins.
Binding versions are scoped to a package name.
Runnable examples are in [draft/examples](../examples/README.md).

| Package | Binding version | Dependency pins |
| --- | --- | --- |
| [builtin](builtin/README.md) | `0.4.32` | |
| [libc](libc/README.md) | `57` | `builtin` `0.4.32`, `syscalls` `39`, `stdlib` `0.9.41` |
| [libm](libm/README.md) | `0.6.32` | `builtin` `0.4.32` |
| [linux_net](linux_net/README.md) | `0.1.2` | |
| [syscalls](syscalls/README.md) | `39` | `builtin` `0.4.32` |
| [stdlib](stdlib/README.md) | `0.9.41` | `builtin` `0.4.32`, `syscalls` `39` |

Import dependencies before their consumers. Follow the
[MCP bootstrap guide](../docs/bootstrap.md) for the import steps.
Superseded historical snapshots remain recoverable from Git history.
