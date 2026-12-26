"""Checked active inputs for the byte helpers used by both dispatchers."""

import re
from unified_framing_vector_e2e import FRAMING, rows, source

PINS = {r["implHash"][:4]: r["implHash"] for r in rows(FRAMING, "functions")}
assert len(PINS) == 55
EMPTY = 'return stdlib::to_vec(&b""[..]);'


def prepare(key, pins):
    row, signature, body = source(FRAMING, PINS[key])
    signature = signature.replace("Usize", "USize")
    body = body.replace("Usize", "USize")
    for dep, pin in pins.items():
        body = body.replace(PINS[dep], pin)
    if key == "55e7":
        body = body.replace("    let mut value", """    let length = slice::len(bytes);
    if length > 10 { return 0; }
    let mut value""").replace("index < slice::len(bytes)", "index < length")
    if key == "eb67":
        body = (body.replace("loop {", "while shift < 21 {")
                .replace("start == length || shift > 14", "start >= length")
                .replace("    if bytes >", "    if shift >= 21 || start > length { return 0; }\n    if bytes >"))
    if key == "51a0":
        body = body.replace("while length < slice::len(bytes) && length <= 128 {",
                            "while length < 129 {\n        if length >= slice::len(bytes) { return 0; }")
    if key == "8d26":
        arms = re.findall(r'([0-9]) => tail == (.*),', body)
        assert len(arms) == 5
        body = body[:body.index("    match profile")] + "    " + " ||\n    ".join(
            f"(profile == {n} && &tail[..] == {literal})" for n, literal in arms) + "\n}"
    if key == "3c7d":
        body = (body.replace("    while index < slice::len(input)", "    let length = slice::len(input);\n    while index < length")
                .replace("        index += 1;\n", "").replace("if !quoted && (byte", "if !(!quoted && (byte")
                .replace(") {\n            continue;\n        }\n        if cursor == slice::len(expected)",
                         ")) {\n        if cursor >= slice::len(expected)")
                .replace("        cursor += 1;", "        cursor += 1;\n        }\n        index += 1;"))
    if key == "af32":
        body = body.replace("material: Vec<u8>", "material")
    if key in ("5afd", "f604"):
        failure = EMPTY if key == "5afd" else "return false;"
        body = body.replace("field: U8", "field: USize").replace("fields, field)", "fields, field as U8)")
        body = body.replace("while field < count", "let limit = count as USize;\n    while field < limit")
        body = body.replace("    let mut data", "    if slice::len(record) < 66 { return false; }\n    let mut data")
        body = body.replace("        stdlib::extend_from_slice(output, &fields[base + 4..base + 8]);",
                            f"""        let low = base + 4;
        let high = base + 8;
        if low > high || high > slice::len(fields) {{ {failure} }}
        stdlib::extend_from_slice(output, &fields[low..high]);""")
        body = body.replace("        stdlib::extend_from_slice(" + ("output" if key == "5afd" else "data") + ", &record[start..start + length]);",
                            f"""        let end = start + length;
        if start > end || end > slice::len(record) {{ {failure} }}
        stdlib::extend_from_slice({"output" if key == "5afd" else "data"}, &record[start..end]);""")
    if key == "c9fc":
        body = (body.replace("    if start == end", "    if start > end || end > slice::len(input) { " + EMPTY + " }\n    if start == end")
                .replace("        return call", "        if start > end || end > slice::len(input) { " + EMPTY + " }\n        output = call")
                .replace("&output[..]);\n    }", "&output[..]);\n        return output;\n    }")
                .replace("    let number =", "    if end >= slice::len(input) { " + EMPTY + " }\n    let next = end + 1;\n    if next > slice::len(input) { " + EMPTY + " }\n    let number =")
                .replace("&input[end + 1..]", "&input[next..]"))
        pos = body.rindex("    call")
        body = body[:pos] + "    let result = " + body[pos:].strip()[:-1].strip() + ";\n    result\n}"
    if key == "c1d6":
        for name in ("format", "payload"):
            body = body.replace(f"    let {name} =", f"    if start > end || end > slice::len(input) {{ {EMPTY} }}\n    let {name} =")
        body = (body.replace("    while i < slice::len(format)", "    let size = slice::len(format);\n    while i < size")
                .replace("    while i < length {", f"""    if length > 1048576 {{ {EMPTY} }}
    let mut block: USize = 0;
    while block < length {{
        let i = block * 3;
        if i >= length {{ break; }}
        if i >= slice::len(payload) {{ {EMPTY} }}
        let next = i + 1;
        let end = i + 2;""")
                .replace("i + 1 < length", "next < length").replace("i + 2 < length", "end < length")
                .replace("payload[i + 1]", "payload[next]").replace("payload[i + 2]", "payload[end]")
                .replace("i += 3;", "block += 1;").replace("    let mut i: USize = 0;\n    let length", "    let length"))
        body = body.replace("alphabet[((first & 3) << 4) | (second >> 4)]", "alphabet[(((first & 3) << 4) | (second >> 4)) & 63]")
        body = body.replace("alphabet[((second & 15) << 2) | (third >> 6)]", "alphabet[(((second & 15) << 2) | (third >> 6)) & 63]")
    if key == "c0c6":
        body = decode_fields(body)
    if key == "df1b":
        body = render_fields(body)
    if key == "46bd":
        body = packed_index(body)
    if key == "9e61":
        body = locate(body)
    if key == "8656":
        body = labels(body)
    if key == "c1b4":
        body = decompress(body)
    if key in RENDERERS:
        body = schema(body)
    return row, signature, body


RENDERERS = ("877d", "a81e", "0fbb", "6ec7", "e2c7", "511e", "9702", "f899", "8004", "f3e6")


def schema(body):
    """Column arrays keep the table order and aliases. Bound each scan by consumed bytes."""
    triples = re.findall(r"\((\d+)_u8, (\d+)_u8, (\d+)_u8\)", body)
    names = re.findall(r'&b"([a-z0-9_]*)"\[\.\.\]', body[body.index("let names"):body.index("let mut accounted")])
    assert triples and len(triples) == len(names)
    # Lengths and IDs are independent. Repeated names share an ID even
    # when they occupy distinct ranges of the concatenated byte table.
    def table(items):
        return "[" + ", ".join(str(v) + "_u8" for v in items) + "]"
    keys, kinds, modes = zip(*triples)
    offsets = [0]
    for name in names:
        offsets.append(offsets[-1] + len(name))
    assert offsets[-1] <= 255
    body = body[:body.index("    let widths")] + f"""    let widths = {table(keys)};
    let kinds = {table(kinds)};
    let modes = {table(modes)};
    let names = b"{''.join(names) or '_'}";
    let offsets = {table(offsets)};
    let ids = {table(names.index(name) + 1 for name in names)};
    let size = slice::len(widths);
    let limit = slice::len(input);
""" + body[body.index("    let mut accounted"):]
    body = body.replace('let mut last = &b""[..];', 'let mut last: U8 = 0;')
    body = body[:body.index("    while item")] + f"""    while item < size {{
        let key = widths[item];
        let kind = kinds[item];
        let mode = modes[item];
        let id = ids[item];
        let lo = offsets[item] as USize;
        let hi = offsets[item + 1] as USize;
        if lo > hi || hi > slice::len(names) {{ {EMPTY} }}
        let name = &names[lo..hi];
""" + body[body.index("        let mut cursor"):]
    body = body.replace("last == name", "last == id").replace("last = name", "last = id")
    body = body.replace("        while cursor < slice::len(input) && mode != 5 {", """        let mut scan: USize = 0;
        while scan < limit {
            if cursor >= limit || mode == 5 { break; }""")
    body = body.replace("            if tag == key {", f"""            if cursor >= end || start > end || end > slice::len(input) {{ {EMPTY} }}
            if tag == key {{
                if accounted > 32768 {{ {EMPTY} }}""")
    body = body.replace("                count += 1;", f"""                if count >= 32768 {{ {EMPTY} }}
                count += 1;""").replace("            cursor = end;", "            cursor = end;\n            scan += 1;")
    # Dispatch on disjoint immutable tags. Separate guards avoid increasing
    # the semantic nesting depth for every additional nested renderer.
    known = re.findall(r"^                    (\d+) => \{ output =", body, re.M)
    invalid = "kind > 6" + "".join(" && kind != " + n for n in known)
    body = body.replace("                match kind {\n                    0 => {", "                if kind == 0 {")
    for arm in ("1 | 2 | 3", "4", "5 | 6"):
        condition = " || ".join("kind == " + n for n in arm.split(" | "))
        body = body.replace(f"                    {arm} => {{", f"                if {condition} {{")
    body = re.sub(r'                    (\d+) => (\{ output = .*? \}),', r'                if kind == \1 \2', body)
    body = body.replace("                    _ => " + EMPTY[:-1] + ",\n                }", "                if " + invalid + " { " + EMPTY + " }")
    body = body.replace("                        let numeric =", f"""                        let begin = cursor + 1;
                        if begin > end {{ {EMPTY} }}
                        let numeric =""").replace("&input[cursor + 1..end]", "&input[begin..end]")
    body = body.replace('stdlib::extend_from_slice(output, if numeric == 0 { &b"false"[..] } else { &b"true"[..] });',
                        'if numeric == 0 { stdlib::extend_from_slice(output, b"false"); } else { stdlib::extend_from_slice(output, b"true"); }')
    body = body.replace("                        while index < slice::len(bytes) {", """                        let length = slice::len(bytes);
                        let mut group: USize = 0;
                        while group < length {
                            if index >= length { break; }""")
    body = body.replace("                            loop {", "                            while shift < 35 {")
    body = body.replace("index == slice::len(bytes) || shift >= 35", "index >= slice::len(bytes)")
    body = body.replace("                                shift += 7;\n                            }", f"""                                shift += 7;
                            }}
                            if shift >= 35 {{ {EMPTY} }}""")
    body = body.replace("                        }\n                        if index == 0", "                            group += 1;\n                        }\n                        if index == 0")
    a = body.index("                match mode")
    b = body.index("                }", a)
    body = body[:a] + r'''                if mode == 2 { stdlib::extend_from_slice(output, b"[]"); }
                else if mode == 4 { stdlib::push_value(output, b'0'); }
                else { stdlib::extend_from_slice(output, b"\"recorded\""); }
''' + body[b+18:]
    return body


def labels(body):
    body = body.replace("    let prefix =", "    if slice::len(labels) < 322 { return false; }\n    let prefix =")
    body = body.replace("length < cursor", "cursor > length")
    for word in ("name", "version"):
        body = body.replace(f"if {word}_length == 0", f"if {word}_length == 0 || {word}_length > 128")
        body = body.replace(f"        labels[{1 if word == 'name' else 130} + byte] = input[{word}_start + byte];",
                            f"""        let at = {word}_start + byte;
        if at >= length {{ return false; }}
        labels[{1 if word == 'name' else 130} + byte] = input[at];""")
    body = body.replace("length < next", "cursor > next || next > length")
    body = body.replace("    cursor = next;", "    cursor = next;\n    if cursor > length { return false; }")
    body = body.replace("    if length != next", """    let limit = next + 64;
    if cursor > next || next > limit || limit > length { return false; }
    if next > length { return false; }
    if length != next""").replace("&input[next + 64..]", "&input[limit..]")
    body = body.replace("&input[next..next + 64];", "&input[next..limit];\n    if slice::len(declared) != 64 { return false; }")
    return body.replace("expected != declared", "&expected[..] != &declared[..]")


def decompress(body):
    # A sequence consumes a token. Each length extension consumes a byte.
    # Keep the overlap copy ordered and recheck the evolving destination.
    body = body.replace("    while cursor < input_length {", """    let mut sequence: USize = 0;
    while sequence < input_length {
        if cursor >= input_length { return false; }""")
    body = body.replace("        matched = true;", "        matched = true;\n        sequence += 1;")
    body = body.replace("            loop {", "            let mut extension: USize = 0;\n            while extension < input_length {")
    body = body.replace("                if cursor == input_length", "                if cursor >= input_length")
    body = body.replace("                if extra != 255 {\n                    break;\n                }",
                        "                if extra != 255 { break; }\n                extension += 1;")
    for name in ("literals", "length"):
        body = body.replace(f"                {name} += extra;", f"""                if {name} > 1048576 || written > output_length {{ return false; }}
                {name} += extra;""")
    body = body.replace("        if literals > input_length", """        if cursor > input_length || written > output_length { return false; }
        if literals > input_length""")
    body = body.replace("        while literal < literals {", """        let literal_limit = literals;
        while literal < literal_limit {
            if cursor >= input_length || written >= output_length { return false; }""")
    body = body.replace("        if input_length - cursor", """        if cursor > input_length || written > output_length { return false; }
        if input_length - cursor""")
    body = body.replace("        let distance =", """        let next = cursor + 1;
        if cursor >= input_length || next >= input_length { return false; }
        let distance =""").replace("block[cursor + 1]", "block[next]")
    body = body.replace("        if length > output_length - written {\n            return", """        if written > output_length { return false; }
        if length > output_length - written {
            return""")
    body = body.replace("        while copied < length {", """        let match_limit = length;
        while copied < match_limit {
            if distance > written || written >= output_length { return false; }
            let from = written - distance;
            if from >= output_length { return false; }""").replace("output[written - distance]", "output[from]")
    return body


def locate(body):
    # The two comparisons read the same exact shared comparator and bytes.
    compare, = re.findall(r'let ordering = (call\(.*\));', body)
    compare = compare.replace("base + 32", "end")
    body = body.replace("    while low < high {", """    let mut step: USize = 0;
    while step < 64 {
        if low >= high { break; }
        if high > slice::len(entries) / 41 || low >= high { return false; }""")
    body = body.replace("        let base = mid * 41;", """        if mid >= slice::len(entries) / 41 { return false; }
        let base = mid * 41;
        let end = base + 32;
        let flag = base + 40;
        if base > end || end > slice::len(entries) || flag >= slice::len(entries) { return false; }""")
    body = re.sub(r"        let ordering = .*;\n", "", body).replace("ordering <", compare + " <").replace("ordering >", compare + " >")
    body = body.replace("entries[base + 40]", "entries[flag]")
    body = body.replace("                recorded |= (entries[base + 32 + byte]", """                let at = base + 32 + byte;
                if at >= slice::len(entries) { return false; }
                recorded |= (entries[at]""")
    body = body.replace("            entries[flag] = 1;", """            if flag >= slice::len(entries) { return false; }
            entries[flag] = 1;""")
    return body.replace("    }\n    false", "        step += 1;\n    }\n    false")


def packed_index(body):
    compare, = re.findall(r'&& (call\(.*\)) >= 0', body)
    compare = compare.replace("base - 41..base - 9", "previous..stop").replace("base..base + 32", "base..after")
    return body[:body.index("    while cursor")] + r'''    let mut scan: USize = 0;
    while scan < end {
        if cursor >= end { break; }
        if cursor >= end || count >= slice::len(entries) / 41 { return 0; }
        let quote = cursor + 65;
        let colon = cursor + 66;
        if cursor >= length || quote >= length || colon >= length || end - cursor < 68
            || input[cursor] != b'"' || input[quote] != b'"' || input[colon] != b':' { return 0; }
        let base = count * 41;
        let mut digit: USize = 0;
        while digit < 64 {
            if cursor >= length { return 0; }
            let at = cursor + 1 + digit;
            let dest = base + digit / 2;
            if at >= length || dest >= slice::len(entries) { return 0; }
            let byte = input[at];
            if byte < b'0' || byte > b'f' || (byte > b'9' && byte < b'a') { return 0; }
            let nibble = if byte <= b'9' { byte - b'0' } else { (byte & 15) + 9 };
            if digit % 2 == 0 { entries[dest] = nibble << 4; }
            else { entries[dest] |= nibble; }
            digit += 1;
        }
        if count != 0 {
            if base < 41 { return 0; }
            let previous = base - 41;
            let stop = base - 9;
            let after = base + 32;
            if previous > stop || stop > slice::len(entries) || base > after || after > slice::len(entries) { return 0; }
            if ''' + compare + r''' >= 0 { return 0; }
        }
        cursor += 67;
        if cursor >= length || input[cursor] < b'1' || input[cursor] > b'9' { return 0; }
        let mut offset: U64 = 0;
        let mut digits: USize = 0;
        while digits < 21 {
            if cursor >= end { break; }
            if cursor >= length { return 0; }
            let current = input[cursor];
            if current < b'0' || current > b'9' { break; }
            if current < b'0' || current > b'9' { return 0; }
            let value = (current - b'0') as U64;
            if offset > 1844674407370955160 {
                if offset > 1844674407370955161 || value > 5 { return 0; }
                offset = 18446744073709551610_u64 + value;
            } else {
                offset = offset * 10 + value;
            }
            cursor += 1;
            digits += 1;
        }
        if offset < 8 { return 0; }
        let mut byte: USize = 0;
        while byte < 8 {
            let at = base + 32 + byte;
            if at >= slice::len(entries) { return 0; }
            entries[at] = (offset >> (byte * 8)) as U8;
            byte += 1;
        }
        let flag = base + 40;
        if flag >= slice::len(entries) { return 0; }
        entries[flag] = 0;
        if count >= slice::len(entries) / 41 { return 0; }
        count += 1;
        if cursor < end {
            if cursor >= length || input[cursor] != b',' || cursor + 1 == end { return 0; }
            cursor += 1;
        }
        scan += 1;
    }
    if count >= 18446744073709551615_usize { return 0; }
    count + 1
}'''


def column(name, values, word="u8"):
    return "    let " + name + " = [" + ", ".join(f"{n}_{word}" for n in values) + "];\n"


def layouts(body, kind):
    """Keep ordered guards from the declaration. Use one bounded slice per layout."""
    tables = {name: [int(n) for n in re.findall(r"\b(\d+)(?:_u8)?\b", entries)]
              for name, entries in re.findall(r"let (\w+_" + kind + r") = \[(.*?)\];", body)}
    names = {name: re.findall(r'&b"([a-z_]+)"', entries)
             for name, entries in re.findall(r"let (\w+_names) = \[(.*?)\];", body, re.S)}
    match = body.split("let " + kind + " = match mode {")[1].split("};")[0]
    data, labels, guards = [], [], []
    for line in match.strip().splitlines():
        condition, result = line.strip().split(" => ")
        cases, _, guard = condition.partition(" if ")
        test = " || ".join(f"mode == {n}" for n in cases.split(" | ")) if cases != "_" else "true"
        if guard:
            test = "(" + test + ") && " + guard
        if result == "return false,":
            continue
        key = result[1:].split("[")[0]
        entries = tables[key]
        guards.append((test, len(data), len(entries)))
        data.extend(entries)
        if kind == "order":
            name = key.replace("_order", "_names").replace("portable_structure_", "structure_binding_").replace("certificate_", "run_")
            labels.extend(names[name][field] for field in entries)
    code = column(kind, data)
    if labels:
        offsets = [0]
        for label in labels:
            offsets.append(offsets[-1] + len(label))
        code += column("offsets", offsets, "u32")
        code += f'    let names = b"{"".join(labels)}";\n'
    code += "    let mut base_index: USize = 0;\n    let mut width: USize = 0;\n"
    # Iterate in reverse so the first matching source arm wins.
    for test, start, size in reversed(guards):
        code += f"    if {test} {{ base_index = {start}; width = {size}; }}\n"
    fail = "return false;" if kind == "keys" else EMPTY
    code += f"""    if width == 0 || width > 6 || base_index >= {len(data)} {{ {fail} }}
    let count = width;
"""
    return code


def render_fields(body):
    code = """{
    let body = (mode == 14 || mode == 17) && slice::len(record) >= 84 && &record[68..84] == b"body_conformance";
    let public = mode == 17 && slice::len(record) >= 85 && &record[68..85] == b"public_refinement";
    if mode == 8 && slice::len(fields) < 29 { return stdlib::to_vec(&b""[..]); }
    if mode == 18 && slice::len(fields) < 47 { return stdlib::to_vec(&b""[..]); }
    let portable = slice::len(fields) >= 29 && fields[28] == 0;
    let certificate = mode == 18 && slice::len(fields) >= 47 && (fields[44] != 0 || fields[45] != 0 || fields[46] != 0);
""" + layouts(body, "order").replace("fields[28] == 0", "portable")
    rest = body[body.index("    let hex ="):]
    rest = rest.replace("material: Vec<u8>", "material").replace("    let count = slice::len(order);", "")
    a = rest.index("        let field =")
    b = rest.index("        if wrote")
    rest = rest[:a] + f"""        if base_index >= slice::len(order) {{ {EMPTY} }}
        let position = base_index + item;
        if position >= slice::len(order) {{ {EMPTY} }}
        let field = order[position] as USize;
        if !omit_key || field != 0 {{
""" + rest[b:]
    rest = rest.replace("        stdlib::extend_from_slice(material, names[field]);", f"""        let lo = offsets[position] as USize;
        let hi = offsets[position + 1] as USize;
        if lo > hi || hi > slice::len(names) {{ {EMPTY} }}
        stdlib::extend_from_slice(material, &names[lo..hi]);""")
    rest = rest.replace("            start |= (fields[base + part]", f"""            let low = base + part;
            let high = base + 4 + part;
            if low >= slice::len(fields) || high >= slice::len(fields) {{ {EMPTY} }}
            start |= (fields[low]""").replace("fields[base + 4 + part]", "fields[high]")
    rest = rest.replace("        let end = start + length;", f"""        if start > 4294967295 || length > 4294967295 {{ {EMPTY} }}
        let end = start + length;
        if start > end || end > slice::len(record) {{ {EMPTY} }}""")
    rest = rest.replace("            item += 1;\n            continue;\n        }\n        if mode == 16", "        } else if mode == 16")
    rest = rest.replace("            item += 1;\n            continue;\n        }\n        stdlib::push_value", "        } else {\n        stdlib::push_value")
    rest = rest.replace("            let byte = record[start];", f"""            if start >= slice::len(record) {{ {EMPTY} }}
            let byte = record[start];""")
    rest = rest.replace("            match byte {\n", "")
    rest = re.sub(r"^                (.*?) => (stdlib::extend_from_slice\(material, .*?\)),", r"            else if byte == \1 { \2; }", rest, flags=re.M)
    rest = rest.replace("            else if byte == 8", "            if byte == 8")
    rest = rest.replace("                0..=31 => {", "            else if byte <= 31 {")
    rest = rest.replace("                _ => stdlib::push_value(material, byte),\n            }", "            else { stdlib::push_value(material, byte); }")
    rest = rest.replace("        item += 1;", "        }\n        }\n        item += 1;")
    rest = rest.replace("else if byte == ", "if byte == ")
    rest = rest.replace("else if byte <= 31", "if byte <= 31 && byte != 8 && byte != 9 && byte != 10 && byte != 12 && byte != 13")
    rest = rest.replace("else { stdlib::push_value(material, byte); }",
                        "if byte > 31 && byte != 34 && byte != 92 { stdlib::push_value(material, byte); }")
    return code + rest


def decode_fields(body):
    declarations = body[body.index("    let body ="):body.index("    let run_keys =")]
    rest = body[body.index("    let limit ="):]
    rest = rest.replace("    let count = slice::len(keys);", "")
    rest = rest.replace("    if mode == 18 {", "    if mode == 18 {\n        if slice::len(fields) < 48 { return false; }")
    rest = rest.replace("    if mode == 8 {\n        let mut byte", "    if mode == 8 {\n        if slice::len(fields) < 40 { return false; }\n        let mut byte")
    rest = rest.replace("        if cursor == limit || record[cursor] != keys[field]", """        if base_index >= slice::len(keys) { return false; }
        let key = base_index + field;
        if key >= slice::len(keys) || cursor >= limit || record[cursor] != keys[key]""")
    rest = rest.replace("        loop {\n            if cursor == limit || shift > 14", "        while shift < 21 {\n            if cursor >= limit")
    rest = rest.replace("        if length > limit - cursor", """        if shift >= 21 || cursor > limit || length > 1048576 { return false; }
        if length > limit - cursor""")
    rest = rest.replace("        let mut start = cursor;", """        if cursor > end || end > limit { return false; }
        let mut start = cursor;""")
    rest = rest.replace("            if length < 3", """            let next = cursor + 1;
            if cursor >= limit || next >= limit || length < 3""")
    rest = rest.replace("record[cursor + 1]", "record[next]").replace("length -= 2;", "length = length - 2;")
    rest = rest.replace("        let hash =", """        if start > end || end > limit || start > 1048576 { return false; }
        let hash =""")
    rest = rest.replace("                if length <= 7", """                let prefix = start + 7;
                if start > prefix || prefix > limit || length <= 7""")
    rest = rest.replace("&record[start..start + 7]", "&record[start..prefix]")
    rest = rest.replace("                while at < end {", "                while at < end {\n                    if at >= limit { return false; }")
    rest = rest.replace("                let byte = record[index];", "                if index >= limit { return false; }\n                let byte = record[index];")
    rest = rest.replace("                if length == 0 || length > 39", "                if cursor >= limit || length == 0 || length > 39")
    # Decimal strings of equal width have the same numeric and lexicographic
    # order. Check the full U128 maximum without reducing it to a U64.
    i = rest.index("                let mut timestamp")
    j = rest.index("            }\n        }\n\n        // Preserve", i)
    rest = rest[:i] + '''                let maximum = b"340282366920938463463374607431768211455";
                let mut smaller = false;
                let mut digit: USize = 0;
                while index < end {
                    if index >= limit || digit >= 39 { return false; }
                    let byte = record[index];
                    if byte < b'0' || byte > b'9' { return false; }
                    if length == 39 && !smaller {
                        if byte > maximum[digit] { return false; }
                        if byte < maximum[digit] { smaller = true; }
                    }
                    digit += 1;
                    index += 1;
                }
''' + rest[j:]
    rest = rest.replace("            fields[base + part] =", """            let low = base + part;
            let high = base + 4 + part;
            if low >= slice::len(fields) || high >= slice::len(fields) { return false; }
            fields[low] =""").replace("fields[base + 4 + part]", "fields[high]")
    rest = rest.replace("at > start + 7", "at > prefix")
    return "{\n" + declarations + layouts(body, "keys") + rest
