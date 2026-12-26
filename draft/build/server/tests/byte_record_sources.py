"""Active byte record inputs derived from the immutable framing sources.

The active inputs state the range checks and loop bounds that archived
callers relied on. Only ordinary LLMLang source is sent to MCP.
"""

import re

from unified_framing_vector_e2e import FRAMING, rows, source


LEVELS = (
    ("d164", "a4a6", "4999", "01cc", "af52", "b137", "a80b", "2746"),
    ("1d23", "445c", "ac88", "4e81", "8506"),
    ("6a0f", "3043"),
    ("7836", "fec6", "b287"),
    ("dcba", "b8c5"),
)
PINS = {}
for level in LEVELS:
    for key in level:
        pin, = (row["implHash"] for row in rows(FRAMING, "functions") if row["implHash"].startswith(key))
        PINS[key] = pin

FAIL = 'return stdlib::to_vec(&b""[..]);'


def windows(body):
    """Check both sides of each decoded window before borrowing it."""
    def guard(match):
        indent, line, buffer, end = match.groups()
        length = f"slice::len({buffer})"
        condition = f"start > {end} || {end} > {length}" if end else f"start > {length}"
        return indent + f"if {condition} {{ {FAIL} }}\n" + indent + line

    return re.sub(r"^( *)([^\n]*?&(\w+)\[start\.\.(\w*)\][^\n]*)$", guard, body, flags=re.M)


def literal(body):
    # A U64 has at most twenty decimal digits. Use counted loops for both
    # passes, skipping leading zeroes except at the final digit.
    body = body.replace("    let mut declaration",
                        f"    if scalar > 4294967295 {{ {FAIL} }}\n    let mut declaration")
    return body[:body.index("    let mut used")] + """    let mut used: USize = 0;
    while used < 20 {
        digits[19 - used] = b'0' + ((magnitude % 10) as U8);
        magnitude = magnitude / 10;
        used += 1;
    }
    let mut writing = false;
    let mut index: USize = 0;
    while index < 20 {
        if writing || digits[index] != b'0' || index == 19 {
            writing = true;
            stdlib::push_value(declaration, digits[index]);
        }
        index += 1;
    }
""" + body[body.rindex("    stdlib::extend_from_slice(declaration"):]


def constant(body):
    body = body.replace("    let name = call", "    if slice::len(record) < 66 || slice::len(fields) < 24 { "
                        + FAIL + " }\n    let name = call")
    for local, packed in (("name", "name"), ("payload", "value")):
        end = f"start + (({packed} as U32) as USize)"
        body = body.replace(f"    let {local} = &record[start..{end}];",
                            f"    let end = {end};\n    let {local} = &record[start..end];")
    body = body[:body.index("    let namespace")] + """    let prefix: USize = if stdlib_enum { 7 } else { 9 };
    if prefix >= slice::len(name) { return stdlib::to_vec(&b""[..]); }
    if (stdlib_enum && &name[..prefix] != b"stdlib.") || (!stdlib_enum && &name[..prefix] != b"syscalls.")
""" + body[body.index("        || !call"):]
    return (body.replace("    let declaration = if stdlib_enum {\n        call",
                         '    let mut declaration = stdlib::to_vec(&b""[..]);\n    if stdlib_enum {\n        declaration = call')
            .replace("payload)\n    } else {\n        call", "payload);\n    } else {\n        declaration = call")
            .replace("payload)\n    };", "payload);\n    }"))


def active(key, pins):
    old, signature, body = source(FRAMING, PINS[key])
    body = body.replace("Usize", "USize")
    for dependency, impl in pins.items():
        body = body.replace(PINS[dependency], impl)
    if key == "4999":
        body = (body.replace("loop {", "while shift < 70 {")
                .replace("if at == length || shift >= 70", "if at >= length")
                .replace("if at == length || input", "if at >= length || input")
                .replace("    if tag & 7 == 2 {", "    if shift >= 70 || at > length { return 0; }\n    if tag & 7 == 2 {"))
    if key == "01cc":
        checks = []
        for j in range(8):
            at = "base" + (f" + {j}" if j else "")
            body = body.replace(f"fields[{at}]", f"fields[index{j}]")
            checks.append(f"    let index{j} = {at};\n    if index{j} >= slice::len(fields) {{ return 0; }}")
        body = body.replace("    let start", "\n".join(checks) + "\n    let start")
    if key == "6a0f":
        body = (body.replace("    let mut binary", "    if slice::len(key) != 64 { return false; }\n    let mut binary")
                .replace("        let nibble", "        if byte < b'0' || byte > b'f' || (byte > b'9' && byte < b'a') "
                         "{ return false; }\n        let nibble")
                .replace("else { byte - b'a' + 10 }", "else { (byte & 15) + 9 }"))
    if key == "af52":
        body = literal(body)
    if key == "b287":
        body = constant(body)
    if key in ("445c", "4e81", "fec6", "dcba", "b287", "b8c5"):
        body = (windows(body)
                .replace("while cursor < slice::len(record) {", "while count < 33 {\n        if cursor >= slice::len(record) { break; }")
                .replace("while cursor < slice::len(enumeration) {", "while count < 17 {\n        if cursor >= slice::len(enumeration) { break; }")
                .replace("    loop {", "    while count < 33 {"))
    if key == "4e81":
        body = body[:body.index("            match variant")] + r'''            if start >= slice::len(variant) { return stdlib::to_vec(&b""[..]); }
            if variant[start] != 5 && variant[start] != 9 { return stdlib::to_vec(&b""[..]); }
            if variant[start] == 5 { stdlib::extend_from_slice(output, b"\"I64\""); }
            else { stdlib::extend_from_slice(output, b"\"U64\""); }
''' + body[body.index('        }\n        stdlib::extend_from_slice(output, b"]}'):]
    if key == "b8c5":
        body = body.replace("    stdlib::extend_from_slice(row, &body[1..", f"    if slice::len(body) < 2 {{ {FAIL} }}\n"
                            "    stdlib::extend_from_slice(row, &body[1..")
    return old, signature.replace("Usize", "USize"), body
