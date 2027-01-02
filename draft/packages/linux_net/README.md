# Linux IPv4 socket address helpers

`linux_net` provides two functions for the Linux x86-64 System V ABI.
It has no package imports. Use `import_package` on this directory and
check the returned `version_hash` against the
[current catalog](../../build/server/tests/fixtures/maintained_feature_profiles.json).

`linux_net::sockaddr_in_loopback(port)` takes a host-order `U16` and returns
the selected `linux_net.SockaddrIn` record. The constructor and its
postcondition use the logical port unchanged and the logical IPv4 address
`0x7f000001` (2130706433). The [package layout](../../build/server/linux_net_package.py)
selects `byte_order: "net"` for both `port` and `address` so the stored
address bytes are `127, 0, 0, 1`. The `family` field stores `AF_INET` in
native order. Both reserved words are zero.

`linux_net::sockaddr_in_size()` has the LLMLang result type `U64`.
It queries the selected record layout and guarantees 16 bytes. Callers
of the generated Rust function must handle its `Result`.

The [layout checks](../../build/server/tests/active_linux_net_boundary_e2e.py)
verify the selected record, layout and public contracts. The
[ABI test](../../build/server/tests/sockaddr_target.py) builds this package
at O0 and O3 and compares every byte against C `struct sockaddr_in` for
all 65,536 ports. It binds the port-zero result on loopback and uses
`getsockname` to check the kernel-assigned port and address.

## Rebuild the package

From the repository root, build the
[conformance server](../../docs/server.md#author-a-unified-profile-package)
and run the check with a fresh output directory.

```sh
work=$(mktemp -d)
python3 -B draft/build/server/tests/active_linux_net_boundary_e2e.py \
  draft/build/server/target/conformance/debug/llmlang-server \
  --check-constructor --output "$work/linux-net-verified"
```

The script checks both File and SQLite publication and cold import at O0
and O3. It writes the package under `packages/linux_net` in the output
directory and records the exact version, build inputs and digests in
`replay.json`. Verification timestamps may vary between runs.
