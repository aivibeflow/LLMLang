# Library packages

This directory contains the repository's reusable LLMLang SPG packages.
All checked-in packages use LLMLang `1.5.7.0.0`.
Runnable examples are in [draft/examples](../examples/README.md).

| Package | Version | Dependency |
| --- | --- | --- |
| [builtin](builtin/README.md) | `0.3.0` | |
| [libm](libm/README.md) | `0.5.4` | `builtin` `0.3.0` |
| [linux.syscalls](linux.syscalls/README.md) | `v6.12` | `builtin` `0.3.0` |
| [stdlib](stdlib/README.md) | `0.3.0` | `builtin` `0.3.0`, `linux.syscalls` `v6.12` |
| [stdlib.io](stdlib.io/README.md) | `0.1.0` | `builtin` `0.3.0` |

Import dependencies before their consumers. Follow the
[MCP bootstrap guide](../docs/bootstrap.md) for the import steps.
