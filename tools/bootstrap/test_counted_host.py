"""Build and run the independent Linux x86-64 C11 bootstrap host prototype."""

import os
from pathlib import Path
import platform
import re
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).with_name("host-boundary")
INSPECTION_TIMEOUT = 20


def check_counted_host_process(test, binary):
    payload = b"\x00\xffA\n"

    def run_probe(args, stdout=subprocess.PIPE):
        child = subprocess.run([b"ignored-\xfe", *args], executable=binary,
                               input=payload, stdout=stdout, stderr=subprocess.PIPE, timeout=5)
        return child.returncode, child.stdout, child.stderr

    test.assertEqual(run_probe([]), (47, b"", b""))
    test.assertEqual(run_probe([b"", b"\xffarg"]), (37, payload, b"\x00\xff\n"))
    test.assertEqual(run_probe([b"", b"fail"]), (48, b"", b""))
    with open("/dev/full", "wb") as full:
        test.assertEqual(run_probe([b"", b"\xffarg"], full), (49, None, b""))


@unittest.skipUnless(platform.system() == "Linux" and platform.machine() == "x86_64",
                     "Linux x86-64 host prototype")
class CountedHostTest(unittest.TestCase):
    def test_independent_c11_caller(self):
        with tempfile.TemporaryDirectory() as directory:
            work = Path(directory)
            for level in (0, 3):
                with self.subTest(optimization=level):
                    binary = work / f"host-O{level}"
                    compiler = os.environ.get("CC", "cc")
                    flags = ["-std=c11", "-D_POSIX_C_SOURCE=200809L", "-pedantic-errors",
                             "-Wall", "-Wextra", "-Werror", f"-O{level}"]
                    objects = []
                    for name in ("counted_host", "counted_host_probe"):
                        target = work / f"{name}-O{level}.o"
                        subprocess.run([compiler, *flags, "-c", ROOT / f"{name}.c", "-o", target],
                                       check=True, timeout=15)
                        objects.append(target)
                    unresolved = subprocess.check_output(
                        ["nm", "-u", "-P", objects[0]], text=True, timeout=INSPECTION_TIMEOUT,
                    )
                    self.assertEqual({line.split()[0] for line in unresolved.splitlines()},
                                     {"__errno_location", "llmlang_bootstrap_program",
                                      "read", "strlen", "write"})
                    subprocess.run([compiler, *objects, "-o", binary], check=True, timeout=15)
                    dynamic = subprocess.check_output(
                        ["readelf", "-d", binary], text=True, timeout=INSPECTION_TIMEOUT,
                    )
                    self.assertEqual(re.findall(r"Shared library: \[([^]]+)\]", dynamic),
                                     ["libc.so.6"])

                    check_counted_host_process(self, binary)


if __name__ == "__main__":
    unittest.main()
