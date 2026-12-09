"""Build and run the independent Linux x86-64 C11 bootstrap host prototype."""

import json
from hashlib import sha256
import os
from pathlib import Path
import platform
import subprocess
import tempfile
import unittest

from counted_host_link import (
    LinkRefusal, compiler_profile, declaration, digest, elf_dependencies, inputs_from_link, link, run, verify,
)


ROOT = Path(__file__).with_name("host-boundary")


@unittest.skipUnless(platform.system() == "Linux" and platform.machine() == "x86_64",
                     "Linux x86-64 host prototype")
class CountedHostTest(unittest.TestCase):
    def test_independent_c11_caller(self):
        retained = os.environ.get("LLMLANG_HOST_LINK_EVIDENCE_DIR")
        if retained:
            work = Path(retained).resolve()
            work.mkdir()
        else:
            work = Path(self.enterContext(tempfile.TemporaryDirectory()))
        profile = compiler_profile(os.environ.get("CC", "gcc"))
        for level in (0, 3):
            with self.subTest(optimization=level):
                directory = work / f"O{level}"
                directory.mkdir()
                self.check_level(profile, directory, level)

    def check_level(self, profile, work, level):
        flags = ["-std=c11", "-D_POSIX_C_SOURCE=200809L", "-pedantic-errors",
                 "-Wall", "-Wextra", "-Werror", "-fno-lto", "-fPIE", f"-O{level}"]

        def compile_object(source):
            target = work / f"{source.stem}.o"
            run(profile[0], *flags, "-c", source, "-o", target)
            return target

        host = compile_object(ROOT / "counted_host.c")
        caller = compile_object(ROOT / "counted_host_probe.c")
        unresolved = run("nm", "-u", "-P", host).decode()
        self.assertEqual({line.split()[0] for line in unresolved.splitlines()},
                         {"__errno_location", "llmlang_bootstrap_program", "read", "strlen", "write"})
        archive = work / "libcounted_host.a"
        run("ar", "rcsD", archive, host)
        binary = work / "host"
        declared = declaration(profile, caller, archive)
        actual = link(profile, [caller, archive], binary)
        evidence = verify(profile, binary, actual, declared, archive, host)
        with self.assertRaisesRegex(LinkRefusal, r"missing declared inputs: \[.+counted_host\.o"):
            missing = {host: {"role": "direct_object", "sha256": digest(host)}}
            verify(profile, binary, actual, declared | missing, archive, host)
        self.check_process(binary)

        extra = work / "unexpected.c"
        extra.write_text("int kept_static_call(void) { return 66; }\n", encoding="ascii")
        extra_object = compile_object(extra)
        extra_archive = work / "libunexpected.a"
        run("ar", "rcsD", extra_archive, extra_object)
        control = work / "negative_caller.c"
        control.write_text(
            "#include <stdint.h>\n"
            "extern int kept_static_call(void);\n"
            "int32_t llmlang_bootstrap_program(uint64_t count, char *const *args) {\n"
            "    (void)count; (void)args; return kept_static_call();\n"
            "}\n", encoding="ascii",
        )
        control_caller = compile_object(control)
        control_elf = work / "negative"
        control_declared = declaration(profile, control_caller, archive)
        control_actual = link(profile, [control_caller, archive, extra_archive], control_elf)
        deps = elf_dependencies(control_elf, profile)
        self.assertEqual(deps["needed"], evidence["elf"]["needed"])
        self.assertEqual(subprocess.run([control_elf], timeout=5).returncode, 66)
        with self.assertRaisesRegex(LinkRefusal, r"unexpected link inputs: \[.+libunexpected\.a") as refusal:
            verify(profile, control_elf, control_actual, control_declared, archive, host)
        args, trace, link_map = control_actual
        inputs, members = inputs_from_link(trace, link_map)
        self.assertEqual(inputs, control_declared.keys() | {extra_archive})
        self.assertEqual(members, {(archive, host.name), (extra_archive, extra_object.name)})
        evidence["negative_control"] = {
            "elf": deps, "exit_status": 66, "refusal": str(refusal.exception),
            "link_arguments": args, "extra_archive_sha256": digest(extra_archive),
            "extra_member": {"name": extra_object.name, "sha256": digest(extra_object)},
            "trace_sha256": sha256(trace).hexdigest(),
            "map_sha256": sha256(link_map).hexdigest(),
        }
        (work / "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n", encoding="utf-8")

    def check_process(self, binary):
        payload = b"\x00\xffA\n"

        def run_probe(args, stdout=subprocess.PIPE):
            child = subprocess.run([b"ignored-\xfe", *args], executable=binary,
                                   input=payload, stdout=stdout, stderr=subprocess.PIPE, timeout=5)
            return child.returncode, child.stdout, child.stderr

        self.assertEqual(run_probe([]), (47, b"", b""))
        self.assertEqual(run_probe([b"", b"\xffarg"]), (37, payload, b"\x00\xff\n"))
        self.assertEqual(run_probe([b"", b"fail"]), (48, b"", b""))
        with open("/dev/full", "wb") as full:
            self.assertEqual(run_probe([b"", b"\xffarg"], full), (49, None, b""))


if __name__ == "__main__":
    unittest.main()
