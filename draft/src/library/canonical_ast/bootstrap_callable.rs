//! Closed LLMLang grammar for the first bootstrap callable bodies.

use crate::{invalid, Result};
use quote::ToTokens;
use syn::{parse_quote, Block, Expr, ExprIf, Stmt};

pub const VERSION: &str = "bootstrap-callable/v1";
pub const TYPED_VERSION: &str = "bootstrap-callable/v2";
pub const FLOW_VERSION: &str = "bootstrap-callable/v3";
pub const HOSTED_VERSION: &str = "bootstrap-callable/v6";
pub const OWNER_VERSION: &str = "bootstrap-callable/v5";
pub const VECTOR_VERSION: &str = "bootstrap-callable/v4";
pub const INTERNAL: &[u8] = b"--internal-bootstrap-callable-v1";

fn statement() -> Stmt {
    let internal = syn::LitByteStr::new(INTERNAL, proc_macro2::Span::call_site());
    parse_quote! {
        if slice::len(args) == 4 && &args[0][..] == #internal {
            let callable_implementation = &args[1][..];
            if slice::len(callable_implementation) != 64 { return 1; }
            let mut digit: USize = 0;
            while digit < 64 {
                match callable_implementation[digit] {
                    b'0'..=b'9' | b'a'..=b'f' => (),
                    _ => return 1,
                }
                digit += 1;
            }

            let inputs = [&args[2][..], &args[3][..]];
            let empty = &b""[..];
            let mut tokens = [[empty; 96]; 2];
            let mut counts = [0 as USize; 2];
            let mut stream: USize = 0;
            while stream < 2 {
                let source = inputs[stream];
                let length = slice::len(source);
                if length > 512 { return 1; }
                let mut cursor: USize = 0;
                while cursor < length {
                    let start = cursor;
                    let first = source[cursor];
                    cursor += 1;
                    match first {
                        b' ' | b'\t' | b'\r' | b'\n' => continue,
                        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => {
                            while cursor < length {
                                match source[cursor] {
                                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => cursor += 1,
                                    _ => break,
                                }
                            }
                        }
                        b'<' | b'>' | b'=' | b'!' => {
                            if cursor < length && source[cursor] == b'=' { cursor += 1; }
                        }
                        b'(' | b')' | b'{' | b'}' | b':' | b',' | b'-' | b';' => (),
                        _ => return 1,
                    }
                    if counts[stream] == 96 { return 1; }
                    tokens[stream][counts[stream]] = &source[start..cursor];
                    counts[stream] += 1;
                }
                stream += 1;
            }

            let prototype = &tokens[0][..counts[0]];
            let body = &tokens[1][..counts[1]];
            let body_length = slice::len(body);
            let mut pieces = [empty; 128];
            pieces[0] = b"pub fn llmlang_source_";
            pieces[1] = callable_implementation;
            let mut used: USize = 3;
            let scalar = slice::len(prototype) == 12 && prototype == [
                &b"("[..], prototype[1], b":", b"I32", b",", prototype[5], b":",
                b"I32", b")", b"-", b">", b"I32",
            ];
            let owned = slice::len(prototype) == 11 && prototype == [
                &b"("[..], prototype[1], b":", b"Allocation", b"<", b"U8", b">", b")",
                b"-", b">", b"ByteVec",
            ];
            if !scalar && !owned { return 1; }

            // Resolve names to parameter slots. Rust identifiers come from
            // the slots; the source identifiers remain in the named record.
            let parameters = [prototype[1], prototype[if scalar { 5 } else { 1 }]];
            let mut slot: USize = 0;
            while slot < 2 {
                let parameter = parameters[slot];
                if slice::len(parameter) == 0 || parameter == b"_" { return 1; }
                match parameter[0] {
                    b'a'..=b'z' | b'A'..=b'Z' | b'_' => (),
                    _ => return 1,
                }
                slot += 1;
            }
            if owned {
                if body_length != 9 || body != [
                    &b"{"[..], b"allocation", b":", b":", b"into_values", b"(",
                    parameters[0], b")", b"}",
                ] { return 1; }
                pieces[2] = b"(p0: Allocation<u8>) -> core::result::Result<Vec<u8>, LlmlangError> { Ok(";
                pieces[3] = b"crate::llmlang_allocation_into_values(p0)) }";
                used = 4;
            } else {
                if parameters[0] == parameters[1] || body_length == 0 || body[0] != b"{" { return 1; }
                pieces[2] = b"(p0: i32, p1: i32) -> core::result::Result<i32, LlmlangError> {";
                let mut at: USize = 1;
                loop {
                    if at >= body_length || used > 118 { return 1; }
                    let guard = body[at] == b"if";
                    let value;
                    if guard {
                        if body_length - at < 9 || body[at + 4] != b"{" || body[at + 5] != b"return"
                            || body[at + 7] != b";" || body[at + 8] != b"}" { return 1; }
                        let left = body[at + 1];
                        let op = body[at + 2];
                        let right = body[at + 3];
                        if (left != parameters[0] && left != parameters[1])
                            || (right != parameters[0] && right != parameters[1])
                            || (op != b"<" && op != b"<=" && op != b">" && op != b">="
                                && op != b"==" && op != b"!=") { return 1; }
                        pieces[used] = b"if ";
                        pieces[used + 1] = if left == parameters[0] { &b"p0 "[..] } else { &b"p1 "[..] };
                        pieces[used + 2] = op;
                        pieces[used + 3] = if right == parameters[0] { &b" p0"[..] } else { &b" p1"[..] };
                        pieces[used + 4] = b" {";
                        used += 5;
                        value = body[at + 6];
                        at += 9;
                    } else {
                        if body_length - at != 4 || body[at] != b"return"
                            || body[at + 2] != b";" || body[at + 3] != b"}" { return 1; }
                        value = body[at + 1];
                    }

                    // A decimal i32 literal is checked before its digits can
                    // reach the Rust output. Parameter reads use their slots.
                    let rendered = if value == parameters[0] {
                        &b"p0"[..]
                    } else if value == parameters[1] {
                        &b"p1"[..]
                    } else {
                        let length = slice::len(value);
                        if length < 5 || length > 14 || &value[length - 4..] != b"_i32" { return 1; }
                        let mut number: USize = 0;
                        let mut i: USize = 0;
                        while i < length - 4 {
                            let byte = value[i];
                            if byte < b'0' || byte > b'9' { return 1; }
                            number = number * 10 + (byte - b'0') as USize;
                            i += 1;
                        }
                        if number > 2147483647 { return 1; }
                        value
                    };
                    pieces[used] = b"return Ok(";
                    pieces[used + 1] = rendered;
                    pieces[used + 2] = b");}";
                    used += 3;
                    if !guard { break; }
                }
            }

            let mut needed: USize = 0;
            let mut piece: USize = 0;
            while piece < used {
                let length = slice::len(pieces[piece]);
                if length > 4096 - needed { return 2; }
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

pub fn authored(source: &str) -> Result<String> {
    let mut block: Block = syn::parse_str(source).map_err(|error| invalid(error.to_string()))?;
    if take(&mut block)?.is_some() {
        return Err(invalid("duplicate bootstrap callable lowering"));
    }
    super::bootstrap_launcher::use_flow_command_window(&mut block)?;
    block.stmts.insert(0, statement());
    block.stmts.insert(0, super::bootstrap_callable_typed::hosted_statement());
    Ok(block.to_token_stream().to_string())
}

pub struct Callable {
    pub hosted: Option<ExprIf>,
    pub owner: Option<ExprIf>,
    pub vector: Option<ExprIf>,
    pub typed: Option<ExprIf>,
    pub flow: Option<ExprIf>,
    pub legacy: ExprIf,
}

impl Callable {
    pub fn version(&self) -> &'static str {
        if self.hosted.is_some() { HOSTED_VERSION }
        else if self.owner.is_some() { OWNER_VERSION }
        else if self.vector.is_some() { VECTOR_VERSION }
        else if self.flow.is_some() { FLOW_VERSION }
        else if self.typed.is_some() { TYPED_VERSION }
        else { VERSION }
    }
}

pub fn take(block: &mut Block) -> Result<Option<Callable>> {
    let hosted = take_branch(block, "hosted_callable_implementation", super::bootstrap_callable_typed::hosted_statement)?;
    let owner = take_branch(block, "owner_callable_implementation", super::bootstrap_callable_typed::owner_statement)?;
    let vector = take_branch(block, "vector_callable_implementation", super::bootstrap_callable_typed::vector_statement)?;
    let flow = take_branch(block, "flow_callable_implementation", super::bootstrap_callable_typed::flow_statement)?;
    let typed = take_branch(block, "typed_callable_implementation", super::bootstrap_callable_typed::statement)?;
    let legacy = take_branch(block, "callable_implementation", statement)?;
    if [hosted.is_some(), owner.is_some(), vector.is_some(), flow.is_some(), typed.is_some()].into_iter().filter(|present| *present).count() > 1 {
        return Err(invalid("conflicting bootstrap callable lowering profiles"));
    }
    match legacy {
        Some(legacy) => Ok(Some(Callable { hosted, owner, vector, typed, flow, legacy })),
        None if typed.is_some() || flow.is_some() || vector.is_some() || owner.is_some() || hosted.is_some() => Err(invalid("missing bootstrap allocation-transfer grammar")),
        None => Ok(None),
    }
}

fn take_branch(block: &mut Block, marker: &str, statement: fn() -> Stmt) -> Result<Option<ExprIf>> {
    let Some(Stmt::Expr(Expr::If(branch), None)) = block.stmts.first() else {
        return Ok(None);
    };
    let Some(Stmt::Local(first)) = branch.then_branch.stmts.first() else {
        return Ok(None);
    };
    if !matches!(&first.pat, syn::Pat::Ident(ident) if ident.ident == marker) {
        return Ok(None);
    }
    if block.stmts[0].to_token_stream().to_string() != statement().to_token_stream().to_string() {
        return Err(invalid("changed bootstrap callable lowering operations"));
    }
    let branch = branch.clone();
    block.stmts.remove(0);
    Ok(Some(branch))
}
