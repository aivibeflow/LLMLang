# Library packages

This directory contains the repository's reusable LLMLang SPG packages.
Each package manifest records its exact edition and dependencies.
Runnable examples are in [draft/examples](../examples/README.md).

| Package | Version | Dependency |
| --- | --- | --- |
| [builtin](builtin/README.md) | `0.4.21` | |
| [libc](libc/README.md) | `2.5.8.1.1-io.40` | `builtin` `0.4.21`, `syscalls` `v6.12-28`, `stdlib` `0.9.28` |
| [libm](libm/README.md) | `0.6.21` | `builtin` `0.4.21` |
| [linux_net](linux_net/README.md) | `0.1.2` | |
| [syscalls](syscalls/README.md) | `v6.12-28` | `builtin` `0.4.21` |
| [stdlib](stdlib/README.md) | `0.9.28` | `builtin` `0.4.21`, `syscalls` `v6.12-28` |

Import dependencies before their consumers. Follow the
[MCP bootstrap guide](../docs/bootstrap.md) for the import steps.
Superseded historical snapshots remain recoverable from Git history.
