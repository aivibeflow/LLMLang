"""Verify local branches in the 0007 caller. No process operation is registered."""

from syscall_frame_replay import Frame

NAME = "child_frame"
PIN = "38690e424cef1d3e7610e7d861b53e94b1074dd0e2d882d81516afce866643e8"


# These numeric inputs describe ordinary returns only. A zero parent_pid
# rejects the wait call. It never denotes a wait4(0, ...) invocation.
CHECKS = {
    "parent_pid": (
        "(child: I64) -> I32",
        """{ if child <= 0 { return 0i32; }
        if child > 2147483647 { return 0i32; }
        return child as I32; }""",
        "((child <= 0 or child > 2147483647) and result == 0) or (child > 0 and child <= 2147483647 and result == child)",
    ),
    "exec_error": (
        "(raw: I64) -> Bool",
        "{ if raw < -4095 { return false; } return raw < 0; }",
        "result == (raw >= -4095 and raw < 0)",
    ),
    "retry_wait": (
        "(waited: I64, released: Bool, still_pending: Bool) -> Bool",
        """{ if waited != -4 { return false; }
        if released == false { return false; }
        return still_pending; }""",
        "result == (waited == -4 and released and still_pending)",
    ),
    "can_decode": (
        "(pid: I32, waited: I64, produced: I32, released: Bool, same_child: Bool) -> Bool",
        """{ if pid <= 0i32 { return false; }
        let expected = pid as I64;
        if waited != expected { return false; }
        if produced != 4i32 { return false; }
        if released == false { return false; }
        return same_child; }""",
        "result == (pid > 0 and waited == pid and produced == 4 and released and same_child)",
    ),
    # The only function taking a status is for the already matched arm.
    "decode_status": (
        "(pid: I32, status: I32) -> I64",
        """{ if pid <= 0i32 { return 1; }
        let child = pid as I64;
        let word = status as I64;
        return syscall_example_ops::wait_result(child, child, word); }""",
        "(result >= 0 and result <= 255) and (((pid <= 0 or status + 4294967296 != quotient(status + 4294967296, 128) * 128) and result == 1) or (pid > 0 and status + 4294967296 == quotient(status + 4294967296, 128) * 128 and result == quotient(status + 4294967296, 256) - quotient(status + 4294967296, 65536) * 256))",
    ),
}
MUTANTS = (
    ("parent_pid", "2147483647", "2147483646"),
    ("exec_error", "raw < 0", "raw <= 0"),
    ("retry_wait", "-4", "-10"),
    ("retry_wait", "return still_pending;", "return true;"),
    ("can_decode", "produced != 4i32", "produced != 2i32"),
    ("can_decode", "return same_child;", "return true;"),
    ("can_decode", "waited != expected", "waited == expected"),
    ("can_decode", "released == false", "released == true"),
)

if __name__ == "__main__":
    Frame(NAME, PIN, "wait_result", "0007", CHECKS, MUTANTS).main()
