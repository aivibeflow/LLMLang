"""Check SDK-free Clang call-site assembly for the Darwin variadic ABI."""

import argparse
from pathlib import Path
import re
import subprocess


SOURCE = Path(__file__).with_name("fixtures") / "darwin_variadic_abi.c"


def assembly(clang, target):
    return subprocess.check_output([
        clang, f"--target={target}", "-std=c17", "-O2", "-ffreestanding",
        "-fno-optimize-sibling-calls", "-nostdinc", "-S", str(SOURCE), "-o", "-",
    ], text=True, timeout=30)


def call_site(code, label, call):
    match = re.search(rf"^{label}:.*?^\s+{call}$", code, re.MULTILINE | re.DOTALL)
    assert match, (label, call)
    return re.sub(r"[ \t]+", " ", match.group())


def require(code, *patterns):
    for pattern in patterns:
        assert re.search(pattern, code, re.MULTILINE), (pattern, code)


def check_darwin(code):
    # Strip annotated constants and folded frame spills before checking
    # the stores to the outgoing argument area.
    code = re.sub(r";[^\n]*", "", code)
    code = re.sub(r"[ \t]+$", "", code, flags=re.MULTILINE)
    for label, callee, constant in [
        ("open", "open", 416),
        ("fcntl_tail", "fcntl", 17),
    ]:
        site = call_site(code, f"_call_{label}", rf"bl\s+_{callee}")
        require(site, rf"^ mov w(\d+), #{constant}\n str x\1, \[sp(?:, #0)?\]$")
        assert not re.search(r"^ mov [wx]2,", site, re.MULTILINE), site

    empty = call_site(code, "_call_fcntl_empty", r"bl\s+_fcntl")
    require(empty, r"^ mov w0, #3$", r"^ mov w1, #3$")
    assert not re.search(r"^ (?:str|stur|sub sp, sp,)", empty, re.MULTILINE), empty

    floating = call_site(code, "_call_floating", r"bl\s+_floating_prefix")
    require(floating, r"^ fadd s0, s0, s0$", r"^ mov w0, #19$",
            r"^ fcvt d(\d+), s1\n(?:[^\n]*\n)*? str d\1, \[sp(?:, #0)?\]$",
            r"^ mov w(\d+), #23\n str x\1, \[sp, #8\]$")

    spill = call_site(code, "_call_spill", r"bl\s+_spilling_prefix")
    require(spill, *(rf"^ mov w{register}, #{value}$" for register, value in enumerate(range(1, 9))),
            r"^ mov x(\d+), #9\n movk x\1, #10, lsl #32\n str x\1, \[sp(?:, #0)?\]$",
            r"^ mov w(\d+), #72\n mov w(\d+), #71\n stp x\2, x\1, \[sp, #8\]$")


def check_linux(code):
    code = re.sub(r"[ \t]+#[^\n]*", "", code)
    for label, callee, constant in [
        ("open", "open", 416), ("fcntl_tail", "fcntl", 17),
    ]:
        site = call_site(code, f"call_{label}", rf"callq\s+{callee}(?:@PLT)?")
        require(site, rf"^ movl \${constant}, %edx$")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--clang", default="clang")
    args = parser.parse_args()
    print(subprocess.check_output([args.clang, "--version"], text=True).splitlines()[0])
    check_darwin(assembly(args.clang, "arm64-apple-darwin"))
    check_linux(assembly(args.clang, "x86_64-unknown-linux-gnu"))
    print("Darwin call-site assembly and Linux register controls matched")
