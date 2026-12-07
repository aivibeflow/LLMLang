# Library packages

This directory contains the repository's reusable LLMLang SPG packages.
Each package manifest records its exact edition and dependencies.
Runnable examples are in [draft/examples](../examples/README.md).

| Package | Version | Dependency |
| --- | --- | --- |
| [builtin](builtin/README.md) | `0.4.10` | |
| [libc](libc/README.md) | `2.5.8.1.1-io.25` | `builtin` `0.4.10`, `syscalls` `v6.12-17` |
| [libm](libm/README.md) | `0.6.10` | `builtin` `0.4.10` |
| [linux_net](linux_net/README.md) | `0.1.2` | |
| [syscalls](syscalls/README.md) | `v6.12-17` | `builtin` `0.4.10` |
| [stdlib](stdlib/README.md) | `0.9.16` | `builtin` `0.4.10`, `syscalls` `v6.12-17` |

Import dependencies before their consumers. Follow the
[MCP bootstrap guide](../docs/bootstrap.md) for the import steps.
Superseded historical snapshots remain recoverable from Git history.
