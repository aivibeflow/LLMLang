{
    let used = slice::len(input);
    if slice::len(links) != 192 { return stdlib::to_vec(b""); }
    let args = [&b""[..], &b""[..], &b""[..], &links[..64], &links[64..128], &links[128..192]];

    let mut starts = [0 as Usize; 8];
    let mut ends = [0 as Usize; 8];
    let mut field: Usize = 0;
    let mut at: Usize = 0;
    while field < 8 {
        if used - at < 4 { return stdlib::to_vec(b""); }
        let size = (input[at] as Usize) + 256 * (input[at + 1] as Usize)
                   + 65536 * (input[at + 2] as Usize) + 16777216 * (input[at + 3] as Usize);
        at += 4;
        if size > used - at { return stdlib::to_vec(b""); }
        starts[field] = at;
        at += size;
        ends[field] = at;
        field += 1;
    }
    if at != used || &input[starts[0]..ends[0]] != &args[3][..]
        || &input[starts[2]..ends[2]] != &args[4][..]
        || &input[starts[3]..ends[3]] != &args[5][..]
        || starts[4] != ends[4] || starts[5] != ends[5]
        || &input[starts[6]..ends[6]] != &args[5][..]
        || &input[starts[7]..ends[7]] != b"(input: ByteSlice, source_signature: ByteSlice, implementation: ByteSlice, signature: ByteSlice, links: ByteSlice, full: Bool) -> ByteVec" {
        return stdlib::to_vec(b"");
    }
    let source = &input[starts[1]..ends[1]];
    let length = slice::len(source);
    let mut output = stdlib::to_vec(b"fn llmlang_source_");
    stdlib::extend_from_slice(output, &input[starts[0]..ends[0]]);
    stdlib::extend_from_slice(output, b" (input : & [u8] , source_signature : & [u8] , implementation : & [u8] , signature : & [u8] , links : & [u8] , full : bool) -> Vec < u8 > ");
    let mut stack = [0_u8; 64];
    let mut depth: Usize = 0;
    let mut cursor: Usize = 0;
    let mut space = false;
    let mut call_depth: Usize = 0;
    let mut root = false;
    let calls = [&b"stdlib::to_vec("[..], &b"stdlib::extend_from_slice("[..], &b"slice::len("[..]];
    let targets = [&b"llmlang_source_5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832 (& ("[..], &b"llmlang_source_729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1 (& mut (output) , & ("[..],
                   &b"< [_] > :: len (& ("[..]];
    while cursor < length {
        let byte = source[cursor];
        if byte == 32 || byte == 9 || byte == 10 || byte == 13 { cursor += 1; continue; }
        if root && depth == 0 { return stdlib::to_vec(b""); }
        if !root && byte != b'{' { return stdlib::to_vec(b""); }
        root = true;
        let mut which: Usize = 0;
        while which < 3 {
            let prefix = calls[which];
            let width = slice::len(prefix);
            if width <= length - cursor && &source[cursor..cursor + width] == prefix { break; }
            which += 1;
        }
        if which < 3 {
            if call_depth != 0 || depth == 64 { return stdlib::to_vec(b""); }
            if space { stdlib::extend_from_slice(output, b" "); }
            stdlib::extend_from_slice(output, targets[which]);
            cursor += slice::len(calls[which]);
            if which == 1 {
                if length - cursor < 7 || &source[cursor..cursor + 7] != b"output," { return stdlib::to_vec(b""); }
                cursor += 7;
            }
            stack[depth] = b')';
            depth += 1;
            call_depth = depth;
            space = false;
            continue;
        }
        let start = cursor;
        cursor += 1;
        let quote = if byte == b'b' && cursor < length && (source[cursor] == 34 || source[cursor] == 39) {
            let marker = source[cursor];
            cursor += 1;
            marker
        } else { 0_u8 };
        if quote != 0 {
            while cursor < length && source[cursor] != quote {
                if source[cursor] == b'\\' {
                    cursor += 1;
                    if cursor == length { return stdlib::to_vec(b""); }
                }
                cursor += 1;
            }
            if cursor == length { return stdlib::to_vec(b""); }
            cursor += 1;
        } else if (byte >= b'a' && byte <= b'z') || (byte >= b'A' && byte <= b'Z')
               || (byte >= b'0' && byte <= b'9') || byte == b'_' {
            while cursor < length {
                let next = source[cursor];
                if !((next >= b'a' && next <= b'z') || (next >= b'A' && next <= b'Z')
                    || (next >= b'0' && next <= b'9') || next == b'_') { break; }
                cursor += 1;
            }
        } else if cursor < length && ((byte == b'.' && source[cursor] == b'.')
              || (byte == b'&' && source[cursor] == b'&') || (byte == b'|' && source[cursor] == b'|')
              || ((byte == b'=' || byte == b'!' || byte == b'<' || byte == b'>' || byte == b'+')
                  && source[cursor] == b'=') || (byte == b'=' && source[cursor] == b'>')) {
            cursor += 1;
        } else if byte != b'{' && byte != b'}' && byte != b'(' && byte != b')'
                 && byte != b'[' && byte != b']' && byte != b',' && byte != b';'
                 && byte != b':' && byte != b'=' && byte != b'!' && byte != b'&'
                 && byte != b'+' && byte != b'-' && byte != b'<' && byte != b'>' {
            return stdlib::to_vec(b"");
        }
        if quote == 0 && cursor == start + 1 {
            if byte == b')' || byte == b']' || byte == b'}' {
                if depth == 0 || stack[depth - 1] != byte { return stdlib::to_vec(b""); }
                if depth == call_depth {
                    if !space { return stdlib::to_vec(b""); }
                    stdlib::extend_from_slice(output, b") [..])");
                    call_depth = 0;
                    depth -= 1;
                    continue;
                }
                depth -= 1;
            } else if byte == b'(' || byte == b'[' || byte == b'{' {
                if depth == 64 { return stdlib::to_vec(b""); }
                stack[depth] = if byte == b'(' { b')' } else if byte == b'[' { b']' } else { b'}' };
                depth += 1;
            }
            if space && byte != b')' && byte != b']' { stdlib::extend_from_slice(output, b" "); }
            space = byte != b'(' && byte != b'[';
        } else {
            if space { stdlib::extend_from_slice(output, b" "); }
            space = true;
        }
        stdlib::extend_from_slice(output, &source[start..cursor]);
    }
    if !root || depth != 0 || call_depth != 0 { return stdlib::to_vec(b""); }
    stdlib::extend_from_slice(output, b" ");

    output
}
