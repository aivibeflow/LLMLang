"""Decoder unit tests only. No compiled workload or observed trace."""
import unittest
from effects import decode


class Decoder(unittest.TestCase):
    def test_descriptor_reuse(self):
        self.assertEqual(decode(r'''fcntl(0, F_DUPFD_CLOEXEC, 3) = 8
read(8, "", 4096) = 0
close(8) = 0
fcntl(2, F_DUPFD_CLOEXEC, 3) = 8
write(8, "\x00\xff", 2) = 2
exit_group(1) = ?'''), [("open", 0), ("read", 0, b"", 4096),
                          ("open", 2), ("write", 2, b"\0\xff", 2), ("exit", 1)])

    def test_unknown_or_truncated(self):
        for line in (r'write(4, "\x00", 1) = 1', r'read(3, "\x00", 4096) = 2',
                     'writev(3, [], 0) = 0', 'read(3, "", 4096) = -1 EINTR'):
            with self.assertRaises(ValueError):
                decode("fcntl(0, F_DUPFD_CLOEXEC, 3) = 3\n" + line)
