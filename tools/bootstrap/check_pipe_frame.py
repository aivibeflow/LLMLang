"""Author the local 0006 frame predicates. No syscall authority is issued."""

from syscall_frame_replay import Frame

NAME = "pipe_frame"
PIN = "927a82b24b237b9dbf145595bbfd8fc35d4323c1a503f0993e03df4743b00ceb"

# Prefix and release are *premises* supplied by a future checked boundary.
# The array itself starts fully initialized, including on failure.
CHECKS = {
    "pair_prefix": (
        "(raw: I64, produced: I32, released: Bool) -> Bool",
        """{ if raw != 0 { return false; }
        if produced != 8i32 { return false; }
        return released; }""",
        "result == (raw == 0 and produced == 8 and released)",
    ),
    "pair_fields": (
        "(reader: I32, writer: I32) -> Bool",
        """{ if reader < 0i32 { return false; }
        if writer < 0i32 { return false; }
        return reader != writer; }""",
        "result == (reader >= 0 and writer >= 0 and reader != writer)",
    ),
    "poll_frame": (
        "(reader: I32, fd: I32, events: I16, offset: I32, extent: I32, released: Bool) -> Bool",
        """{ if reader < 0i32 { return false; }
        if fd != reader { return false; }
        if events != 1i16 { return false; }
        if offset != 6i32 { return false; }
        if extent != 2i32 { return false; }
        return released; }""",
        "result == (reader >= 0 and fd == reader and events == 1 and offset == 6 and extent == 2 and released)",
    ),
    "poll_continue": (
        "(second: Bool, timeout: I32, raw: I64, revents: I16) -> Bool",
        """{ if second {
            if timeout != 1000i32 { return false; }
            if raw != 1 { return false; }
            return revents - (revents / 2i16) * 2i16 != 0i16;
        }
        if timeout != 10i32 { return false; }
        if raw != 0 { return false; }
        return revents == 0i16; }""",
        "result == ((second and timeout == 1000 and raw == 1 and revents != quotient(revents, 2) * 2) or (not second and timeout == 10 and raw == 0 and revents == 0))",
    ),
    "finish": (
        "(created: I64, passed: Bool, output: I64, input: I64) -> I64",
        """{ if created != 0 { return 1; }
        return syscall_example_ops::pipe_result(passed, output, input); }""",
        "((result == 0) == (created == 0 and passed and output == 0 and input == 0)) and (result == 0 or result == 1)",
    ),
}


MUTANTS = (
    ("pair_prefix", "8i32", "4i32"),
    ("pair_fields", "reader != writer", "reader == writer"),
    ("poll_frame", "6i32", "4i32"),
    ("poll_continue", "1000i32", "10i32"),
    ("poll_continue", "raw != 1", "raw == -4 { return true; } if raw != 1"),
    ("poll_frame", "return released;", "return true;"),
)

if __name__ == "__main__":
    Frame(NAME, PIN, "pipe_result", "0006", CHECKS, MUTANTS).main()
