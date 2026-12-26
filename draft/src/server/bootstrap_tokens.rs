//! Independent U018 references for private consumers of the bootstrap token scanner.
use super::{bootstrap_path::literal, native, validation, Result};
use llmlang_spg::canonical_ast::{
    ArgumentRole::{Shared, Value},
    BodyType, BorrowRole,
    CheckedArithmetic::{Add, Subtract},
    Comparison::{self, Equal, Greater, Less, LessOrEqual, NotEqual},
    DirectCall, DirectCallSignature, Expression as E, Place, ScalarBody,
    ScalarType::{Usize, U8},
    Statement as S,
};
use quote::{quote, ToTokens};

pub(super) const ARCHIVE: &str = "../build/server/tests/fixtures/bootstrap_rust_compiller";
pub(super) const OWNER: &str = "bootstrap_rust_compiller";
pub(super) const EXPECTED: &str = "80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465";
pub(super) const OPERATOR: &str = "8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4";
pub(super) const BINARY: &str = "a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9";
pub(super) const TOKEN: &str = "5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f";
pub(super) const TOKEN_BODY: &str = "f3df7643d615f21861c58286608439026da9f776249663bfcfe09af98ca86a63";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

pub(super) fn check_token_emission(item: &syn::ItemFn) -> Result<()> {
    let token = native::source_symbol(TOKEN);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #token(input: &[u8], start: Usize, token: &[u8]) -> Usize {
            let length = <[_]>::len(&(input)[..]);
            let mut at = start;
            while at < length && (input[at] == b' ' || input[at] == b'\t' || input[at] == b'\r' || input[at] == b'\n') {
                at += 1;
            }
            let count = <[_]>::len(&(token)[..]);
            if at > length || count > length - at || &input[at..at + count] != token {
                return length + 1;
            }
            let end = at + count;
            if count > 0 && end < length {
                let word_end = match token[count - 1] {
                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => true,
                    _ => false,
                };
                if word_end {
                    match input[end] {
                        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | 128..=255 => return length + 1,
                        _ => (),
                    }
                }
            }
            end
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("changed bootstrap token scanner emission"));
    }
    Ok(())
}

pub(super) fn historical(id: &str, item: &syn::ItemFn) -> Result<ScalarBody> {
    let [expected, operator, binary, token] = [EXPECTED, OPERATOR, BINARY, TOKEN].map(native::source_symbol);
    let (reference, body): (syn::ItemFn, fn() -> ScalarBody) = match id {
        EXPECTED => (
            syn::parse_quote! {
                fn #expected(input: &[u8], start: Usize, expected: &[u8]) -> Usize {
                    let length = <[_]>::len(&(input)[..]);
                    let at = #token(input, start, b"\"");
                    if at > length || length - at < 65 || input[at + 64] != b'"' || &input[at..at + 64] != expected {
                        return length + 1;
                    }
                    at + 65
                }
            },
            expected_body,
        ),
        OPERATOR => (
            syn::parse_quote! {
                fn #operator(input: &[u8], start: Usize) -> u8 {
                    let length = <[_]>::len(&(input)[..]);
                    if #token(input, start, b"+") <= length {
                        b'+'
                    } else if #token(input, start, b"-") <= length {
                        b'-'
                    } else if #token(input, start, b"*") <= length {
                        b'*'
                    } else {
                        0
                    }
                }
            },
            operator_body,
        ),
        BINARY => (
            syn::parse_quote! {
                fn #binary(input: &[u8]) -> u8 {
                    let mut at = #token(input, 0, b"{");
                    at = #token(input, at, b"return");
                    at = #token(input, at, b"left");
                    let op = #operator(input, at);
                    at = #token(input, at, &[op][..]);
                    at = #token(input, at, b"right");
                    at = #token(input, at, b";");
                    at = #token(input, at, b"}");
                    at = #token(input, at, b"");
                    if at == <[_]>::len(&(input)[..]) { op } else { 0 }
                }
            },
            binary_body,
        ),
        _ => return Err(validation("unknown bootstrap token consumer")),
    };
    if item.to_token_stream().to_string() != reference.to_token_stream().to_string() {
        return Err(validation(format!("changed bootstrap token consumer {id}: {}", item.to_token_stream())));
    }
    Ok(body())
}

pub(super) fn slice() -> BodyType {
    BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared }
}

pub(super) fn var(id: u32) -> E {
    E::Binding { id }
}

pub(super) fn byte(value: u8) -> E {
    E::Integer { ty: U8, value: value.to_string() }
}

pub(super) fn compare(operator: Comparison, left: E, right: E) -> E {
    E::Compare { operator, left: Box::new(left), right: Box::new(right) }
}

pub(super) fn length(id: u32) -> S {
    S::Let { id, ty: BodyType::Scalar(Usize), initializer: E::SliceLen { operand: Box::new(var(0)) } }
}

pub(super) fn scan(start: E, token: E) -> E {
    E::DirectCall {
        reference: DirectCall { impl_hash: TOKEN.into(), required_contract_hash: CONTRACT.into() },
        signature: DirectCallSignature::Borrowed {
            parameters: vec![slice(), BodyType::Scalar(Usize), slice()],
            argument_roles: vec![Shared, Value, Shared],
            result: BodyType::Scalar(Usize),
        },
        arguments: vec![var(0), start, token],
    }
}

fn expected_body() -> ScalarBody {
    let [expected, len, at] = [2, 3, 4];
    let word = |n: u8| E::Integer { ty: Usize, value: n.to_string() };
    let plus =
        |id, n| E::CheckedArithmetic { operator: Add, left: Box::new(var(id)), right: Box::new(word(n)) };
    let or = |left, right| E::LogicalOr { left: Box::new(left), right: Box::new(right) };
    // Short-circuit before subtracting the failure sentinel or indexing past the end.
    let remaining =
        E::CheckedArithmetic { operator: Subtract, left: Box::new(var(len)), right: Box::new(var(at)) };
    let too_short = or(compare(Greater, var(at), var(len)), compare(Less, remaining, word(65)));
    let closing = E::Index { base: Box::new(var(0)), index: Box::new(plus(at, 64)) };
    let content =
        E::RangeSlice { base: Box::new(var(0)), start: Box::new(var(at)), end: Some(Box::new(plus(at, 64))) };
    let invalid =
        or(or(too_short, compare(NotEqual, closing, byte(b'"'))), compare(NotEqual, content, var(expected)));
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice(), BodyType::Scalar(Usize), slice()],
        result: BodyType::Scalar(Usize),
        statements: vec![
            length(len),
            S::Let { id: at, ty: BodyType::Scalar(Usize), initializer: scan(var(1), literal(b"\"")) },
            S::If {
                condition: invalid,
                then_branch: vec![S::Return { value: plus(len, 1) }],
                else_branch: vec![],
            },
            S::Return { value: plus(at, 65) },
        ],
    }
}

fn operator_body() -> ScalarBody {
    let len = 2;
    // Each attempt restarts at the supplied offset, even after an unsuccessful scan.
    let mut choice = S::Return { value: byte(0) };
    for symbol in [b'+', b'-', b'*'].into_iter().rev() {
        choice = S::If {
            condition: compare(LessOrEqual, scan(var(1), literal(&[symbol])), var(len)),
            then_branch: vec![S::Return { value: byte(symbol) }],
            else_branch: vec![choice],
        };
    }
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice(), BodyType::Scalar(Usize)],
        result: BodyType::Scalar(U8),
        statements: vec![length(len), choice],
    }
}

fn binary_body() -> ScalarBody {
    let [input, at, op] = [0, 1, 2];
    let start = E::Integer { ty: Usize, value: "0".into() };
    let advance = |token| S::Assign { place: Place::Local { id: at }, value: scan(var(at), token) };
    let operator = E::DirectCall {
        reference: DirectCall { impl_hash: OPERATOR.into(), required_contract_hash: CONTRACT.into() },
        signature: DirectCallSignature::Borrowed {
            parameters: vec![slice(), BodyType::Scalar(Usize)],
            argument_roles: vec![Shared, Value],
            result: BodyType::Scalar(U8),
        },
        arguments: vec![var(input), var(at)],
    };
    // The operator lookup leaves the cursor in place. The scanner then
    // consumes the returned byte and scans an empty token after the brace.
    let operator_token = E::ArrayLiteral { length: 1, elements: vec![var(op)] };
    let end = E::SliceLen { operand: Box::new(var(input)) };
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice()],
        result: BodyType::Scalar(U8),
        statements: vec![
            S::Let { id: at, ty: BodyType::Scalar(Usize), initializer: scan(start, literal(b"{")) },
            advance(literal(b"return")),
            advance(literal(b"left")),
            S::Let { id: op, ty: BodyType::Scalar(U8), initializer: operator },
            advance(operator_token),
            advance(literal(b"right")),
            advance(literal(b";")),
            advance(literal(b"}")),
            advance(literal(b"")),
            S::If {
                condition: compare(Equal, var(at), end),
                then_branch: vec![S::Return { value: var(op) }],
                else_branch: vec![S::Return { value: byte(0) }],
            },
        ],
    }
}

#[test]
fn token_consumers_require_exact_scans_bounds_and_returns() -> Result<()> {
    use super::{
        framing_projection::{emitted, lower_entry},
        native_projection::PACKAGES,
        Server,
    };
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let bootstrap = lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let [token, other, operator] = [TOKEN, EXPECTED, OPERATOR].map(native::source_symbol);
    for id in [EXPECTED, OPERATOR, BINARY] {
        let item = emitted(&file, native::source_symbol(id))?;
        historical(id, item)?.body_hash().map_err(validation)?;
        assert!(historical(TOKEN, item).is_err());
        let source = item.to_token_stream().to_string();
        let mut edits = vec![(quote!(#token), quote!(#other))];
        if id != BINARY {
            edits.extend([
                (quote!(start: Usize), quote!(start: u8)),
                (quote!(input, start), quote!(input, 0)),
            ]);
        }
        if id == EXPECTED {
            edits.extend([
                (quote!(b"\""), quote!(b"")),
                (quote!(at > length || length - at < 65), quote!(length - at < 65 || at > length)),
                (quote!(input[at + 64]), quote!(input[at + 63])),
                (quote!(&input[at..at + 64]), quote!(&input[at..at + 65])),
                (quote!(!= expected), quote!(!= input)),
                (quote!(return length + 1), quote!(return length)),
                (quote!(at + 65), quote!(at + 64)),
            ]);
        } else if id == OPERATOR {
            edits.extend([
                (quote!(b"+"), quote!(b"-")),
                (quote!(<= length), quote!(< length)),
                (quote!(b'-'), quote!(b'+')),
                (quote!(b"*"), quote!(b"/")),
                (quote!(else { 0 }), quote!(else { 1 })),
            ]);
        } else {
            edits.extend([
                (quote!(input, 0), quote!(input, 1)),
                (quote!(#operator(input, at)), quote!(#operator(input, 0))),
                (quote!(#operator), quote!(#other)),
                (quote!(&[op][..]), quote!(&[op][1..])),
                (quote!(&[op][..]), quote!(b"+")),
                (quote!(b"right"), quote!(b"left")),
                (quote!(b""), quote!(b" ")),
                (quote!(at ==), quote!(at <=)),
                (quote!({ op }), quote!({ 0 })),
            ]);
            let mut swapped = item.clone();
            swapped.block.stmts.swap(1, 2);
            assert!(historical(id, &swapped).is_err());
            let mut missing_scan = item.clone();
            missing_scan.block.stmts.remove(8);
            assert!(historical(id, &missing_scan).is_err());
        }
        for (from, to) in edits {
            let changed = source.replacen(&from.to_string(), &to.to_string(), 1);
            assert_ne!(source, changed, "missing token pattern {from}");
            let changed = syn::parse_str(&changed).map_err(validation)?;
            assert!(historical(id, &changed).is_err(), "accepted {from} replaced by {to}");
        }
    }
    Ok(())
}
