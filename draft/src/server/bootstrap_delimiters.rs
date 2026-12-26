//! Independent U018 references for the counted bootstrap token consumers.
use super::{
    bootstrap_path::{literal, CONTRACT},
    bootstrap_tokens::{byte, compare, length, scan, slice, var, EXPECTED, OPERATOR},
    native, validation, Result,
};
use llmlang_spg::canonical_ast::{
    ArgumentRole::{Shared, Value},
    BodyType, BorrowRole,
    CheckedArithmetic::Add,
    Comparison::{Equal, Less, LessOrEqual, NotEqual},
    DirectCall, DirectCallSignature, Expression as E, LoopDirection, LoopMeasure, Place, ScalarBody,
    ScalarType::{Bool, Usize, U8},
    Statement as S,
};
use quote::ToTokens;

pub(super) const DELTA: &str = "407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690";
pub(super) const GUARD: &str = "dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9";

pub(super) fn historical(id: &str, item: &syn::ItemFn) -> Result<ScalarBody> {
    let [function, token, quoted, operator] =
        [id, super::bootstrap_tokens::TOKEN, EXPECTED, OPERATOR].map(native::source_symbol);
    let (reference, build): (syn::ItemFn, fn() -> ScalarBody) = match id {
        GUARD => (
            syn::parse_quote! {
                fn #function(input: &[u8], result: &mut [u8]) -> bool {
                    let length = <[_]>::len(&(input)[..]);
                    if <[_]>::len(&(result)[..]) != 4 { return false; }
                    let mut at = #token(input, 0, b"{");
                    at = #token(input, at, b"if");
                    let mut slot: Usize = 0;
                    while slot < 2 {
                        let on_length = #token(input, at, b"length");
                        if on_length <= length {
                            result[slot] = 0;
                            at = on_length;
                        } else {
                            result[slot] = 1;
                            at = #token(input, at, b"capacity");
                        }
                        let delimiter = if slot == 0 { &b"<"[..] } else { &b"{"[..] };
                        at = #token(input, at, delimiter);
                        slot += 1;
                    }
                    while slot < 4 {
                        at = #token(input, at, b"return");
                        let on_zero = #token(input, at, b"0_i32");
                        if on_zero <= length {
                            result[slot] = 0;
                            at = on_zero;
                        } else {
                            result[slot] = 1;
                            at = #token(input, at, b"1_i32");
                        }
                        at = #token(input, at, b";");
                        at = #token(input, at, b"}");
                        slot += 1;
                    }
                    #token(input, at, b"") == length
                }
            },
            guard_body,
        ),
        DELTA => (
            syn::parse_quote! {
                fn #function(input: &[u8], implementation: &[u8], contract: &[u8], result: &mut [u8]) -> bool {
                    let length = <[_]>::len(&(input)[..]);
                    if <[_]>::len(&(result)[..]) != 3 { return false; }
                    let mut at = #token(input, 0, b"{");
                    at = #token(input, at, b"let");
                    at = #token(input, at, b"delta");
                    at = #token(input, at, b"=");
                    at = #token(input, at, b"call");
                    at = #token(input, at, b"(");
                    at = #quoted(input, at, implementation);
                    at = #token(input, at, b",");
                    at = #quoted(input, at, contract);
                    at = #token(input, at, b",");
                    let mut argument: Usize = 0;
                    while argument < 2 {
                        let left = #token(input, at, b"left");
                        if left <= length {
                            result[argument] = 0;
                            at = left;
                        } else {
                            result[argument] = 1;
                            at = #token(input, at, b"right");
                        }
                        let delimiter = if argument == 0 { &b","[..] } else { &b")"[..] };
                        at = #token(input, at, delimiter);
                        argument += 1;
                    }
                    at = #token(input, at, b";");
                    at = #token(input, at, b"return");
                    at = #token(input, at, b"delta");
                    let op = #operator(input, at);
                    result[2] = op;
                    at = #token(input, at, &[op][..]);
                    at = #token(input, at, b"1_i32");
                    at = #token(input, at, b";");
                    at = #token(input, at, b"}");
                    at = #token(input, at, b"");
                    op != 0 && at == length
                }
            },
            delta_body,
        ),
        _ => return Err(validation("unknown bootstrap delimiter consumer")),
    };
    if item.to_token_stream().to_string() != reference.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed bootstrap delimiter consumer {id}: {}",
            item.to_token_stream()
        )));
    }
    Ok(build())
}

fn word(value: u8) -> E {
    E::Integer {
        ty: Usize,
        value: value.to_string(),
    }
}

fn local(id: u32, initializer: E) -> S {
    S::Let {
        id,
        ty: BodyType::Scalar(Usize),
        initializer,
    }
}

fn assign(id: u32, value: E) -> S {
    S::Assign {
        place: Place::Local { id },
        value,
    }
}

fn write(result: u32, index: E, value: E) -> S {
    S::Assign {
        place: Place::Element {
            base: Box::new(var(result)),
            index: Box::new(index),
        },
        value,
    }
}

fn advance(at: u32, token: &[u8]) -> S {
    assign(at, scan(var(at), literal(token)))
}

fn begin(result: u32, len: u32, at: u32, output_size: u8) -> Vec<S> {
    let size = E::SliceLen {
        operand: Box::new(var(result)),
    };
    vec![
        length(len),
        S::If {
            condition: compare(NotEqual, size, word(output_size)),
            then_branch: vec![S::Return {
                value: E::Bool { value: false },
            }],
            else_branch: vec![],
        },
        local(at, scan(word(0), literal(b"{"))),
    ]
}

fn counted(counter: u32, bound: u8, mut body: Vec<S>) -> S {
    body.push(assign(
        counter,
        E::CheckedArithmetic {
            operator: Add,
            left: Box::new(var(counter)),
            right: Box::new(word(1)),
        },
    ));
    S::While {
        condition: compare(Less, var(counter), word(bound)),
        body,
        measure: LoopMeasure {
            counter,
            bound: word(bound),
            direction: LoopDirection::IncrementToBound,
        },
    }
}

fn scan_alternatives(result: u32, len: u32, at: u32, slot: u32, first: u32, tokens: [&[u8]; 2]) -> [S; 2] {
    [
        local(first, scan(var(at), literal(tokens[0]))),
        S::If {
            condition: compare(LessOrEqual, var(first), var(len)),
            then_branch: vec![write(result, var(slot), byte(0)), assign(at, var(first))],
            else_branch: vec![write(result, var(slot), byte(1)), advance(at, tokens[1])],
        },
    ]
}

fn delimiters(slot: u32, at: u32, delimiter: u32, first: &[u8], second: &[u8]) -> [S; 3] {
    let joined = 1 << 31;
    let arm = |token| {
        vec![S::TempLet {
            id: joined,
            ty: slice(),
            initializer: literal(token),
        }]
    };
    [
        S::If {
            condition: compare(Equal, var(slot), word(0)),
            then_branch: arm(first),
            else_branch: arm(second),
        },
        S::Let {
            id: delimiter,
            ty: slice(),
            initializer: var(joined),
        },
        assign(at, scan(var(at), var(delimiter))),
    ]
}

fn mutable_result() -> BodyType {
    BodyType::Sequence {
        element: Box::new(BodyType::Scalar(U8)),
        role: BorrowRole::Exclusive,
    }
}

fn guard_body() -> ScalarBody {
    let [result, len, at, slot, on_length, delimiter, on_zero] = [1, 2, 3, 4, 5, 6, 7];
    let mut statements = begin(result, len, at, 4);
    statements.extend([advance(at, b"if"), local(slot, word(0))]);

    let mut test = scan_alternatives(result, len, at, slot, on_length, [b"length", b"capacity"]).to_vec();
    test.extend(delimiters(slot, at, delimiter, b"<", b"{"));
    statements.push(counted(slot, 2, test));

    let mut returns = vec![advance(at, b"return")];
    returns.extend(scan_alternatives(
        result,
        len,
        at,
        slot,
        on_zero,
        [b"0_i32", b"1_i32"],
    ));
    returns.extend([advance(at, b";"), advance(at, b"}")]);
    statements.push(counted(slot, 4, returns));
    statements.push(S::Return {
        value: compare(Equal, scan(var(at), literal(b"")), var(len)),
    });
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice(), mutable_result()],
        result: BodyType::Scalar(Bool),
        statements,
    }
}

fn delta_body() -> ScalarBody {
    let [implementation, contract, result, len, at, argument, left, delimiter, op] =
        [1, 2, 3, 4, 5, 6, 7, 8, 9];
    let quoted = |expected| E::DirectCall {
        reference: DirectCall {
            impl_hash: EXPECTED.into(),
            required_contract_hash: CONTRACT.into(),
        },
        signature: DirectCallSignature::Borrowed {
            parameters: vec![slice(), BodyType::Scalar(Usize), slice()],
            argument_roles: vec![Shared, Value, Shared],
            result: BodyType::Scalar(Usize),
        },
        arguments: vec![var(0), var(at), var(expected)],
    };
    let operator = E::DirectCall {
        reference: DirectCall {
            impl_hash: OPERATOR.into(),
            required_contract_hash: CONTRACT.into(),
        },
        signature: DirectCallSignature::Borrowed {
            parameters: vec![slice(), BodyType::Scalar(Usize)],
            argument_roles: vec![Shared, Value],
            result: BodyType::Scalar(U8),
        },
        arguments: vec![var(0), var(at)],
    };

    let mut statements = begin(result, len, at, 3);
    for token in [b"let".as_slice(), b"delta", b"=", b"call", b"("] {
        statements.push(advance(at, token));
    }
    statements.extend([
        assign(at, quoted(implementation)),
        advance(at, b","),
        assign(at, quoted(contract)),
        advance(at, b","),
        local(argument, word(0)),
    ]);

    let mut arguments = scan_alternatives(result, len, at, argument, left, [b"left", b"right"]).to_vec();
    arguments.extend(delimiters(argument, at, delimiter, b",", b")"));
    statements.push(counted(argument, 2, arguments));
    statements.extend([
        advance(at, b";"),
        advance(at, b"return"),
        advance(at, b"delta"),
        S::Let {
            id: op,
            ty: BodyType::Scalar(U8),
            initializer: operator,
        },
        write(result, word(2), var(op)),
        assign(
            at,
            scan(
                var(at),
                E::ArrayLiteral {
                    length: 1,
                    elements: vec![var(op)],
                },
            ),
        ),
    ]);
    for token in [b"1_i32".as_slice(), b";", b"}", b""] {
        statements.push(advance(at, token));
    }
    statements.push(S::Return {
        value: E::LogicalAnd {
            left: Box::new(compare(NotEqual, var(op), byte(0))),
            right: Box::new(compare(Equal, var(at), var(len))),
        },
    });
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice(), slice(), slice(), mutable_result()],
        result: BodyType::Scalar(Bool),
        statements,
    }
}

#[test]
fn delimiter_calls_keep_branch_order_cursor_and_result_writes() -> Result<()> {
    use super::{
        bootstrap_calls,
        bootstrap_tokens::{OWNER, TOKEN},
        callable_source,
        framing_projection::{emitted, lower_entry},
        native_projection::PACKAGES,
        Server,
    };
    use quote::quote;

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?
        .0
        .package();
    let boot = lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&boot.output.source).map_err(validation)?;
    let imports = bootstrap_calls::byte_vectors(&package)?;
    let token = native::source_symbol(TOKEN);
    let quote = native::source_symbol(EXPECTED);

    for (id, first, second, counter) in [(GUARD, "<", "{", "slot"), (DELTA, ",", ")", "argument")] {
        let row = &package.tables["functions"][id];
        let signature = package.function_signature(row).map_err(validation)?;
        let source = row["canonical_body"].as_str().unwrap();
        let project = |source: &str| {
            callable_source::project_with_imports(&package, signature.clone(), source, &imports)
        };
        let item = emitted(&file, native::source_symbol(id))?;
        let hash = historical(id, item)?.body_hash().map_err(validation)?;
        assert_eq!(hash, project(source)?.body_hash().map_err(validation)?);
        let original = format!("&b\"{first}\"[..] }} else {{ &b\"{second}\"[..]");
        let swapped = format!("&b\"{second}\"[..] }} else {{ &b\"{first}\"[..]");
        let escaped = format!(
            "&b\"\\x{:02x}\"[..] }} else {{ &b\"{second}\"[..]",
            first.as_bytes()[0]
        );
        let changed = source.replacen(&original, &escaped, 1);
        assert_ne!(source, changed);
        assert_eq!(hash, project(&changed)?.body_hash().map_err(validation)?);
        let changed = source.replacen(&original, &swapped, 1);
        assert_ne!(source, changed);
        assert_ne!(hash, project(&changed)?.body_hash().map_err(validation)?);
        if id == DELTA {
            let suffixed = source.replace("result[2]", "result[2_i64]");
            assert_ne!(source, suffixed);
            assert!(project(&suffixed).is_err());
        }

        let first_view = format!("&b\"{first}\"[..]");
        for changed in [
            source.replacen(&first_view, &format!("&b\"{first}\"[1..]"), 1),
            source.replacen(&first_view, &format!("&mut b\"{first}\"[..]"), 1),
            source.replacen(&first_view, &format!("&\"{first}\"[..]"), 1),
            source.replacen(&first_view, &format!("&b\"{first}\"[..=0]"), 1),
            source.replacen(&first_view, &format!("&b\"{first}\"[..];"), 1),
            source.replacen(&format!("{counter} == 0"), &format!("{counter} + 0"), 1),
            source.replacen(&format!("{counter} == 0"), &format!("{counter} == 0_i64"), 1),
            source.replacen(
                &format!("{counter} == 0"),
                &format!("{counter} == #[cfg(any())] 0"),
                1,
            ),
            source.replacen(&format!("{counter} += 1"), &format!("{counter} += 2"), 1),
            source.replacen(TOKEN, &"ab".repeat(32), 1),
            source.replacen(CONTRACT, &"ac".repeat(32), 1),
        ] {
            assert_ne!(source, changed);
            assert!(project(&changed).is_err(), "{changed}");
        }

        let rust = item.to_token_stream().to_string();
        let counter = syn::Ident::new(counter, proc_macro2::Span::call_site());
        let mut edits = vec![
            (quote!(#counter == 0), quote!(#counter != 0)),
            (
                quote!(#token(input, at, delimiter)),
                quote!(#token(input, 0, delimiter)),
            ),
            (quote!(result[#counter] = 0), quote!(result[#counter] = 1)),
            (quote!(result[#counter] = 1), quote!(result[0] = 1)),
            (quote!(#counter += 1), quote!(#counter += 2)),
            (quote!(#token(input, at, b"")), quote!(#token(input, at, b" "))),
        ];
        if id == DELTA {
            edits.extend([
                (
                    quote!(#quote(input, at, implementation)),
                    quote!(#quote(input, at, contract)),
                ),
                (quote!(result[2] = op), quote!(result[2] = 0)),
                (
                    quote!(result[2] = op; at = #token(input, at, &[op][..]);),
                    quote!(at = #token(input, at, &[op][..]); result[2] = op;),
                ),
            ]);
        } else {
            edits.push((quote!(while slot < 4), quote!(while slot < 3)));
        }
        for (from, to) in edits {
            let changed = rust.replacen(&from.to_string(), &to.to_string(), 1);
            assert_ne!(rust, changed, "missing token pattern {from}");
            assert!(historical(id, &syn::parse_str(&changed).map_err(validation)?).is_err());
        }
        let mut missing = item.clone();
        missing.block.stmts.remove(3);
        assert!(historical(id, &missing).is_err());
        let mut swapped_calls = item.clone();
        swapped_calls.block.stmts.swap(3, 4);
        assert!(historical(id, &swapped_calls).is_err());
    }
    Ok(())
}
