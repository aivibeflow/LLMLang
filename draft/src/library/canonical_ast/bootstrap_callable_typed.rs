//! Fixed-storage expression and statement lowering executed by the LLMLang launcher.
use quote::quote;
use syn::{parse_quote, Stmt};

pub(super) fn statement() -> Stmt {
    template(false)
}

pub(super) fn flow_statement() -> Stmt {
    template(true)
}

fn template(flow: bool) -> Stmt {
    let marker = if flow { quote!(flow_callable_implementation) } else { quote!(typed_callable_implementation) };
    let header = if flow {
        quote!(slice::len(args) >= 5 && &args[0][..] == b"--internal-bootstrap-callable-v1")
    } else {
        quote!(slice::len(args) == 4 && &args[0][..] == b"--internal-bootstrap-callable-v1"
            && !(slice::len(&args[2][..]) >= 11
                && &args[2][slice::len(&args[2][..]) - 11..] == b" -> ByteVec"))
    };
    let token_limit = syn::Index::from(if flow { 1024usize } else { 256 });
    let token_storage = syn::Index::from(token_limit.index as usize + if flow { 16 } else { 8 });
    let field_limit = syn::Index::from(if flow { 8192usize } else { 2048 });
    let flow_loop = if flow {
        quote! {
            let fields = slice::len(args) - 1;
            if fields % 4 != 0 || fields > 64 * 4 { return 1; }
            let frames = fields / 4;
            let mut frame: USize = 1;
            let mut assembled: Option<Allocation<U8>> = None;
        }
    } else { quote!() };
    let subject = if flow { quote!(&args[frame][..]) } else { quote!(#marker) };
    let subject_digit = if flow { quote!(args[frame][digit]) } else { quote!(#marker[digit]) };
    let setup = if flow { quote! {
        let authority = &args[frame + 3][..];
        let authority_length = slice::len(authority);
        if authority_length > 146 * 64 || authority_length % 146 != 0 { return 1; }
    } } else { quote!() };
    let input_fields = if flow { quote!([&args[frame + 1][..], &args[frame + 2][..]]) }
        else { quote!([&args[2][..], &args[3][..]]) };
    let reserve = if flow { quote! {
        let allocation: Option<Allocation<U8>> = if frame == 1 {
            let reservation = if frames == 1 { needed } else { frames * 16384 };
            allocation::try_values(reservation)
        } else { assembled };
    } } else { quote! {
        let allocation: Option<Allocation<U8>> = allocation::try_values(needed);
    } };
    let after_copy = if flow { quote! {
        frame += 4;
        if frame <= fields {
            assembled = Some(product);
            continue;
        }
    } } else { quote!() };
    let quoted_tokens = if flow { quote! {
        b'"' | b'b' if first == b'"' || at < length && (input[at] == b'"' || input[at] == b'\'') => {
            let delimiter = if first == b'"' { first } else { input[at] };
            if first == b'b' { at += 1; }
            let mut units: USize = 0;
            loop {
                if at >= length { return 1; }
                let byte = input[at];
                at += 1;
                if byte == delimiter { break; }
                if byte == b'\\' {
                    if at >= length { return 1; }
                    match input[at] {
                        b'\\' | b'"' | b'\'' | b'n' | b'r' | b't' | b'0' => at += 1,
                        b'x' => {
                            at += 1;
                            let mut digit: USize = 0;
                            while digit < 2 {
                                if at >= length { return 1; }
                                match input[at] {
                                    b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F' => (),
                                    _ => return 1,
                                }
                                at += 1;
                                digit += 1;
                            }
                        }
                        _ => return 1,
                    }
                } else if byte < 32 || byte > 126 { return 1; }
                units += 1;
            }
            if delimiter == b'\'' && units != 1 { return 1; }
        }
    } } else { quote!() };
    let extra_punctuation = if flow { quote! {
        b'+' => if at < length && input[at] == b'=' { at += 1; },
        b'.' => {
            if at >= length || input[at] != b'.' { return 1; }
            at += 1;
            if at < length && input[at] == b'=' { at += 1; }
        }
    } } else { quote!() };
    let simple_punctuation = if flow { quote!(b'-' | b'*' | b';') } else { quote!(b'-' | b'+' | b'*' | b';') };
    let comparators = if flow { quote! {
        if at < length && (input[at] == b'=' || first == b'=' && input[at] == b'>'
            || (first == b'<' || first == b'>' || first == b'&' || first == b'|') && input[at] == first) {
            at += 1;
        }
    } } else { quote! {
        if at < length && (input[at] == b'='
            || (first == b'<' || first == b'&' || first == b'|') && input[at] == first) {
            at += 1;
        }
    } };
    let type_names = if flow { quote!([&b"I32"[..], b"USize", b"U8", b"ByteSlice", b"Bool", b"U64", b"", b"\"&mut [U8]\"", b"", b"", b"", b"ByteVec"]) }
        else { quote!([&b"I32"[..], b"USize", b"U8", b"ByteSlice", b"Bool"]) };
    let rust_types = if flow { quote!([&b"i32"[..], b"u64", b"u8", b"&[u8]", b"bool", b"u64", b"", b"&mut [u8]", b"Allocation<u8>", b"Option<Allocation<u8>>",
            b"core::result::Result<Allocation<u8>,u8>", b"Vec<u8>"]) }
        else { quote!([&b"i32"[..], b"u64", b"u8", b"&[u8]", b"bool"]) };
    let type_count = syn::Index::from(if flow { 12usize } else { 5 });
    let prototype_parameter = if flow { quote! {
        let mut ty: USize = 0;
        while ty < #type_count && type_names[ty] != prototype[at + 2] { ty += 1; }
        let mut width: USize = 3;
        if ty == #type_count && prototype[at + 2] == b"Allocation" && prototype[at + 3] == b"<"
            && prototype[at + 4] == b"U8" && prototype[at + 5] == b">" {
            ty = 8;
            width = 6;
        }
        if ty == #type_count || type_names[ty] == empty && ty != 8 { return 1; }
    } } else { quote! {
        let mut ty: USize = 0;
        while ty < #type_count && type_names[ty] != prototype[at + 2] { ty += 1; }
        if ty == #type_count { return 1; }
    } };
    let advance_parameter = if flow { quote!(at += width;) } else { quote!(at += 3;) };
    let prototype_result = if flow { quote! {
        if prototype[at + 1] != b"-" || prototype[at + 2] != b">" { return 1; }
        let mut result: USize = 0;
        while result < 12 && type_names[result] != prototype[at + 3] { result += 1; }
        if result == 12 && at + 12 == counts[0] && &prototype[at + 3..at + 12] == [
            &b"{"[..], b"\"result\"", b":", b"[", b"\"Allocation<U8>\"", b",", b"\"U8\"", b"]", b"}",
        ] {
            result = 10;
        } else if result != 0 && result != 1 && result != 2 && result != 4
            && result != 5 && result != 11 || at + 4 != counts[0] { return 1; }
    } } else { quote! {
        if prototype[at + 1] != b"-" || prototype[at + 2] != b">" || at + 4 != counts[0] { return 1; }
        let mut result: USize = 0;
        while result < #type_count && type_names[result] != prototype[at + 3] { result += 1; }
        if result == 5 || result == 3 { return 1; }
    } };
    let comparisons = if flow { quote! {
        if priority < 3 && ty != 5 || priority == 3 && ty == 4 && operation != b"==" && operation != b"!="
            || priority == 3 && ty == 7
            || priority >= 4 && ty != 1 && ty != 2 && ty != 3 && ty != 6
            || priority == 4 && ty != 2 && ty != 6 { return 1; }
    } } else { quote! {
        if priority < 3 && ty != 5 || priority == 3 && ty > 3
            || priority >= 4 && ty != 1 && ty != 2 || priority == 4 && ty != 2 { return 1; }
    } };
    let cast_type = if flow { quote! {
        let target = if (before == 3 || before == 1) && cast == b"USize" { 2 }
            else if before == 3 && cast == b"I32" { 1 }
            else if (before == 3 || before == 2 || before == 1) && cast == b"U64" { 6 }
            else if (before == 6 || before == 2) && cast == b"U8" { 3 } else { return 1; };
        pieces[used] = if target == 1 { &b" as i32"[..] }
            else if target == 3 { &b" as u8"[..] } else { &b" as u64"[..] };
    } } else { quote! {
        let target = if (before == 3 || before == 1) && cast == b"USize" { 2 }
            else if before == 3 && cast == b"I32" { 1 } else { return 1; };
        pieces[used] = if target == 1 { &b" as i32"[..] } else { &b" as u64"[..] };
    } };
    let indexed_type = if flow { quote!(if value_types[values - 1] >= 17 { value_types[values - 1] - 16 } else { 3 }) }
        else { quote!(3) };
    let slice_place = if flow { quote!(types[slot] != 4 && types[slot] != 8 && (types[slot] < 17 || types[slot] > 21)) } else { quote!(types[slot] != 4) };
    let index_place = if flow { quote!(value_types[values - 1] != 4 && value_types[values - 1] != 8
        && (value_types[values - 1] < 17 || value_types[values - 1] > 21)) }
        else { quote!(value_types[values - 1] != 4) };
    let index_base = if flow { quote!(value_types[values - 2] != 4 && value_types[values - 2] != 8
        && (value_types[values - 2] < 17 || value_types[values - 2] > 21)) }
        else { quote!(value_types[values - 2] != 4) };
    let move_binding = if flow { quote! {
        if ty == 0 { return 1; }
        if ty == 9 || ty == 10 || ty == 11 { types[slot] = 0; }
    } } else { quote!() };
    let numeric_literal = if flow { flow_literal() } else { legacy_literal() };
    let shift = if flow { quote!(token == b"<<" || token == b">>") } else { quote!(token == b"<<") };
    let shift_fragments = if flow { quote! {
        else if operation == b">>" { &b").checked_shr(u32::try_from("[..] }
    } } else { quote!() };
    let shift_suffix = if flow { quote!(operation == b"<<" || operation == b">>") } else { quote!(operation == b"<<") };
    let (block_setup, statement_setup, operand_setup, special_atom, separators, statement_finish) =
        if flow { flow_grammar() } else { legacy_grammar() };

    let emit = quote! {
            if slice::len(#subject) != 64 { return 1; }
            let mut digit: USize = 0;
            while digit < 64 {
                match #subject_digit {
                    b'0'..=b'9' | b'a'..=b'f' => (),
                    _ => return 1,
                }
                digit += 1;
            }
            let empty = &b""[..];
            #setup
            let inputs = #input_fields;
            // The extra empty slots are lookahead sentinels. The lexer never writes them.
            let mut tokens = [[empty; #token_storage]; 2];
            let mut counts = [0 as USize; 2];
            let mut stream: USize = 0;
            while stream < 2 {
                let input = inputs[stream];
                let length = slice::len(input);
                if length > #field_limit { return 1; }
                let mut at: USize = 0;
                while at < length {
                    let start = at;
                    let first = input[at];
                    at += 1;
                    match first {
                        b' ' | b'\t' | b'\r' | b'\n' => continue,
                        #quoted_tokens
                        #extra_punctuation
                        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => {
                            while at < length {
                                match input[at] {
                                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => at += 1,
                                    _ => break,
                                }
                            }
                        }
                        b'<' | b'>' | b'=' | b'!' | b'&' | b'|' => {
                            #comparators
                        }
                        b'(' | b')' | b'{' | b'}' | b'[' | b']' | b':' | b',' |
                        #simple_punctuation => (),
                        _ => return 1,
                    }
                    if counts[stream] == #token_limit { return 1; }
                    tokens[stream][counts[stream]] = &input[start..at];
                    counts[stream] += 1;
                }
                stream += 1;
            }

            // Type tags: 1 I32, 2 USize, 3 U8, 4 ByteSlice, 5 Bool.
            let type_names = #type_names;
            let rust_types = #rust_types;
            let mut names = [empty; 32];
            let mut types = [0 as USize; 32];
            let mut bindings: USize = 0;
            let mut pieces = [empty; 4096];
            pieces[0] = b"pub fn llmlang_source_";
            pieces[1] = #subject;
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
                #prototype_parameter
                names[bindings] = name;
                types[bindings] = ty + 1;
                bindings += 1;
                pieces[used] = b"v_";
                pieces[used + 1] = name;
                pieces[used + 2] = b":";
                pieces[used + 3] = rust_types[ty];
                pieces[used + 4] = b",";
                used += 5;
                #advance_parameter
                if prototype[at] == b")" { break; }
                if prototype[at] != b"," || prototype[at + 1] == b")" { return 1; }
                at += 1;
            }
            #prototype_result
            pieces[used] = b")->core::result::Result<";
            pieces[used + 1] = rust_types[result];
            pieces[used + 2] = b",LlmlangError>{";
            used += 3;
            result += 1;

            let body = &tokens[1];
            if body[0] != b"{" { return 1; }
            at = 1;
            #block_setup
            loop {
                if at >= counts[1] || used > 4096 - 40 { return 1; }
                #statement_setup

                // Operator and operand stacks hold types and the start of each
                // expression in the output fragments. Reduction wraps fragments in place.
                let mut operators = [empty; 256];
                let mut ranks = [0 as USize; 256];
                let mut operands = [0 as USize; 256];
                let mut value_types = [0 as USize; 256];
                let mut ops: USize = 0;
                let mut values: USize = 0;
                let mut expect_value = true;
                #operand_setup
                loop {
                    if at > counts[1] || used > 4096 - 16 { return 1; }
                    let token = body[at];
                    if expect_value {
                        #special_atom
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
                                if #slice_place { return 1; }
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
                                #move_binding
                                at += 1;
                            }
                        } else {
                            if len { return 1; }
                            #numeric_literal
                        }
                        value_types[values] = ty;
                        values += 1;
                        expect_value = false;
                        continue;
                    }

                    if token == b"as" {
                        let before = value_types[values - 1];
                        let cast = body[at + 1];
                        #cast_type
                        used += 1;
                        value_types[values - 1] = target;
                        at += 2;
                        continue;
                    }
                    if token == b"[" {
                        if ops == 256 || #index_place { return 1; }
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
                        else if #shift { 4 }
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
                        #comparisons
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
                            #shift_fragments
                            else { operation };
                        pieces[used + 3] = if #shift_suffix { &b").map_err(|_| LlmlangError::ArithmeticOverflow)?"[..] } else { empty };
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
                    #separators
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
                        if values < 2 || value_types[values - 1] != 2 || #index_base { return 1; }
                        pieces[used] = b").map_err(|_| LlmlangError::InvalidInput)?).copied().ok_or(LlmlangError::InvalidInput)?";
                        used += 1;
                        values -= 1;
                        value_types[values - 1] = #indexed_type;
                    } else { return 1; }
                    at += 1;
                }

                #statement_finish
            }

            let mut needed: USize = 0;
            let mut piece: USize = 0;
            while piece < used {
                let length = slice::len(pieces[piece]);
                if length > 16384 - needed { return 2; }
                needed += length;
                piece += 1;
            }
            #reserve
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
            #after_copy
            let complete = allocation::into_values(product);
            let mut output = match stdlib::io::stdout() { Ok(file) => file, Err(_) => return 2 };
            return match stdlib::io::write_all(&mut output, &complete[..]) {
                Ok(()) => 0,
                Err(_) => 2,
            };

    };
    if flow {
        parse_quote! {
            if #header {
                let #marker = &args[1][..];
                #flow_loop
                loop { #emit }
            }
        }
    } else {
        parse_quote! {
            if #header {
                let #marker = &args[1][..];
                #emit
            }
        }
    }
}

use proc_macro2::TokenStream;

type Grammar = (TokenStream, TokenStream, TokenStream, TokenStream, TokenStream, TokenStream);

fn legacy_grammar() -> Grammar {
    (quote!(let mut guard = false;), quote! {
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

    }, quote!(), quote!(), quote!(), quote! {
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
    })
}

fn flow_grammar() -> Grammar {
    let block_setup = quote! {
        let mut depth: USize = 0;
        let mut scopes = [0 as USize; 32];
        let mut branches = [false; 32];
        let mut loops = [false; 32];
        let mut mutable = [false; 32];
        let mut returned = false;
        let mut recovered = empty;
        let mut terminal = [false; 32];
        let mut root_tail = false;
        let mut match_parent = empty;
        let mut match_mutable = false;
        let mut in_match = false;
        let mut match_scrutinee: USize = 0;
        let mut match_result: USize = 0;
        let mut match_returns = false;
        let mut some_arm = false;
        let mut none_arm = false;
        let mut arm_base: USize = 0;
        let mut store: USize = 0;
        let mut choice: USize = 0;
        let mut choice_local = empty;
        let mut choice_mutable = false;
        let mut choice_type: USize = 0;
    };
    let statement_setup = quote! {
        let statement = body[at];
        if statement == b"}" {
            if depth == 0 {
                if !returned || at + 1 != counts[1] { return 1; }
                pieces[used] = b"}";
                used += 1;
                break;
            }
            depth -= 1;
            if depth == 0 && root_tail {
                if !terminal[depth] { return 1; }
                if !branches[depth] {
                    if body[at + 1] != b"}" { return 1; }
                    returned = true;
                } else if body[at + 1] != b"else" { return 1; }
            }
            bindings = scopes[depth];
            pieces[used] = b"}";
            used += 1;
            at += 1;
            if branches[depth] && body[at] == b"else" {
                pieces[used] = b"else ";
                used += 1;
                at += 1;
                if body[at] == b"{" {
                    at += 1;
                    branches[depth] = false;
                    loops[depth] = false;
                    terminal[depth] = false;
                    depth += 1;
                    pieces[used] = b"{";
                    used += 1;
                } else if body[at] != b"if" { return 1; }
            }
            continue;
        }
        let mut local = empty;
        let mut mutable_local = false;
        let mut need: USize = 0;
        let mut assignment = false;
        let mut indexed_place = false;
        let writing = store != 0;
        let choosing = choice != 0;
        let mut place_type: USize = 0;
        let mut explicit_match = false;
        let mut pattern_match = false;
        let mut condition = false;
        let mut discard_arm = false;
        let mut fallback = false;
        let mut indexed_assignment = false;
        if body[at + 1] == b"[" {
            let mut cursor = at + 2;
            let mut brackets: USize = 1;
            while cursor < counts[1] && brackets != 0 {
                if body[cursor] == b"[" { brackets += 1; }
                if body[cursor] == b"]" { brackets -= 1; }
                cursor += 1;
            }
            indexed_assignment = brackets == 0 && body[cursor] == b"=";
        }
        let match_recovery = recovered != empty;
        if writing {
            need = store;
        } else if choosing {
            need = choice_type;
        } else if in_match {
            fallback = statement == b"_";
            arm_base = bindings;
            if match_scrutinee == 10 {
                if statement == b"Some" && !some_arm && bindings < 32 && body[at + 1] == b"("
                    && body[at + 3] == b")" && body[at + 4] == b"=>" {
                    let name = body[at + 2];
                    if name == empty || name == b"_" { return 1; }
                    match name[0] {
                        b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                        _ => return 1,
                    }
                    let mut slot: USize = 0;
                    while slot < bindings {
                        if names[slot] == name { return 1; }
                        slot += 1;
                    }
                    names[bindings] = name;
                    types[bindings] = 9;
                    mutable[bindings] = false;
                    bindings += 1;
                    at += 5;
                    some_arm = true;
                    pieces[used] = b"Some(v_";
                    pieces[used + 1] = name;
                    pieces[used + 2] = b")=>";
                    used += 3;
                } else if statement == b"None" && !none_arm && body[at + 1] == b"=>" {
                    none_arm = true;
                    at += 2;
                    pieces[used] = b"None=>";
                    used += 1;
                } else { return 1; }
                fallback = some_arm && none_arm;
            } else {
            let mut want_value = true;
            let mut range = false;
            loop {
                if used > 4096 - 16 { return 1; }
                let pattern = body[at];
                if want_value {
                    if fallback {
                        if pattern != b"_" || body[at + 1] != b"=>" { return 1; }
                    } else if pattern == b"true" || pattern == b"false" {
                        if match_scrutinee != 5 || range { return 1; }
                    } else {
                        let length = slice::len(pattern);
                        if length >= 4 && pattern[0] == b'b' && pattern[1] == b'\'' {
                            if match_scrutinee != 3 { return 1; }
                        } else {
                            if match_scrutinee != 3 || length == 0 || length > 3 { return 1; }
                            let mut n: USize = 0;
                            let mut digit: USize = 0;
                            while digit < length {
                                if pattern[digit] < b'0' || pattern[digit] > b'9' { return 1; }
                                n = n * 10 + (pattern[digit] - b'0') as USize;
                                digit += 1;
                            }
                            if n > 255 { return 1; }
                        }
                    }
                    want_value = false;
                } else if pattern == b"=>" {
                    pieces[used] = b"=>";
                    used += 1;
                    at += 1;
                    break;
                } else if pattern == b"..=" && !range {
                    range = true;
                    want_value = true;
                } else if pattern == b"|" {
                    range = false;
                    want_value = true;
                } else { return 1; }
                pieces[used] = pattern;
                used += 1;
                at += 1;
            }
            }
            discard_arm = body[at] == b"return";
            if discard_arm {
                at += 1;
                need = result;
                pieces[used] = b"return Ok(";
                used += 1;
            } else { need = match_result; }
        } else if match_recovery {
            need = result;
        } else if statement == b"if" || statement == b"while" {
            if depth == 32 { return 1; }
            branches[depth] = statement == b"if";
            loops[depth] = statement == b"while";
            terminal[depth] = false;
            scopes[depth] = bindings;
            condition = true;
            at += 1;
            need = 5;
            pieces[used] = if statement == b"if" { &b"if "[..] } else { &b"while "[..] };
            used += 1;
        } else if statement == b"let" {
            at += 1;
            mutable_local = body[at] == b"mut";
            if mutable_local { at += 1; }
            if bindings == 32 { return 1; }
            let annotated_owner = body[at + 1] == b":";
            let option = annotated_owner && body[at + 2] == b"Option";
            if option {
                if body[at + 3] != b"<"
                    || body[at + 4] != b"Allocation" || body[at + 5] != b"<"
                    || body[at + 6] != b"U8" { return 1; }
                need = 10;
            } else if annotated_owner {
                let mut ty: USize = 0;
                while ty < 6 && type_names[ty] != body[at + 2] { ty += 1; }
                if ty == 6 || body[at + 3] != b"=" { return 1; }
                need = ty + 1;
            } else if body[at + 1] != b"=" { return 1; }
            local = body[at];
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
            pieces[used] = if mutable_local { &b"let mut v_"[..] } else { &b"let v_"[..] };
            pieces[used + 1] = local;
            pieces[used + 2] = b"=";
            used += 3;
            at += 2;
            if option {
                at += 5;
                if body[at] == b">>" { at += 1; }
                else if body[at] == b">" && body[at + 1] == b">" { at += 2; }
                else { return 1; }
                if body[at] != b"=" { return 1; }
                at += 1;
            } else if annotated_owner { at += 2; }
            if body[at] == b"if" {
                choice = 1;
                choice_local = local;
                choice_mutable = mutable_local;
                choice_type = need;
                need = 5;
                at += 1;
                pieces[used] = b"if ";
                used += 1;
            } else if body[at] == b"match" {
                explicit_match = body[at + 1] == b"call";
                pattern_match = !explicit_match;
                at += 1;
                pieces[used] = b"match ";
                used += 1;
            }
        } else if statement == b"match" {
            pattern_match = true;
            at += 1;
            match_returns = depth == 0 && result == 11;
            pieces[used] = if match_returns { &b"return Ok(match "[..] } else { &b"match "[..] };
            used += 1;
        } else if indexed_assignment {
            let mut slot: USize = 0;
            while slot < bindings && names[slot] != statement { slot += 1; }
            if slot == bindings { return 1; }
            place_type = if types[slot] == 8 { 3 } else if mutable[slot] && types[slot] >= 17 && types[slot] <= 21 {
                types[slot] - 16
            } else { return 1; };
            indexed_place = true;
            need = 2;
            at += 2;
            pieces[used] = b"let __place=v_";
            pieces[used + 1] = statement;
            pieces[used + 2] = b".get_mut(usize::try_from(";
            used += 3;
        } else if body[at + 1] == b"=" || body[at + 1] == b"+=" {
            let mut slot: USize = 0;
            while slot < bindings && names[slot] != statement { slot += 1; }
            if slot == bindings || !mutable[slot] { return 1; }
            assignment = true;
            need = types[slot];
            pieces[used] = b"v_";
            pieces[used + 1] = statement;
            pieces[used + 2] = b"=";
            used += 3;
            if body[at + 1] == b"+=" {
                if need != 1 && need != 2 { return 1; }
                // Treat compound assignment as an ordered arithmetic expression.
                // Its initialized, scalar variable has no place-evaluation effect.
                pieces[used] = b"v_";
                pieces[used + 1] = statement;
                pieces[used + 2] = b".checked_add(";
                used += 3;
            }
            at += 2;
        } else if statement == b"break" || statement == b"continue" {
            let mut outer = depth;
            while outer > 0 && !loops[outer - 1] { outer -= 1; }
            if outer == 0 || body[at + 1] != b";" { return 1; }
            pieces[used] = statement;
            pieces[used + 1] = b";";
            used += 2;
            at += 2;
            continue;
        } else {
            if statement == b"return" { at += 1; }
            else if depth != 0 {
                if depth != 1 || loops[0] { return 1; }
                root_tail = true;
            }
            need = result;
            pieces[used] = b"return Ok(";
            used += 1;
        }
        let compound = assignment && body[at - 1] == b"+=";
        let expression_start = at;
    };
    let operand_setup = quote! {
        let mut call_tickets = [0 as USize; 256];
        let mut call_starts = [0 as USize; 256];
        let mut call_bases = [0 as USize; 256];
        let mut call_counts = [0 as USize; 256];
        let mut call_handled = [false; 256];
        let mut range_bases = [0 as USize; 256];
        let mut array_types = [0 as USize; 256];
        let mut array_sizes = [0 as USize; 256];
    };
    let special_atom = quote! {
        if token == b"[" {
            if ops == 256 { return 1; }
            operators[ops] = b"array";
            ranks[ops] = 0;
            range_bases[ops] = used;
            array_types[ops] = 0;
            array_sizes[ops] = 0;
            ops += 1;
            pieces[used] = b"[";
            used += 1;
            at += 1;
            continue;
        }
        if token == b"&" && body[at + 2] == b"[" && body[at + 3] == b".." && body[at + 4] == b"]" {
            let literal = body[at + 1];
            if slice::len(literal) >= 3 && literal[0] == b'b' && literal[1] == b'"' {
                if values == 256 { return 1; }
                operands[values] = used;
                value_types[values] = 4;
                values += 1;
                pieces[used] = b"&";
                pieces[used + 1] = literal;
                pieces[used + 2] = b"[..]";
                used += 3;
                at += 5;
                expect_value = false;
                continue;
            }
        }
        if token == b"(" && body[at + 1] == b")" && in_match && !discard_arm {
            if values == 256 { return 1; }
            operands[values] = used;
            value_types[values] = 7;
            values += 1;
            pieces[used] = b"()";
            used += 1;
            at += 2;
            expect_value = false;
            continue;
        }
        if token == b"&" && body[at + 2] == b"[" {
            if values == 256 || ops == 256 { return 1; }
            let mut slot: USize = 0;
            while slot < bindings && names[slot] != body[at + 1] { slot += 1; }
            if slot == bindings || types[slot] != 4 { return 1; }
            range_bases[ops] = used;
            operators[ops] = b"range_start";
            ranks[ops] = 0;
            ops += 1;
            pieces[used] = b"v_";
            pieces[used + 1] = names[slot];
            pieces[used + 2] = b".get(usize::try_from(";
            used += 3;
            at += 3;
            continue;
        }
        if token == b"&" && body[at + 1] == b"[" {
            if ops == 256 { return 1; }
            operators[ops] = b"borrow_literal";
            ranks[ops] = 0;
            range_bases[ops] = used;
            ops += 1;
            pieces[used] = b"&[";
            used += 1;
            at += 2;
            continue;
        }
        if token == b"allocation" && body[at + 1] == b":" && body[at + 2] == b":"
            && (body[at + 3] == b"try_values" || body[at + 3] == b"into_values")
            && body[at + 4] == b"(" {
            if ops == 256 { return 1; }
            let reserve = body[at + 3] == b"try_values";
            operators[ops] = if reserve { &b"reserve"[..] } else { &b"into_values"[..] };
            ranks[ops] = 0;
            range_bases[ops] = used;
            ops += 1;
            pieces[used] = if reserve { &b"crate::llmlang_allocate_values::<u8>(usize::try_from("[..] }
                else { &b"crate::llmlang_allocation_into_values("[..] };
            used += 1;
            at += 5;
            continue;
        }
        if result == 11 && (token == b"Ok" || token == b"Err") && body[at + 1] == b"(" {
            if ops == 256 { return 1; }
            operators[ops] = token;
            ranks[ops] = 0;
            range_bases[ops] = used;
            ops += 1;
            pieces[used] = if token == b"Ok" { &b"Ok("[..] } else { &b"Err("[..] };
            used += 1;
            at += 2;
            continue;
        }
        if token == b"call" {
            if values == 256 || ops == 256 || body[at + 1] != b"(" || body[at + 3] != b"," { return 1; }
            let implementation = body[at + 2];
            let contract = body[at + 4];
            if slice::len(implementation) != 66 || slice::len(contract) != 66
                || implementation[0] != b'"' || implementation[65] != b'"'
                || contract[0] != b'"' || contract[65] != b'"' { return 1; }
            let mut ticket: USize = 0;
            while ticket < authority_length
                && (&implementation[1..65] != &authority[ticket..ticket + 64]
                    || &contract[1..65] != &authority[ticket + 64..ticket + 128]) {
                ticket += 146;
            }
            if ticket == authority_length || authority[ticket + 129] > 16
                || authority[ticket + 128] == 0 || authority[ticket + 128] > 11
                || authority[ticket + 128] == 7 { return 1; }
            let handled = explicit_match && at == expression_start;
            operands[values] = used;
            pieces[used] = b"llmlang_source_";
            pieces[used + 1] = &implementation[1..65];
            pieces[used + 2] = b"(";
            used += 3;
            at += 5;
            if authority[ticket + 129] == 0 {
                if body[at] != b")" || handled && (ops != 0 || body[at + 1] != b"{") { return 1; }
                pieces[used] = if handled { &b")"[..] } else { &b")?"[..] };
                used += 1;
                value_types[values] = authority[ticket + 128] as USize;
                values += 1;
                at += 1;
                expect_value = false;
            } else {
                if body[at] != b"," { return 1; }
                at += 1;
                operators[ops] = b"call";
                ranks[ops] = 0;
                call_tickets[ops] = ticket;
                call_starts[ops] = operands[values];
                call_bases[ops] = values;
                call_counts[ops] = 0;
                call_handled[ops] = handled;
                ops += 1;
            }
            continue;
        }
        let width = slice::len(token);
        if token == b"true" || token == b"false"
            || width >= 3 && token[0] == b'b' && (token[1] == b'"' || token[1] == b'\'') {
            if values == 256 { return 1; }
            operands[values] = used;
            value_types[values] = if token == b"true" || token == b"false" { 5 }
                else if token[1] == b'"' { 4 } else { 3 };
            values += 1;
            if value_types[values - 1] == 4 {
                pieces[used] = b"&";
                pieces[used + 1] = token;
                pieces[used + 2] = b"[..]";
                used += 3;
            } else {
                pieces[used] = token;
                used += 1;
            }
            at += 1;
            expect_value = false;
            continue;
        }
    };
    let separators = quote! {
        if ops > 0 && operators[ops - 1] == b"array" {
            let top = ops - 1;
            let ty = value_types[values - 1];
            if ty == 0 || ty > 5 || array_types[top] != 0 && array_types[top] != ty { return 1; }
            if token == b";" {
                if array_sizes[top] != 0 { return 1; }
                let width = body[at + 1];
                let digits = slice::len(width);
                if digits == 0 || digits > 4 || body[at + 2] != b"]" { return 1; }
                let mut size: USize = 0;
                let mut i: USize = 0;
                while i < digits {
                    let digit = width[i];
                    if digit < b'0' || digit > b'9' { return 1; }
                    size = 10 * size + (digit - b'0') as USize;
                    i += 1;
                }
                if size > 1024 { return 1; }
                pieces[used] = b";";
                pieces[used + 1] = width;
                used += 2;
                at += 2;
            } else if token == b"," && body[at + 1] != b"]" {
                if array_sizes[top] == 1023 { return 1; }
                array_sizes[top] += 1;
                array_types[top] = ty;
                values -= 1;
                pieces[used] = b",";
                used += 1;
                at += 1;
                expect_value = true;
                continue;
            } else if token == b"," { at += 1; }
            else if token != b"]" { return 1; }
            pieces[used] = b"]";
            used += 1;
            operands[values - 1] = range_bases[top];
            value_types[values - 1] = 16 + ty;
            ops -= 1;
            at += 1;
            continue;
        }
        if ops > 0 && (operators[ops - 1] == b"Ok" || operators[ops - 1] == b"Err" || operators[ops - 1] == b"reserve" || operators[ops - 1] == b"into_values") {
            ops -= 1;
            let reserve = operators[ops] == b"reserve";
            let transfer = operators[ops] == b"into_values";
            let expected = if reserve { 2 } else if operators[ops] == b"Ok" || transfer { 9 } else { 3 };
            if token != b")" || value_types[values - 1] != expected { return 1; }
            operands[values - 1] = range_bases[ops];
            value_types[values - 1] = if reserve { 10 } else if transfer { 12 } else { 11 };
            pieces[used] = if reserve { &b").map_err(|_| LlmlangError::InvalidInput)?)"[..] } else { &b")"[..] };
            used += 1;
            at += 1;
            continue;
        }
        if ops > 0 && operators[ops - 1] == b"borrow_literal" {
            if value_types[values - 1] != 3 { return 1; }
            if token == b"," {
                pieces[used] = b",";
                used += 1;
                values -= 1;
                expect_value = true;
                at += 1;
            } else if token == b"]" && body[at + 1] == b"[" && body[at + 2] == b".."
                && body[at + 3] == b"]" {
                ops -= 1;
                pieces[used] = b"][..]";
                used += 1;
                operands[values - 1] = range_bases[ops];
                value_types[values - 1] = 4;
                at += 4;
            } else { return 1; }
            continue;
        }
        if ops > 0 && operators[ops - 1] == b"range_start" {
            if token != b".." || value_types[values - 1] != 2 { return 1; }
            operators[ops - 1] = b"range_end";
            values -= 1;
            pieces[used] = b").map_err(|_| LlmlangError::InvalidInput)?..usize::try_from(";
            used += 1;
            at += 1;
            expect_value = true;
            continue;
        }
        if ops > 0 && operators[ops - 1] == b"range_end" {
            if token != b"]" || value_types[values - 1] != 2 { return 1; }
            ops -= 1;
            operands[values - 1] = range_bases[ops];
            pieces[used] = b").map_err(|_| LlmlangError::InvalidInput)?).ok_or(LlmlangError::InvalidInput)?";
            used += 1;
            value_types[values - 1] = 4;
            at += 1;
            continue;
        }
        if ops > 0 && operators[ops - 1] == b"call" {
            let top = ops - 1;
            let base = call_bases[top];
            let ticket = call_tickets[top];
            let argument = call_counts[top];
            let arity = authority[ticket + 129] as USize;
            let expected = authority[ticket + 130 + argument] as USize;
            if values != base + 1 || value_types[base] != expected { return 1; }
            if token == b"," && argument + 1 < arity {
                call_counts[top] += 1;
                values = base;
                // Keep the call's first output fragment in the frame. The
                // next argument reuses this operand slot.
                operands[base] = call_starts[top];
                pieces[used] = b",";
                used += 1;
                expect_value = true;
            } else if token == b")" && argument + 1 == arity {
                pieces[used] = if call_handled[top] { &b")"[..] } else { &b")?"[..] };
                used += 1;
                operands[base] = call_starts[top];
                value_types[base] = authority[ticket + 128] as USize;
                ops -= 1;
                if call_handled[top] && (ops != 0 || body[at + 1] != b"{") { return 1; }
            } else { return 1; }
            at += 1;
            continue;
        }
    };
    let statement_finish = quote! {
        if values != 1 || need != 0 && value_types[0] != need { return 1; }
        if indexed_place {
            if body[at] != b"]" || body[at + 1] != b"=" { return 1; }
            pieces[used] = b").map_err(|_| LlmlangError::InvalidInput)?).ok_or(LlmlangError::InvalidInput)?;*__place=";
            used += 1;
            at += 2;
            store = place_type;
        } else if writing {
            if body[at] != b";" { return 1; }
            pieces[used] = b";";
            used += 1;
            at += 1;
            store = 0;
        } else if choosing || choice == 1 {
            if choice == 1 {
                if body[at] != b"{" { return 1; }
                pieces[used] = b"{";
                used += 1;
                at += 1;
                choice = 2;
            } else if choice == 2 {
                if body[at] != b"}" || body[at + 1] != b"else" || body[at + 2] != b"{" { return 1; }
                choice_type = value_types[0];
                pieces[used] = b"}else{";
                used += 1;
                at += 3;
                choice = 3;
            } else {
                if body[at] != b"}" || body[at + 1] != b";" { return 1; }
                names[bindings] = choice_local;
                types[bindings] = choice_type;
                mutable[bindings] = choice_mutable;
                bindings += 1;
                pieces[used] = b"};";
                used += 1;
                at += 2;
                choice = 0;
            }
        } else if in_match {
            bindings = arm_base;
            if discard_arm {
                pieces[used] = b")";
                used += 1;
            } else if match_result == 0 {
                match_result = value_types[0];
            }
            if body[at] == b"," {
                pieces[used] = b",";
                used += 1;
                at += 1;
            } else if !fallback { return 1; }
            if fallback {
                if body[at] != b"}" || match_result == 0 { return 1; }
                pieces[used] = if match_returns { &b"});"[..] } else { &b"}"[..] };
                used += 1;
                at += 1;
                if match_returns {
                    if body[at] != b"}" { return 1; }
                    returned = true;
                }
                if match_parent != empty {
                    if body[at] != b";" || match_result == 7 { return 1; }
                    names[bindings] = match_parent;
                    types[bindings] = match_result;
                    mutable[bindings] = match_mutable;
                    bindings += 1;
                    pieces[used] = b";";
                    used += 1;
                    at += 1;
                }
                in_match = false;
            }
        } else if pattern_match {
            if body[at] != b"{" || value_types[0] != 3 && value_types[0] != 5 && value_types[0] != 10 { return 1; }
            match_parent = local;
            match_mutable = mutable_local;
            match_scrutinee = value_types[0];
            match_result = if match_returns { result } else if local == empty { 7 } else { 0 };
            some_arm = false;
            none_arm = false;
            in_match = true;
            at += 1;
            pieces[used] = b"{";
            used += 1;
        } else if condition {
            if body[at] != b"{" { return 1; }
            depth += 1;
            pieces[used] = b"{";
            used += 1;
            at += 1;
        } else if explicit_match {
            if body[at] != b"{" || body[at + 1] != b"Ok" || body[at + 2] != b"("
                || body[at + 4] != b")" || body[at + 5] != b"=>" || body[at + 6] != body[at + 3]
                || body[at + 7] != b"," || body[at + 8] != b"Err" || body[at + 9] != b"("
                || body[at + 10] != b"_" || body[at + 11] != b")" || body[at + 12] != b"=>"
                || body[at + 13] != b"return" { return 1; }
            let parameter = body[at + 3];
            if parameter == empty || parameter == b"_" { return 1; }
            match parameter[0] {
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                _ => return 1,
            }
            pieces[used] = b"{Ok(value)=>value,Err(_)=>return Ok(";
            used += 1;
            recovered = local;
            names[bindings] = local;
            types[bindings] = value_types[0];
            mutable[bindings] = mutable_local;
            at += 14;
        } else if match_recovery {
            if body[at] != b"," || body[at + 1] != b"}" || body[at + 2] != b";" { return 1; }
            pieces[used] = b"),};";
            used += 1;
            at += 3;
            recovered = empty;
            bindings += 1;
        } else if local != empty || assignment {
            if body[at] != b";" { return 1; }
            if local != empty {
                names[bindings] = local;
                types[bindings] = value_types[0];
                mutable[bindings] = mutable_local;
                bindings += 1;
            }
            pieces[used] = if compound { &b").ok_or(LlmlangError::ArithmeticOverflow)?;"[..] } else { &b";"[..] };
            used += 1;
            at += 1;
        } else {
            if statement == b"return" {
                if body[at] != b";" { return 1; }
                at += 1;
            } else if body[at] != b"}" { return 1; }
            pieces[used] = b");";
            used += 1;
            if depth == 0 {
                if body[at] != b"}" { return 1; }
                returned = true;
            } else {
                terminal[depth - 1] = true;
            }
        }
    };
    (block_setup, statement_setup, operand_setup, special_atom, separators, statement_finish)
}


fn legacy_literal() -> TokenStream {
    quote! {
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
}

fn flow_literal() -> TokenStream {
    quote! {
        let negative = token == b"-";
        if negative { at += 1; }
        let literal = body[at];
        let width = slice::len(literal);
        let signed = width > 4 && &literal[width - 4..] == b"_i32";
        let wide = width > 4 && &literal[width - 4..] == b"_u64";
        let byte = width > 3 && &literal[width - 3..] == b"_u8";
        let digits = if signed || wide { width - 4 } else if byte { width - 3 } else { width };
        if digits == 0 || digits > 19 || negative && !signed { return 1; }
        let mut i: USize = 0;
        let mut number: USize = 0;
        let mut places: USize = 0;
        while i < digits {
            let ch = literal[i];
            i += 1;
            if ch == b'_' && places != 0 && i < digits { continue; }
            if ch < b'0' || ch > b'9' || places == 10 { return 1; }
            number = number * 10 + (ch - b'0') as USize;
            places += 1;
        }
        let contextual = if ops > 0 && ranks[ops - 1] == 0 && operators[ops - 1] == b"call" {
            (authority[call_tickets[ops - 1] + 130 + call_counts[ops - 1]]) as USize
        } else if values != 0 && ops != 0 && ranks[ops - 1] != 0 { value_types[values - 1] }
        else if ops > 0 && operators[ops - 1] == b"Err" { 3 }
        else if ops == 0 && (body[at + 1] == b"}" || body[at + 1] == b";" || body[at + 1] == b",") { need }
        else { 0 };
        ty = if signed { 1 } else if byte { 3 } else if wide { 6 }
            else if contextual == 3 || contextual == 6 || contextual == 1 { contextual } else { 2 };
        let bound = if negative { 2147483648 } else if ty == 1 { 2147483647 }
            else if ty == 3 { 255 } else { 4294967295 };
        if number > bound { return 1; }
        pieces[used] = if negative { &b"-"[..] } else { empty };
        pieces[used + 1] = literal;
        pieces[used + 2] = if signed || byte || wide { empty } else if ty == 1 { &b"i32"[..] }
            else if ty == 3 { &b"u8"[..] } else { &b"u64"[..] };
        used += 3;
        at += 1;
    }
}
