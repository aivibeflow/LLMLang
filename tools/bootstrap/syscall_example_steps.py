"""Pure scalar decisions extracted from Linux syscall examples 0004–0008."""

import regenerate_linux_io as io

PACKAGE = "syscall_example_ops"
# These functions take observations, never descriptors or pointers. No result
# here authorizes a load, store, descriptor close, syscall or continuation.
STEPS = {
    "read_window": (
        "(count: I64, capacity: I64) -> I64",
        """{ if capacity <= 0 { return -1; }
if count == -4 { return -4; }
if count < 0 { return -1; }
if count > capacity { return -1; }
return count; }""",
        "(capacity > 0 and count == -4 and result == -4) or (capacity > 0 and count >= 0 and count <= capacity and result == count) or ((capacity <= 0 or (count < 0 and count != -4) or count > capacity) and result == -1)",
    ),
    "pipe_exchange": (
        "(initial: I64, written: I64, ready: I64, events: I64, count: I64, byte: I64) -> Bool",
        """{ if initial != 0 { return false; }
if written != 1 { return false; }
if ready != 1 { return false; }
if events - (events / 2) * 2 == 0 { return false; }
if count != 1 { return false; }
return byte == 120; }""",
        "result == (initial == 0 and written == 1 and ready == 1 and events != quotient(events, 2) * 2 and count == 1 and byte == 120)",
    ),
    "diagnostic_errno": (
        "(raw: I64) -> I64",
        "{ if raw < -4095 { return 0; } if raw < 0 { return 0 - raw; } return 0; }",
        "(raw >= -4095 and raw < 0 and result + raw == 0) or ((raw < -4095 or raw >= 0) and result == 0)",
    ),
    "copy_result": (
        "(transfer: I64, output_closed: I64, input_closed: I64) -> I64",
        "{ if transfer != 0 { return transfer; } if output_closed < 0 { return output_closed; } return input_closed; }",
        "(transfer != 0 and result == transfer) or (transfer == 0 and output_closed < 0 and result == output_closed) or (transfer == 0 and output_closed >= 0 and result == input_closed)",
    ),
    "advance": (
        "(sent: I64, limit: I64, count: I64) -> I64",
        """{ if sent < 0 { return -1; }
if sent >= limit { return -1; }
if count == -4 { return sent; }
if count <= 0 { return -1; }
if count > limit - sent { return -1; }
return sent + count; }""",
        """((sent < 0 or sent >= limit) and result == -1) or (sent >= 0 and sent < limit and ((count == -4 and result == sent) or (((count != -4 and count <= 0) or count > limit - sent) and result == -1) or (count > 0 and count <= limit - sent and result == sent + count and result > sent and result <= limit)))""",
    ),
    "pipe_result": (
        "(passed: Bool, output_closed: I64, input_closed: I64) -> I64",
        "{ if passed { if output_closed == 0 { if input_closed == 0 { return 0; } } } return 1; }",
        "(passed and output_closed == 0 and input_closed == 0 and result == 0) or ((not passed or output_closed != 0 or input_closed != 0) and result == 1)",
    ),
    "wait_result": (
        "(child: I64, waited: I64, status: I64) -> I64",
        """{ if waited == -4 { return -1; }
if child <= 0 { return 1; }
if waited != child { return 1; }
if status < -2147483648 { return 1; }
if status > 2147483647 { return 1; }
let word = status + 4294967296;
if word - (word / 128) * 128 != 0 { return 1; }
return (word / 256) - (word / 65536) * 256; }""",
        "(waited == -4 and result == -1) or (waited != -4 and (((child <= 0 or waited != child or status < -2147483648 or status > 2147483647 or status + 4294967296 != (quotient(status + 4294967296, 128)) * 128) and result == 1) or (child > 0 and waited == child and status >= -2147483648 and status <= 2147483647 and status + 4294967296 == (quotient(status + 4294967296, 128)) * 128 and result == quotient(status + 4294967296, 256) - (quotient(status + 4294967296, 65536)) * 256)))",
    ),
    "tcp_result": (
        "(exchanged: Bool, server: I64, client: I64, listener: I64) -> I64",
        "{ if server < 0 { return 1; } if client < 0 { return 1; } if listener < 0 { return 1; } if exchanged { return 0; } return 1; }",
        "(exchanged and server >= 0 and client >= 0 and listener >= 0 and result == 0) or ((not exchanged or server < 0 or client < 0 or listener < 0) and result == 1)",
    ),
}


def operations(name):
    sig, source, predicate = STEPS[name]
    rule = dict(io.PLAIN, id=name + "_rules", rules=[dict(kind="ensures", predicate=predicate)])
    fn, api, bind = io.public_function(PACKAGE, name, sig, source)
    fn["provided_contract"] = api["public_contract"] = io.local(rule["id"])
    return [rule, fn, api, bind]
