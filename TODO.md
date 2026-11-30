# Known limitations and follow-up work

This file tracks acknowledged limitations that are intentionally out of
scope for the current release. Entries are factual boundaries, not plans or
accepted designs.

## Server daemon mode

- The MCP supervisor and `upgrade_server` do not manage socket daemons:
  they launch and supervise stdio children only. Upgrading a daemon is a
  manual stop-and-restart on the same state directory.
- The socket transport runs one thread per connection with all state access
  serialized behind a single global mutex. This preserves the single-server
  semantics but caps throughput: a long verification request delays every
  other session, and connection threads add no parallelism beyond I/O.
- Daemon diagnostics append to `<socket-path>.log` without rotation or size
  limiting; long-running daemons need external log management.
- The `--daemon` detach re-executes the server binary and waits for socket
  readiness by probing connections. It does not support systemd socket
  activation (listener fd passing), and the detached child stays in the
  caller's session rather than a new login session.
- Unix socket paths are bounded by `sockaddr_un` (`sun_path`, about 108
  bytes); longer `--socket` paths fail at bind time.
- Socket access control is file permissions (`0600`) only: any process of
  the same OS user may open a session, and sessions carry no per-connection
  authorization beyond that user's authority.
