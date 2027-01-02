"""Independently recover syscall and return premises directly from the archived debugger rows."""

from hashlib import sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
UINT32 = (1 << 32) - 1
USER_IF = 1 << 9


def register(lines, label):
    """Read one scalar value from the literal debugger text."""
    values = [line.split(":", 1)[1].strip().split(":", 1)[0].split(",", 1)[0]
              for line in lines if line.split(":", 1)[0].strip() == label]
    (value,) = values
    return int(value.replace("_", ""), 16)


def msr(lines):
    """Join the independent EDX:EAX write words and the ECX selector."""
    return [register(lines, "rcx") & UINT32,
            (register(lines, "rdx") & UINT32) << 32 | (register(lines, "rax") & UINT32)]


def check_profile(profile, traces):
    """Recheck direct register effects without importing the original matcher."""
    payload = profile["yield"]
    positive = traces["yield"]["register_lines"]
    negative = traces["no-syscall"]["register_lines"]
    issue = positive["user_before"]
    entry = positive["entry_or_noop"]
    ret = positive["sysret"]
    resumed = positive["user_after"]
    lstar, fmask, star = [msr(positive[name + "_before"]) for name in ("LSTAR", "FMASK", "STAR")]
    assert [lstar[0], fmask[0], star[0]] == [0xc0000082, 0xc0000084, 0xc0000081]
    assert lstar[1] == register(entry, "rip") == profile["linked"]["lstar"]
    assert fmask[1] & USER_IF
    flags = register(issue, "eflags")
    assert flags == register(entry, "r11") == register(ret, "r11") == register(resumed, "eflags")
    assert register(entry, "eflags") == flags & ~fmask[1]
    assert register(entry, "rcx") == register(ret, "rcx") == register(resumed, "rip")
    kernel_cs, star_user = (star[1] >> 32) & 0xfffc, star[1] >> 48
    kernel_ss = kernel_cs + 8
    user_cs = (star_user + 16) | 3
    user_ss = (star_user + 8) | 3
    assert [register(entry, field) for field in ("cs", "ss")] == [kernel_cs, kernel_ss]
    assert [register(resumed, field) for field in ("cs", "ss")] == [user_cs, user_ss]
    assert set(payload["refused_offline_records"]) == {"entry_masked_if", "entry_saved_r11", "return_cs", "lstar_operand"}
    assert traces["yield"]["breakpoint_order"] == [1, 2, 3, 4, 5, 6]
    assert traces["no-syscall"]["breakpoint_order"] == [1, 2, 3, 4, 6]
    for label in ("rcx", "r11", "eflags", "cs", "ss"):
        assert register(negative["user_before"], label) == register(negative["entry_or_noop"], label)
    return {"entry": {"rip": lstar[1], "eflags": flags & ~fmask[1], "cs": kernel_cs, "ss": kernel_ss},
            "return": {"rip": register(resumed, "rip"), "eflags": flags, "cs": user_cs, "ss": user_ss},
            "fmask": fmask[1], "star": star[1], "control_unchanged_fields": 5}


def main():
    """Audit both profile receipts and print the independently derived comparison."""
    data = json.loads((HERE / "evidence.json").read_text())
    assert data["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert data["checker_sha256"] == sha256((HERE / "check.py").read_bytes()).hexdigest()
    traces = json.loads((HERE / "raw-observation.json").read_text())
    results = {profile: check_profile(row, traces[profile]) for profile, row in data["profiles"].items()}
    assert len(results) == 2 and len({json.dumps(value, sort_keys=True) for value in results.values()}) == 1
    print(json.dumps(results, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
