# Library packages

This directory contains the repository's reusable LLMLang SPG packages.
Each package manifest records its exact edition and dependencies.
Runnable examples are in [draft/examples](../examples/README.md).

| Package | Version | Dependency |
| --- | --- | --- |
| [builtin](builtin/README.md) | `0.4.14` | |
| [libc](libc/README.md) | `2.5.8.1.1-io.31` | `builtin` `0.4.14`, `syscalls` `v6.12-21` |
| [libm](libm/README.md) | `0.6.14` | `builtin` `0.4.14` |
| [linux_net](linux_net/README.md) | `0.1.2` | |
| [syscalls](syscalls/README.md) | `v6.12-21` | `builtin` `0.4.14` |
| [stdlib](stdlib/README.md) | `0.9.20` | `builtin` `0.4.14`, `syscalls` `v6.12-21` |

Import dependencies before their consumers. Follow the
[MCP bootstrap guide](../docs/bootstrap.md) for the import steps.
Superseded historical snapshots remain recoverable from Git history.
