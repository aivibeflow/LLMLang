# Library packages

This directory contains the repository's reusable LLMLang SPG packages.
Runnable examples are in [draft/examples](../examples/README.md).

| Package | Version | Dependency |
| --- | --- | --- |
| [builtin](builtin/README.md) | `0.1.0` | |
| [builtin (source operations)](builtin-0.1.1/README.md) | `0.1.1` | |
| [builtin (floating-point)](builtin-0.2.0/README.md) | `0.2.0` | |
| [builtin (floating-point source operations)](builtin-0.2.1/README.md) | `0.2.1` | |
| [libm](libm/README.md) | `0.5.3` | `builtin` `0.2.1` |
| [linux.syscalls](linux.syscalls/README.md) | `v6.12` | `builtin` `0.1.0` |
| [stdlib](stdlib/README.md) | `0.2.1` | `builtin` `0.1.1`, `linux.syscalls` `v6.12` |

Import dependencies before their consumers. Follow the
[MCP bootstrap guide](../docs/bootstrap.md) for the import steps.
