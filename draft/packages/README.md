# Library packages

This directory contains the repository's reusable LLMLang SPG packages.
The current `stdlib` and the Linux syscall constants package use LLMLang `2.5.8.1.1`.
Each package manifest records its exact edition and dependencies.
Runnable examples are in [draft/examples](../examples/README.md).

| Package | Version | Dependency |
| --- | --- | --- |
| [builtin](builtin/README.md) | `0.3.4` | |
| [libm](libm/README.md) | `0.5.9` | `builtin` `0.3.4` |
| [linux.syscalls](linux.syscalls/README.md) | `v6.12-5` | `builtin` `0.3.4` |
| [Linux syscall constants](linux.syscalls.constants/README.md) | `1.0.0` | |
| [stdlib](stdlib/README.md) | `0.9.0` | `builtin` `0.3.4`, `linux.syscalls` `v6.12-5`, `linux.syscalls.constants` `1.0.0` |
| [stdlib (historical)](stdlib-0.7.0/README.md) | `0.7.0` | `builtin` `0.3.4`, `linux.syscalls` `v6.12-5` |
| [stdlib (historical)](stdlib-0.6.3/README.md) | `0.6.3` | `builtin` `0.3.4` |
| [builtin (historical)](builtin-0.3.1/README.md) | `0.3.1` | |
| [stdlib (historical)](stdlib-0.6.0/README.md) | `0.6.0` | `builtin` `0.3.1` |

Import dependencies before their consumers. Follow the
[MCP bootstrap guide](../docs/bootstrap.md) for the import steps.
