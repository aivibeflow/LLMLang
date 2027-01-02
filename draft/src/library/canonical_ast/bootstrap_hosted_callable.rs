//! Lower already verified hosted bodies using their sealed call ABI and named tokens.
use proc_macro2::TokenStream;
use quote::quote;

pub(super) fn emit(
    results: &(String, String), subject: &TokenStream, fragments: &syn::Index, archived: Option<&syn::LitByteStr>,
) -> TokenStream {
    let nested_module = if let Some(slot) = archived {
        // v6 recorded the exact nested I/O spelling of the launcher.
        let mut name = slot.value();
        name.extend_from_slice(b".io");
        let module = syn::LitByteStr::new(&name, proc_macro2::Span::call_site());
        quote! { token == #slot && member == b"io" && module == #module }
    } else {
        quote! {
            let boundary = slice::len(token);
            boundary > 0 && boundary + 1 < module_width && module[boundary] == b'.'
                && token == &module[..boundary] && member == &module[boundary + 1..]
        }
    };
    let read = syn::LitByteStr::new(
        format!("Constant_{}", results.0).as_bytes(),
        proc_macro2::Span::call_site(),
    );
    let io_error = syn::LitByteStr::new(
        format!("Constant_{}", results.1).as_bytes(),
        proc_macro2::Span::call_site(),
    );
    quote! {
        // The package admission gate binds the full named body to an
        // independently checked hosted proof before choosing this ABI.
        let prototype = &tokens[0];
        let body = &tokens[1];
        let launcher = member_abi == 3;
        if launcher {
            if counts[0] != 8 || prototype[0] != b"(" || prototype[2] != b":"
                || prototype[3] != b"LaunchArgs" || prototype[4] != b")"
                || prototype[5] != b"-" || prototype[6] != b">" || prototype[7] != b"ExitStatus" { return 1; }
        } else if counts[0] != 5 || prototype[0] != b"(" || prototype[1] != b")"
            || prototype[2] != b"-" || prototype[3] != b">" || prototype[4] != b"U8" { return 1; }
        pieces[0] = b"pub fn llmlang_source_";
        pieces[1] = #subject;
        pieces[2] = b"(";
        used = 3;
        if launcher {
            if prototype[1] == empty || prototype[1] == b"_" { return 1; }
            pieces[used] = prototype[1];
            pieces[used + 1] = b": Vec<Vec<u8>>) -> core::result::Result<i32, LlmlangError> ";
            used += 2;
        } else {
            pieces[used] = b") -> core::result::Result<u8, LlmlangError> ";
            used += 1;
        }

        // Find the final checked status expression, accounting for nested
        // blocks and the byte literals already kept whole by the lexer.
        if counts[1] < 4 || body[0] != b"{" || body[counts[1] - 1] != b"}"
            || body[counts[1] - 2] != b"}" { return 1; }
        let mut tail: USize = 0;
        let mut tail_body: USize = 0;
        let mut height: USize = 0;
        let mut at: USize = 0;
        while at < counts[1] {
            let token = body[at];
            if height == 1 && token == b"match" {
                tail = at;
                tail_body = 0;
            }
            if token == b"{" {
                if height == 1 && tail != 0 && tail_body == 0 { tail_body = at; }
                height += 1;
            }
            if token == b"}" {
                if height == 0 { return 1; }
                height -= 1;
                if height == 1 && at + 2 != counts[1] {
                    tail = 0;
                    tail_body = 0;
                }
            }
            at += 1;
        }
        if height != 0 || tail == 0 || tail_body == 0 { return 1; }

        // A frame holds delimiter kind, checked call propagation and the
        // pending status conversion in the current expression scope.
        let mut delimiters = [empty; 128];
        let mut checked_calls = [false; 128];
        let mut returns = [false; 128];
        let mut depth: USize = 0;
        let mut pending_call = false;
        at = 0;
        while at < counts[1] {
            if used > #fragments - 10 { return 2; }
            let token = body[at];
            if at == tail {
                pieces[used] = b"Ok(";
                used += 1;
            }
            if depth != 0 && returns[depth - 1]
                && (token == b";" || token == b"," || token == b"}") {
                returns[depth - 1] = false;
                pieces[used] = b")";
                used += 1;
            }
            if at + 1 == counts[1] {
                pieces[used] = b")";
                used += 1;
            }
            if token == b"return" {
                if depth == 0 || returns[depth - 1] { return 1; }
                returns[depth - 1] = true;
                pieces[used] = b"return Ok(";
                used += 1;
                at += 1;
                continue;
            }

            if body[at + 1] == b":" && body[at + 2] == b":" {
                let member = body[at + 3];
                let nested = body[at + 4] == b":" && body[at + 5] == b":";
                let name = if nested { body[at + 6] } else { member };
                let open = at + if nested { 7 } else { 4 };
                if body[open] == b"(" && !nested && token == b"slice" && name == b"len" {
                    if launcher && body[open + 1] == prototype[1] && body[open + 2] == b")" {
                        pieces[used] = b"<[_]>::len(&";
                        pieces[used + 1] = prototype[1];
                        pieces[used + 2] = b"[..]) ";
                        used += 3;
                        at = open + 3;
                    } else {
                        pieces[used] = b"<[_]>::len";
                        used += 1;
                        at = open;
                    }
                    continue;
                }
                if body[open] == b"(" && !nested && token == b"allocation" {
                    pieces[used] = match name {
                        b"try_values" => &b"llmlang_allocate_values"[..],
                        b"into_values" => &b"llmlang_allocation_into_values"[..],
                        b"push" => &b"llmlang_allocation_push"[..],
                        b"capacity" => &b"llmlang_allocation_capacity"[..],
                        b"len" => &b"llmlang_allocation_len"[..],
                        _ => return 1,
                    };
                    used += 1;
                    at = open;
                    continue;
                }
                if token == #read || token == #io_error {
                    if nested { return 1; }
                    if token == #read && name != b"Bytes" && name != b"Eof"
                        || token == #io_error && name != b"Interrupted" { return 1; }
                    pieces[used] = token;
                    pieces[used + 1] = b"::";
                    pieces[used + 2] = name;
                    pieces[used + 3] = b" ";
                    used += 4;
                    at += 4;
                    continue;
                }
                if body[open] != b"(" { return 1; }
                let mut ticket: USize = 0;
                let mut selection = authority_length;
                while ticket < authority_length {
                    let module_width = authority[ticket + 146] as USize;
                    let name_width = authority[ticket + 147] as USize;
                    if module_width != 0 && name_width != 0 && module_width + name_width <= 94 {
                        let start = ticket + 148;
                        let end = start + module_width;
                        let module = &authority[start..end];
                        let matches = if nested {
                            #nested_module
                        } else { token == module };
                        if matches && name == &authority[end..end + name_width] {
                            if selection != authority_length { return 1; }
                            selection = ticket;
                        }
                    }
                    ticket += 242;
                }
                if selection == authority_length || authority[selection + 128] != 1 { return 1; }
                pieces[used] = b"llmlang_source_";
                pieces[used + 1] = &authority[selection..selection + 64];
                used += 2;
                pending_call = true;
                at = open;
                continue;
            }

            if token == b"(" || token == b"[" || token == b"{" {
                if depth == 128 { return 1; }
                delimiters[depth] = if token == b"(" { &b")"[..] }
                    else if token == b"[" { &b"]"[..] } else { &b"}"[..] };
                returns[depth] = false;
                checked_calls[depth] = pending_call;
                pending_call = false;
                depth += 1;
            } else if token == b")" || token == b"]" || token == b"}" {
                if depth == 0 || token != delimiters[depth - 1] || returns[depth - 1] { return 1; }
                depth -= 1;
                if checked_calls[depth] {
                    pieces[used] = b")? ";
                    used += 1;
                    at += 1;
                    continue;
                }
            }
            pieces[used] = match token {
                b"USize" => &b"usize"[..],
                b"U8" => &b"u8"[..],
                b"I32" => &b"i32"[..],
                b"Bool" => &b"bool"[..],
                _ => token,
            };
            pieces[used + 1] = b" ";
            used += 2;
            at += 1;
        }
        if depth != 0 || pending_call { return 1; }
    }
}
