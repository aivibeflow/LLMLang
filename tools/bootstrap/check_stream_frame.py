"""Local storage and setup decisions for original entries 0004, 0005 and 0008."""

from syscall_frame_replay import Frame

NAME = "stream_frame"
PIN = "3be057dae6580a764d52a8687939dc8ea7c1cbe435496a23dc26a3e09bc13019"
# Only the prefix of the current transfer may be exposed. A fully initialized
# backing array is not evidence that any bytes belong to the current read.
CHECKS = {
    "send_extent": (
        "(capacity: I64, produced: I64, sent: I64, released: Bool) -> I64",
        """{ if released == false { return 0; }
        if produced > capacity { return 0; }
        if sent < 0 { return 0; }
        if sent >= produced { return 0; }
        return produced - sent; }""",
        "((not released or produced > capacity or sent < 0 or sent >= produced) and result == 0) or (released and produced <= capacity and sent >= 0 and sent < produced and result == produced - sent and result > 0 and sent + result <= capacity)",
    ),
    "receive_end": (
        "(start: I64, raw: I64, stored: I64, released: Bool) -> I64",
        """{ if released == false { return -1; }
        if raw > 0 { if stored != raw { return -1; } }
        return syscall_example_ops::advance(start,19,raw); }""",
        """((not released or start < 0 or start >= 19 or (raw <= 0 and raw != -4) or raw > 19 - start or (raw > 0 and stored != raw)) and result == -1)
        or (released and start >= 0 and start < 19 and ((raw == -4 and result == start) or (raw > 0 and stored == raw and raw <= 19 - start and result == start + stored and result > start and result <= 19)))""",
    ),
    "copy_open_error": (
        "(input: I64, output: I64, closed_input: Bool) -> I64",
        """{ if input < 0 { if closed_input { return 0; } return input; }
        if output < 0 { if closed_input { return output; } }
        return 0; }""",
        """(input < 0 and not closed_input and result == input) or (input >= 0 and output < 0 and closed_input and result == output) or (((input < 0 and closed_input) or (input >= 0 and (output >= 0 or not closed_input))) and result == 0)""",
    ),
    "endpoint_frame": (
        "(raw: I64, capacity: I32, reported: I32, produced: I32, length_bytes: I32, released: Bool) -> Bool",
        """{ if raw != 0 { return false; }
        if capacity != 16i32 { return false; }
        if reported != 16i32 { return false; }
        if produced != 16i32 { return false; }
        if length_bytes != 4i32 { return false; }
        return released; }""",
        "result == (raw == 0 and capacity == 16 and reported == 16 and produced == 16 and length_bytes == 4 and released)",
    ),
    "loopback_fields": (
        "(family: U16, port: U16, address: U32, padding_first: U32, padding_second: U32) -> Bool",
        """{ if family != 2u16 { return false; }
        if port == 0u16 { return false; }
        if address != 16777343u32 { return false; }
        if padding_first != 0u32 { return false; }
        return padding_second == 0u32; }""",
        "result == (family == 2 and port != 0 and address == 16777343 and padding_first == 0 and padding_second == 0)",
    ),
    "socket_word": (
        "(raw: I64) -> I32",
        """{ if raw < -4095 { return -1i32; }
        if raw > 2147483647 { return -1i32; }
        return raw as I32; }""",
        "((raw < -4095 or raw > 2147483647) and result == -1) or (raw >= -4095 and raw <= 2147483647 and result == raw)",
    ),
    "cleanup_depth": (
        "(listener: I32, client: I32, server: I32) -> I32",
        """{ if listener < 0i32 { return 0i32; }
        if client < 0i32 { if server >= 0i32 { return 0i32; } return 1i32; }
        if client == listener { return 0i32; }
        if server < 0i32 { return 2i32; }
        if server == client { return 0i32; }
        if server == listener { return 0i32; }
        return 3i32; }""",
        """(result >= 0 and result <= 3)
        and ((result == 1) == (listener >= 0 and client < 0 and server < 0))
        and ((result == 2) == (listener >= 0 and client >= 0 and listener != client and server < 0))
        and ((result == 3) == (listener >= 0 and client >= 0 and server >= 0 and listener != client and client != server and listener != server))""",
    ),
}
MUTANTS = (
    ("send_extent", "produced - sent", "capacity - sent"),
    ("receive_end", "stored != raw", "stored < 0"),
    ("copy_open_error", "return output;", "return input;"),
    ("endpoint_frame", "reported != 16i32", "reported < 16i32"),
    ("loopback_fields", "16777343u32", "2130706433u32"),
    ("socket_word", "2147483647", "2147483648"),
    ("cleanup_depth", "server == client", "server == listener"),
)

CHECKS = {k: (sig, body, " ".join(post.split())) for k, (sig, body, post) in CHECKS.items()}
FRAME = Frame(NAME, PIN, "advance", None, CHECKS, MUTANTS)

if __name__ == "__main__":
    FRAME.main()
