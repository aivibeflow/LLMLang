# Linux IPv4 socket address helpers

Import `linux_net` binding version `0.1.2` for Linux x86-64. The TCP echo example uses
`linux_net::sockaddr_in_loopback(port)` and `linux_net::sockaddr_in_size()` in
place of the corresponding `builtin` interfaces.

`sockaddr_in_loopback` takes a host-order `U16` port. It returns an exact
`Structure<linux_net.SockaddrIn>` with a native-order address family, a
network-order port and address, and zero-filled reserved space. The address
constant stores the octets `127, 0, 0, 1` in the target's little-endian `U32`.
The constructor swaps the port's two octets using unsigned quotient and
remainder arithmetic. The function postcondition checks all five fields
and proves that the conversion cannot overflow or divide by zero.

`sockaddr_in_size` uses the resolved C record layout. It returns `U64` directly
with a checked postcondition of 16 bytes. Native code generation checks the
layout's size, alignment, and member offsets. The integration tests compile an
independent C probe and compare the complete address bytes for every port.

[Package publisher](../../build/server/linux_net_package.py) ·
[ABI tests](../../build/server/tests/sockaddr_target.py) ·
[TCP echo](../../examples/0008-syscall-tcp-echo/functions.json)
