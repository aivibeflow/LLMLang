# Library packages

This directory contains the repository's reusable LLMLang SPG packages.
The current `stdlib` uses LLMLang `2.5.8.1.1`. The other packages use LLMLang `1.5.7.0.0`.
Runnable examples are in [draft/examples](../examples/README.md).

| Package | Version | Dependency |
| --- | --- | --- |
| [builtin](builtin/README.md) | `0.3.1` | |
| [libm](libm/README.md) | `0.5.6` | `builtin` `0.3.1` |
| [linux.syscalls](linux.syscalls/README.md) | `v6.12-2` | `builtin` `0.3.1` |
| [stdlib](stdlib/README.md) | `0.7.0` | `builtin` `0.3.1`, `linux.syscalls` `v6.12-2` |
| [stdlib (historical)](stdlib-0.6.0/README.md) | `0.6.0` | `builtin` `0.3.1` |

Import dependencies before their consumers. Follow the
[MCP bootstrap guide](../docs/bootstrap.md) for the import steps.
