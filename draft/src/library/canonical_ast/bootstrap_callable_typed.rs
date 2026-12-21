//! Fixed-storage expression and statement lowering executed by the LLMLang launcher.
use syn::{parse_quote, Stmt};

pub(super) fn statement() -> Stmt {
    parse_quote! {
        if slice::len(args) == 4 && &args[0][..] == b"--internal-bootstrap-callable-v1"
            && !(slice::len(&args[2][..]) >= 11
                && &args[2][slice::len(&args[2][..]) - 11..] == b" -> ByteVec") {
            let typed_callable_implementation = &args[1][..];
            if slice::len(typed_callable_implementation) != 64 { return 1; }
            let mut digit: USize = 0;
            while digit < 64 {
                match typed_callable_implementation[digit] {
                    b'0'..=b'9' | b'a'..=b'f' => (),
                    _ => return 1,
                }
                digit += 1;
            }
            let empty = &b""[..];
            let inputs = [&args[2][..], &args[3][..]];
            // The extra empty slots are lookahead sentinels. The lexer never writes them.
            let mut tokens = [[empty; 264]; 2];
            let mut counts = [0 as USize; 2];
            let mut stream: USize = 0;
            while stream < 2 {
                let input = inputs[stream];
                let length = slice::len(input);
                if length > 2048 { return 1; }
                let mut at: USize = 0;
                while at < length {
                    let start = at;
                    let first = input[at];
                    at += 1;
                    match first {
                        b' ' | b'\t' | b'\r' | b'\n' => continue,
                        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => {
                            while at < length {
                                match input[at] {
                                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => at += 1,
                                    _ => break,
                                }
                            }
                        }
                        b'<' | b'>' | b'=' | b'!' | b'&' | b'|' => {
                            if at < length && (input[at] == b'='
                                || (first == b'<' || first == b'&' || first == b'|') && input[at] == first) {
                                at += 1;
                            }
                        }
                        b'(' | b')' | b'{' | b'}' | b'[' | b']' | b':' | b',' |
                        b'-' | b'+' | b'*' | b';' => (),
                        _ => return 1,
                    }
                    if counts[stream] == 256 { return 1; }
                    tokens[stream][counts[stream]] = &input[start..at];
                    counts[stream] += 1;
                }
                stream += 1;
            }

            // Type tags: 1 I32, 2 USize, 3 U8, 4 ByteSlice, 5 Bool.
            let type_names = [&b"I32"[..], b"USize", b"U8", b"ByteSlice", b"Bool"];
            let rust_types = [&b"i32"[..], b"u64", b"u8", b"&[u8]", b"bool"];
            let mut names = [empty; 32];
            let mut types = [0 as USize; 32];
            let mut bindings: USize = 0;
            let mut pieces = [empty; 4096];
            pieces[0] = b"pub fn llmlang_source_";
            pieces[1] = typed_callable_implementation;
            pieces[2] = b"(";
            let mut used: USize = 3;
            let prototype = &tokens[0];
            if prototype[0] != b"(" { return 1; }
            let mut at: USize = 1;
            while prototype[at] != b")" {
                if bindings == 16 || prototype[at + 1] != b":" { return 1; }
                let name = prototype[at];
                if name == empty || name == b"_" { return 1; }
                match name[0] {
                    b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                    _ => return 1,
                }
                let mut previous: USize = 0;
                while previous < bindings {
                    if names[previous] == name { return 1; }
                    previous += 1;
                }
                let mut ty: USize = 0;
                while ty < 5 && type_names[ty] != prototype[at + 2] { ty += 1; }
                if ty == 5 { return 1; }
                names[bindings] = name;
                types[bindings] = ty + 1;
                bindings += 1;
                pieces[used] = b"v_";
                pieces[used + 1] = name;
                pieces[used + 2] = b":";
                pieces[used + 3] = rust_types[ty];
                pieces[used + 4] = b",";
                used += 5;
                at += 3;
                if prototype[at] == b")" { break; }
                if prototype[at] != b"," || prototype[at + 1] == b")" { return 1; }
                at += 1;
            }
            if prototype[at + 1] != b"-" || prototype[at + 2] != b">" || at + 4 != counts[0] { return 1; }
            let mut result: USize = 0;
            while result < 5 && type_names[result] != prototype[at + 3] { result += 1; }
            if result == 5 || result == 3 { return 1; }
            pieces[used] = b")->core::result::Result<";
            pieces[used + 1] = rust_types[result];
            pieces[used + 2] = b",LlmlangError>{";
            used += 3;
            result += 1;

            let body = &tokens[1];
            if body[0] != b"{" { return 1; }
            at = 1;
            let mut guard = false;
            loop {
                if at >= counts[1] || used > 4096 - 40 { return 1; }
                let statement = body[at];
                let mut local = empty;
                let mut needed_type: USize = 0;
                if statement == b"if" {
                    if guard { return 1; }
                    at += 1;
                    needed_type = 5;
                    pieces[used] = b"if ";
                    used += 1;
                } else if statement == b"let" {
                    if guard || bindings == 32 || body[at + 2] != b"=" { return 1; }
                    local = body[at + 1];
                    if local == empty || local == b"_" { return 1; }
                    match local[0] {
                        b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                        _ => return 1,
                    }
                    let mut prior: USize = 0;
                    while prior < bindings {
                        if names[prior] == local { return 1; }
                        prior += 1;
                    }
                    pieces[used] = b"let v_";
                    pieces[used + 1] = local;
                    pieces[used + 2] = b"=";
                    used += 3;
                    at += 3;
                } else {
                    if guard && statement != b"return" { return 1; }
                    if statement == b"return" { at += 1; }
                    needed_type = result;
                    pieces[used] = b"return Ok(";
                    used += 1;
                }

                // Operator and operand stacks hold types and the start of each
                // expression in the output fragments. Reduction wraps fragments in place.
                let mut operators = [empty; 256];
                let mut ranks = [0 as USize; 256];
                let mut operands = [0 as USize; 256];
                let mut value_types = [0 as USize; 256];
                let mut ops: USize = 0;
                let mut values: USize = 0;
                let mut expect_value = true;
                loop {
                    if at > counts[1] || used > 4096 - 16 { return 1; }
                    let token = body[at];
                    if expect_value {
                        if token == b"(" {
                            if ops == 256 { return 1; }
                            operators[ops] = token;
                            ranks[ops] = 0;
                            ops += 1;
                            at += 1;
                            continue;
                        }
                        if values == 256 || token == empty { return 1; }
                        operands[values] = used;
                        let mut slot: USize = 0;
                        let len = token == b"slice" && body[at + 1] == b":" && body[at + 2] == b":"
                            && body[at + 3] == b"len" && body[at + 4] == b"(";
                        if len {
                            at += 5;
                            if body[at + 1] != b")" { return 1; }
                        }
                        while slot < bindings && names[slot] != body[at] { slot += 1; }
                        let ty;
                        if slot < bindings {
                            if len {
                                if types[slot] != 4 { return 1; }
                                pieces[used] = b"v_";
                                pieces[used + 1] = names[slot];
                                pieces[used + 2] = b".len() as u64";
                                used += 3;
                                ty = 2;
                                at += 2;
                            } else {
                                pieces[used] = b"v_";
                                pieces[used + 1] = names[slot];
                                used += 2;
                                ty = types[slot];
                                at += 1;
                            }
                        } else {
                            if len { return 1; }
                            let negative = token == b"-";
                            if negative { at += 1; }
                            let literal = body[at];
                            let width = slice::len(literal);
                            let signed = width > 4 && &literal[width - 4..] == b"_i32";
                            let digits = if signed { width - 4 } else { width };
                            if digits == 0 || digits > 10 || negative && !signed { return 1; }
                            let mut i: USize = 0;
                            let mut number: USize = 0;
                            while i < digits {
                                let byte = literal[i];
                                if byte < b'0' || byte > b'9' { return 1; }
                                number = number * 10 + (byte - b'0') as USize;
                                i += 1;
                            }
                            let bound = if negative { 2147483648 } else if signed { 2147483647 } else { 4294967295 };
                            if number > bound { return 1; }
                            pieces[used] = if negative { &b"-"[..] } else { empty };
                            pieces[used + 1] = literal;
                            pieces[used + 2] = if signed { empty } else { &b"u64"[..] };
                            used += 3;
                            ty = if signed { 1 } else { 2 };
                            at += 1;
                        }
                        value_types[values] = ty;
                        values += 1;
                        expect_value = false;
                        continue;
                    }

                    if token == b"as" {
                        let before = value_types[values - 1];
                        let cast = body[at + 1];
                        let target = if (before == 3 || before == 1) && cast == b"USize" { 2 }
                            else if before == 3 && cast == b"I32" { 1 } else { return 1; };
                        pieces[used] = if target == 1 { &b" as i32"[..] } else { &b" as u64"[..] };
                        used += 1;
                        value_types[values - 1] = target;
                        at += 2;
                        continue;
                    }
                    if token == b"[" {
                        if ops == 256 || value_types[values - 1] != 4 { return 1; }
                        operators[ops] = token;
                        ranks[ops] = 0;
                        ops += 1;
                        pieces[used] = b".get(usize::try_from(";
                        used += 1;
                        at += 1;
                        expect_value = true;
                        continue;
                    }

                    let rank = if token == b"||" { 1 } else if token == b"&&" { 2 }
                        else if token == b"<" || token == b"<=" || token == b">" || token == b">="
                            || token == b"==" || token == b"!=" { 3 }
                        else if token == b"<<" { 4 }
                        else if token == b"+" || token == b"-" { 5 }
                        else if token == b"*" { 6 } else { 0 };
                    if ops != 0 && ranks[ops - 1] != 0 && ranks[ops - 1] >= rank {
                        if values < 2 { return 1; }
                        ops -= 1;
                        let operation = operators[ops];
                        let priority = ranks[ops];
                        let left = values - 2;
                        let ty = value_types[left];
                        if ty != value_types[left + 1] { return 1; }
                        if priority < 3 && ty != 5 || priority == 3 && ty > 3
                            || priority >= 4 && ty != 1 && ty != 2 || priority == 4 && ty != 2 { return 1; }
                        let first = operands[left];
                        let middle = operands[left + 1];
                        let arithmetic = priority >= 4;
                        // Move right and left fragments separately, retaining evaluation order.
                        let mut i = used;
                        while i > middle {
                            i -= 1;
                            pieces[i + 3] = pieces[i];
                        }
                        i = middle;
                        while i > first {
                            i -= 1;
                            pieces[i + 2] = pieces[i];
                        }
                        pieces[first] = b"(";
                        pieces[first + 1] = if arithmetic { &b"("[..] } else { empty };
                        pieces[middle + 2] = if operation == b"+" { &b").checked_add("[..] }
                            else if operation == b"-" { &b").checked_sub("[..] }
                            else if operation == b"*" { &b").checked_mul("[..] }
                            else if operation == b"<<" { &b").checked_shl(u32::try_from("[..] }
                            else { operation };
                        pieces[used + 3] = if operation == b"<<" { &b").map_err(|_| LlmlangError::ArithmeticOverflow)?"[..] } else { empty };
                        pieces[used + 4] = if arithmetic { &b").ok_or(LlmlangError::ArithmeticOverflow)?"[..] } else { empty };
                        pieces[used + 5] = b")";
                        used += 6;
                        value_types[left] = if arithmetic { ty } else { 5 };
                        values -= 1;
                        continue;
                    }
                    if rank != 0 {
                        if ops == 256 { return 1; }
                        operators[ops] = token;
                        ranks[ops] = rank;
                        ops += 1;
                        at += 1;
                        expect_value = true;
                        continue;
                    }
                    if ops == 0 { break; }
                    ops -= 1;
                    if token == b")" && operators[ops] == b"(" {
                        // Always parenthesize explicit groups before a postfix cast.
                        let first = operands[values - 1];
                        let mut i = used;
                        while i > first {
                            i -= 1;
                            pieces[i + 1] = pieces[i];
                        }
                        pieces[first] = b"(";
                        pieces[used + 1] = b")";
                        used += 2;
                    } else if token == b"]" && operators[ops] == b"[" {
                        if values < 2 || value_types[values - 1] != 2 || value_types[values - 2] != 4 { return 1; }
                        pieces[used] = b").map_err(|_| LlmlangError::InvalidInput)?).copied().ok_or(LlmlangError::InvalidInput)?";
                        used += 1;
                        values -= 1;
                        value_types[values - 1] = 3;
                    } else { return 1; }
                    at += 1;
                }

                if values != 1 || needed_type != 0 && value_types[0] != needed_type { return 1; }
                if statement == b"if" {
                    if body[at] != b"{" { return 1; }
                    pieces[used] = b"{";
                    used += 1;
                    guard = true;
                    at += 1;
                } else if local != empty {
                    if body[at] != b";" { return 1; }
                    names[bindings] = local;
                    types[bindings] = value_types[0];
                    bindings += 1;
                    pieces[used] = b";";
                    used += 1;
                    at += 1;
                } else {
                    if statement == b"return" {
                        if body[at] != b";" { return 1; }
                        at += 1;
                    }
                    if body[at] != b"}" { return 1; }
                    pieces[used] = b");}";
                    used += 1;
                    at += 1;
                    if !guard {
                        if at != counts[1] { return 1; }
                        break;
                    }
                    guard = false;
                }
            }

            let mut needed: USize = 0;
            let mut piece: USize = 0;
            while piece < used {
                let length = slice::len(pieces[piece]);
                if length > 16384 - needed { return 2; }
                needed += length;
                piece += 1;
            }
            let allocation: Option<Allocation<U8>> = allocation::try_values(needed);
            let mut product = match allocation { Some(owner) => owner, None => return 2 };
            piece = 0;
            while piece < used {
                let chunk = pieces[piece];
                let mut byte: USize = 0;
                while byte < slice::len(chunk) {
                    match allocation::push(&mut product, chunk[byte]) {
                        Ok(()) => (),
                        Err(_) => return 2,
                    }
                    byte += 1;
                }
                piece += 1;
            }
            let complete = allocation::into_values(product);
            let mut output = match stdlib::io::stdout() { Ok(file) => file, Err(_) => return 2 };
            return match stdlib::io::write_all(&mut output, &complete[..]) {
                Ok(()) => 0,
                Err(_) => 2,
            };
        }
    }
}
