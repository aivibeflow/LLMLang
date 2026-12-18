//! U018 evidence for the pinned length call and the framing header reader.
use super::{
    bootstrap_calls,
    bootstrap_path::{check_private, CONTRACT},
    callable_source,
    framing_projection::{self, Bootstrap},
    native, validation, Package, Result,
};
pub(super) use llmlang_spg::canonical_ast::BOOTSTRAP_LENGTH_FIELD as LENGTH_FIELD;
use quote::ToTokens;
use llmlang_spg::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, ConversionMode, Expression as E,
    LoopDirection, LoopMeasure, Place, ScalarBody, ScalarType::{Usize, U64, U8}, Statement as S, WordType,
};

pub(super) const HEADER: &str = "29f94a3a42a2441fc0587a5fc365f719cf00c968b373dfb19b6a7ac832d636e3";
pub(super) const SPAN: &str = "01cca030fe351f004c417ec74325ed53c2699ad6b96271bff00ef171e908f30e";
pub(super) const VARINT: &str = "55e78dd951522e79c08aa5f8cffb519b20e67079b7346fd5585002f7c5ac5086";
pub(super) const WIRE_FIELD: &str = "49990f8e8880d104d1dbb6e0ab15953b4729c50f6143494ee2b44e049dd89c89";
pub(super) const WIRE_SPAN: &str = "eb670e00848743aa4ecd7b6b6e7fa7f31833160097b7edbd0c6be3a8d5b88384";
pub(super) const QUOTED_LENGTH: &str = "51a0864a628730dcc647caf7cbecc8d2d4bebeaa67119b8557897ba8bb276812";
const SPAN_HASH: &str = "2dd9973a064148e8f110bd9473b04721de3e78a963feee1ead27df1a567752bf";
const VARINT_HASH: &str = "3b1f315af7d305e2b3051d692b0da3f2c8a2c3265416cca4be5eef1b869cf408";
const WIRE_FIELD_HASH: &str = "a3d366d94a29ff6cbbb36f109ae80385585758780f89f2377f4679006e34d2b7";
const WIRE_SPAN_HASH: &str = "0cc1522ae5faa814d34a73b8bff81a742cc1ddac302a0ca1d79c6233e0aa6a5c";
const QUOTED_LENGTH_HASH: &str = "b29c8e5e4ac36b511d0d59d5c3a464d1afd37f30d7683373dd966f652844f1dd";
const HEADER_HASH: &str = "09487f7ca1bee673e0825e600d0f1442ed34fab0ef1f36673d50c992410b6ea3";
const CALL_HASH: &str = "7f861cc056e508575dcc919f9042f834de9cfb71c958c39063d75045b5177548";
const FIELD_HASH: &str = "04be7ddec148ce3928f8d9b121f36eb0a54b848060818a47c40f9d6de1661fdc";

/// Compare the quoted length scanner reached by the published reader.
pub(super) fn compare_quoted_length(
    package: &Package, bootstrap: &Bootstrap, file: &syn::File,
) -> Result<(String, String)> {
    check_private(package, bootstrap, framing_projection::OWNER, QUOTED_LENGTH,
        "(bytes: ByteSlice) -> Usize", 1, 0)?;
    let name = native::source_symbol(QUOTED_LENGTH);
    let emitted = framing_projection::emitted(file, name.clone())?;
    let historical = historical_quoted_length(emitted, name)?;
    let candidate = source_quoted_length(package, &package.tables["functions"][QUOTED_LENGTH])?;
    let historical_hash = historical.body_hash().map_err(validation)?;
    assert_eq!(historical_hash, QUOTED_LENGTH_HASH, "independently encoded quoted length scanner");
    Ok((historical_hash, candidate.body_hash().map_err(validation)?))
}

/// Reconstruct the whole emitted scanner with its second short-circuit
/// condition expressed as a break before the indexed read.
fn historical_quoted_length(emitted: &syn::ItemFn, name: syn::Ident) -> Result<ScalarBody> {
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #name(bytes: &[u8]) -> Usize {
            let mut length: Usize = 0;
            while length < <[_]>::len(&(bytes)[..]) && length <= 128 {
                let byte = bytes[length];
                if byte == b'"' {
                    if length == 0 || &bytes[..length] == b"." || &bytes[..length] == b".." {
                        return 0;
                    }
                    return length;
                }
                if !(byte >= b'a' && byte <= b'z') && !(byte >= b'A' && byte <= b'Z')
                    && !(byte >= b'0' && byte <= b'9') && byte != b'.' && byte != b'_' && byte != b'-' {
                    return 0;
                }
                length += 1;
            }
            0
        }
    };
    if expected.to_token_stream().to_string() != emitted.to_token_stream().to_string() {
        return Err(validation(format!("changed quoted length emission: {}", emitted.to_token_stream())));
    }

    use Comparison::{Equal, GreaterOrEqual, Less, LessOrEqual, NotEqual};
    let binding = |id| E::Binding { id };
    let integer = |ty, n: u8| E::Integer { ty, value: n.to_string() };
    let cmp = |operator, left, right| E::Compare { operator, left: Box::new(left), right: Box::new(right) };
    let byte = |operator, value| cmp(operator, binding(2), integer(U8, value));
    let and = |left, right| E::LogicalAnd { left: Box::new(left), right: Box::new(right) };
    let or = |left, right| E::LogicalOr { left: Box::new(left), right: Box::new(right) };
    let not = |operand| E::LogicalNot { operand: Box::new(operand) };
    let guard = |condition, then_branch| S::If { condition, then_branch, else_branch: vec![] };
    let zero = || S::Return { value: integer(Usize, 0) };
    let bound = E::SliceLen { operand: Box::new(binding(0)) };
    let dot = |literal: &[u8]| cmp(Equal, E::RangeSlice {
        base: Box::new(binding(0)), start: Box::new(integer(Usize, 0)), end: Some(Box::new(binding(1))),
    }, E::ByteString { length: literal.len() as u64, bytes: literal.to_vec() });
    let reserved = or(or(cmp(Equal, binding(1), integer(Usize, 0)), dot(b".")), dot(b".."));
    let outside_range = |first, last| not(and(byte(GreaterOrEqual, first), byte(LessOrEqual, last)));
    let invalid_byte = [
        outside_range(b'a', b'z'), outside_range(b'A', b'Z'), outside_range(b'0', b'9'),
        byte(NotEqual, b'.'), byte(NotEqual, b'_'), byte(NotEqual, b'-'),
    ].into_iter().reduce(and).expect("nonempty byte predicates");
    Ok(ScalarBody {
        callable_form: Default::default(), callable_kind: Default::default(),
        parameters: vec![BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared }],
        result: BodyType::Scalar(Usize),
        statements: vec![
            S::Let { id: 1, ty: BodyType::Scalar(Usize), initializer: integer(Usize, 0) },
            S::While {
                condition: cmp(Less, binding(1), bound.clone()),
                measure: LoopMeasure { counter: 1, bound, direction: LoopDirection::IncrementToBound },
                body: vec![
                    guard(not(cmp(LessOrEqual, binding(1), integer(Usize, 128))), vec![S::Break]),
                    S::Let { id: 2, ty: BodyType::Scalar(U8), initializer: E::Index {
                        base: Box::new(binding(0)), index: Box::new(binding(1)),
                    } },
                    guard(byte(Equal, b'"'), vec![guard(reserved, vec![zero()]), S::Return { value: binding(1) }]),
                    guard(invalid_byte, vec![zero()]),
                    S::Assign { place: Place::Local { id: 1 }, value: E::CheckedArithmetic {
                        operator: CheckedArithmetic::Add, left: Box::new(binding(1)), right: Box::new(integer(Usize, 1)),
                    } },
                ],
            },
            zero(),
        ],
    })
}

/// Preserve short-circuit evaluation while giving the counted loop one
/// structural progress bound and a separate early exit.
fn source_quoted_length(package: &Package, row: &serde_json::Value) -> Result<ScalarBody> {
    use syn::{BinOp, Expr, Stmt};

    let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing quoted length source"))?;
    let mut block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let [_, Stmt::Expr(Expr::While(loop_expr), None), _] = block.stmts.as_mut_slice() else {
        return Err(validation("changed quoted length loop shape"));
    };
    let Expr::Binary(condition) = loop_expr.cond.as_ref() else {
        return Err(validation("missing quoted length loop conditions"));
    };
    if !condition.attrs.is_empty() || !matches!(condition.op, BinOp::And(_)) {
        return Err(validation("missing ordered quoted length loop conditions"));
    }
    let limit = &condition.right;
    loop_expr.body.stmts.insert(0, syn::parse_quote!(if !(#limit) { break; }));
    loop_expr.cond = condition.left.clone();
    callable_source::project_with_imports(package, package.function_signature(row).map_err(validation)?,
        &block.to_token_stream().to_string(), &Default::default())
}

/// Distinguish mutations of the early exit, dot names and identifier alphabet.
#[test]
fn quoted_length_scan_keeps_cap_and_reserved_names() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(
        &std::path::Path::new(PACKAGES).join(framing_projection::OWNER),
    )?.0.package();
    let mut row = package.tables["functions"][QUOTED_LENGTH].clone();
    let original = row["canonical_body"].as_str().unwrap().to_owned();
    assert_eq!(source_quoted_length(&package, &row)?.body_hash().map_err(validation)?, QUOTED_LENGTH_HASH);
    for (before, after) in [
        ("length <= 128", "length < 128"),
        ("length < slice::len(bytes)", "length <= slice::len(bytes)"),
        ("b\"..\"", "b\".\""),
        ("byte != b'-'", "byte != b'+'"),
    ] {
        assert!(original.contains(before));
        row["canonical_body"] = original.replacen(before, after, 1).into();
        assert_ne!(source_quoted_length(&package, &row)?.body_hash().map_err(validation)?, QUOTED_LENGTH_HASH);
    }
    row["canonical_body"] = original.replace("&& length <= 128", "|| length <= 128").into();
    assert!(source_quoted_length(&package, &row).is_err());
    Ok(())
}

/// Compare the decoder in the shipped reader's private call closure.
pub(super) fn compare_varint(
    package: &Package, bootstrap: &Bootstrap, file: &syn::File,
) -> Result<(String, String)> {
    check_private(package, bootstrap, framing_projection::OWNER, VARINT,
        "(bytes: ByteSlice) -> U64", 11, 0)?;
    let name = native::source_symbol(VARINT);
    let emitted = framing_projection::emitted(file, name.clone())?;
    let reference = historical_varint(emitted, name)?;
    let candidate = source_varint(package, &package.tables["functions"][VARINT])?;
    let historical_hash = reference.body_hash().map_err(validation)?;
    assert_eq!(historical_hash, VARINT_HASH, "independently encoded varint decoder");
    Ok((historical_hash, candidate.body_hash().map_err(validation)?))
}

/// Compare field validation and span packing in the original reader closure.
pub(super) fn compare_wire_field(
    package: &Package, bootstrap: &Bootstrap, file: &syn::File,
) -> Result<(String, String)> {
    check_private(package, bootstrap, framing_projection::OWNER, WIRE_FIELD,
        "(input: ByteSlice, cursor: Usize) -> U64", 16, 0)?;
    let name = native::source_symbol(WIRE_FIELD);
    let emitted = framing_projection::emitted(file, name.clone())?;
    let reference = historical_wire_field(emitted, name)?;
    let candidate = source_wire_field(package, &package.tables["functions"][WIRE_FIELD])?;
    let historical_hash = reference.body_hash().map_err(validation)?;
    assert_eq!(historical_hash, WIRE_FIELD_HASH, "independently encoded wire field validator");
    Ok((historical_hash, candidate.body_hash().map_err(validation)?))
}

/// Compare the bounded length reader and its sole exact caller.
pub(super) fn compare_wire_span(
    package: &Package, bootstrap: &Bootstrap, file: &syn::File,
) -> Result<(String, String)> {
    check_private(package, bootstrap, framing_projection::OWNER, WIRE_SPAN,
        "(input: ByteSlice, cursor: Usize, tag: U8) -> U64", 1, 0)?;
    let name = native::source_symbol(WIRE_SPAN);
    let emitted = framing_projection::emitted(file, name.clone())?;
    let reference = historical_wire_span(emitted, name)?;
    let candidate = source_wire_span(package, &package.tables["functions"][WIRE_SPAN])?;
    let historical_hash = reference.body_hash().map_err(validation)?;
    assert_eq!(historical_hash, WIRE_SPAN_HASH, "independently encoded bounded wire-span reader");
    Ok((historical_hash, candidate.body_hash().map_err(validation)?))
}

/// Reconstruct the historical read guards and the separate packed exit.
fn historical_wire_span(emitted: &syn::ItemFn, name: syn::Ident) -> Result<ScalarBody> {
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #name(input: &[u8], cursor: Usize, tag: u8) -> u64 {
            let length = <[_]>::len(&(input)[..]);
            if cursor >= length || input[cursor] != tag { return 0; }
            let mut start = cursor + 1;
            let mut bytes: Usize = 0;
            let mut shift: Usize = 0;
            loop {
                if start == length || shift > 14 { return 0; }
                let byte = input[start];
                start += 1;
                bytes |= ((byte & 127) as Usize) << shift;
                if byte < 128 {
                    if shift != 0 && byte == 0 { return 0; }
                    break;
                }
                shift += 7;
            }
            if bytes > length - start { return 0; }
            ((start as u64) << 32) | (bytes as u64)
        }
    };
    if expected.to_token_stream().to_string() != emitted.to_token_stream().to_string() {
        return Err(validation(format!("changed bounded wire-span emission: {}", emitted.to_token_stream())));
    }

    use Comparison::{Equal, Greater, GreaterOrEqual, Less, NotEqual};
    let v = |id| E::Binding { id };
    let number = |ty, value: u8| E::Integer { ty, value: value.to_string() };
    let index = |id| E::Index { base: Box::new(v(0)), index: Box::new(v(id)) };
    let cmp = |operator, left, right| E::Compare { operator, left: Box::new(left), right: Box::new(right) };
    let or = |left, right| E::LogicalOr { left: Box::new(left), right: Box::new(right) };
    let and = |left, right| E::LogicalAnd { left: Box::new(left), right: Box::new(right) };
    let add = |id, amount| E::CheckedArithmetic {
        operator: CheckedArithmetic::Add, left: Box::new(v(id)), right: Box::new(number(Usize, amount)),
    };
    let assign = |id, value| S::Assign { place: Place::Local { id }, value };
    let local = |id, ty, initializer| S::Let { id, ty: BodyType::Scalar(ty), initializer };
    let branch = |condition, then_branch| S::If { condition, then_branch, else_branch: vec![] };
    let reject = |condition| branch(condition, vec![S::Return { value: number(U64, 0) }]);
    let convert = |source, target, operand| E::IntegerConversion {
        source, target, mode: ConversionMode::Proof, operand: Box::new(operand),
    };
    let combine = |left, right| E::BitwiseOr { left: Box::new(left), right: Box::new(right) };
    // Usize is a distinct scalar. Its 64-bit values pass losslessly through
    // U64 word operations here, with the accumulator converted back.
    let lane = E::DynamicWordShift {
        left_shift: true,
        operand: Box::new(E::WordCast {
            source: WordType::U8, target: WordType::U64,
            operand: Box::new(E::BitwiseAnd { left: Box::new(v(7)), right: Box::new(number(U8, 127)) }),
        }),
        count: Box::new(convert(Usize, U64, v(6))),
    };
    let reader = S::Loop { body: vec![
        reject(or(cmp(Equal, v(4), v(3)), cmp(Greater, v(6), number(Usize, 14)))),
        local(7, U8, index(4)),
        assign(4, add(4, 1)),
        assign(5, convert(U64, Usize, combine(convert(Usize, U64, v(5)), lane))),
        branch(cmp(Less, v(7), number(U8, 128)), vec![
            reject(and(cmp(NotEqual, v(6), number(Usize, 0)), cmp(Equal, v(7), number(U8, 0)))),
            S::Break,
        ]),
        assign(6, add(6, 7)),
    ] };
    let remaining = E::CheckedArithmetic {
        operator: CheckedArithmetic::Subtract, left: Box::new(v(3)), right: Box::new(v(4)),
    };
    Ok(ScalarBody {
        callable_form: Default::default(), callable_kind: Default::default(),
        parameters: vec![
            BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared },
            BodyType::Scalar(Usize), BodyType::Scalar(U8),
        ],
        result: BodyType::Scalar(U64),
        statements: vec![
            local(3, Usize, E::SliceLen { operand: Box::new(v(0)) }),
            reject(or(cmp(GreaterOrEqual, v(1), v(3)), cmp(NotEqual, index(1), v(2)))),
            local(4, Usize, add(1, 1)),
            local(5, Usize, number(Usize, 0)),
            local(6, Usize, number(Usize, 0)),
            reader,
            reject(cmp(Greater, v(5), remaining)),
            S::Return { value: combine(E::WordShift {
                left_shift: true, operand: Box::new(convert(Usize, U64, v(4))), count: 32,
            }, convert(Usize, U64, v(5))) },
        ],
    })
}

/// Make word operations explicit only at the local accumulator update.
fn source_wire_span(package: &Package, row: &serde_json::Value) -> Result<ScalarBody> {
    use quote::quote;
    use syn::{Expr, Stmt};

    let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing bounded wire-span source"))?;
    let mut block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let [_, _, _, _, _, Stmt::Expr(Expr::Loop(loop_expr), None), _, _] = block.stmts.as_mut_slice() else {
        return Err(validation("changed bounded wire-span loop shape"));
    };
    let [_, _, _, Stmt::Expr(update, Some(_)), _, _] = loop_expr.body.stmts.as_mut_slice() else {
        return Err(validation("changed bounded wire-span loop updates"));
    };
    if update.to_token_stream().to_string() != quote!(bytes |= ((byte & 127) as Usize) << shift).to_string() {
        return Err(validation("changed bounded wire-span accumulator"));
    }
    *update = syn::parse_quote!(bytes = (((bytes as U64) | (((byte & 127u8) as U64) << (shift as U64))) as Usize));
    callable_source::project_with_imports(package, package.function_signature(row).map_err(validation)?,
        &block.to_token_stream().to_string(), &Default::default())
}

/// Distinguish changes to the tag, input and shift bounds, and packed math.
#[test]
fn bounded_wire_span_keeps_tag_limit_and_remainder_checks() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(
        &std::path::Path::new(PACKAGES).join(framing_projection::OWNER),
    )?.0.package();
    let mut row = package.tables["functions"][WIRE_SPAN].clone();
    let original = row["canonical_body"].as_str().unwrap().to_owned();
    assert_eq!(source_wire_span(&package, &row)?.body_hash().map_err(validation)?, WIRE_SPAN_HASH);
    for (before, after) in [
        ("input[cursor] != tag", "input[cursor] == tag"),
        ("start == length", "start > length"),
        ("shift > 14", "shift > 21"),
        ("shift += 7", "shift += 8"),
        ("bytes > length - start", "bytes >= length - start"),
        ("<< 32", "<< 31"),
    ] {
        assert!(original.contains(before));
        row["canonical_body"] = original.replacen(before, after, 1).into();
        assert_ne!(source_wire_span(&package, &row)?.body_hash().map_err(validation)?, WIRE_SPAN_HASH);
    }
    row["canonical_body"] = original.replace("bytes |=", "bytes ^=").into();
    assert!(source_wire_span(&package, &row).is_err());
    Ok(())
}

/// Reconstruct the emitted validator, preserving short-circuit guards, the
/// nested loop exit and the two accepted wire forms.
fn historical_wire_field(emitted: &syn::ItemFn, name: syn::Ident) -> Result<ScalarBody> {
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #name(input: &[u8], cursor: Usize) -> u64 {
            let length = <[_]>::len(&(input)[..]);
            if cursor >= length || input[cursor] == 0 { return 0; }
            let tag = input[cursor];
            let mut at = cursor + 1;
            if tag >= 128 {
                if at == length || input[at] != 1 { return 0; }
                at += 1;
            }
            let mut value: u64 = 0;
            let mut shift: Usize = 0;
            loop {
                if at == length || shift >= 70 { return 0; }
                let byte = input[at];
                at += 1;
                if shift == 63 && byte > 1 { return 0; }
                value |= ((byte & 127) as u64) << shift;
                if byte < 128 {
                    if shift != 0 && byte == 0 { return 0; }
                    break;
                }
                shift += 7;
            }
            if tag & 7 == 2 {
                if value > ((length - at) as u64) { return 0; }
                return (value << 24) | ((at as u64) << 8) | (tag as u64);
            }
            if tag & 7 != 0 { return 0; }
            ((at as u64) << 8) | (tag as u64)
        }
    };
    if expected.to_token_stream().to_string() != emitted.to_token_stream().to_string() {
        return Err(validation(format!("changed wire field emission: {}", emitted.to_token_stream())));
    }

    use Comparison::{Equal, Greater, GreaterOrEqual, Less, NotEqual};
    let binding = |id| E::Binding { id };
    let number = |ty, value: u8| E::Integer { ty, value: value.to_string() };
    let index = |id| E::Index { base: Box::new(binding(0)), index: Box::new(binding(id)) };
    let compare = |operator, left, right| E::Compare { operator, left: Box::new(left), right: Box::new(right) };
    let or = |left, right| E::LogicalOr { left: Box::new(left), right: Box::new(right) };
    let and = |left, right| E::LogicalAnd { left: Box::new(left), right: Box::new(right) };
    let plus = |id, amount| E::CheckedArithmetic {
        operator: CheckedArithmetic::Add, left: Box::new(binding(id)), right: Box::new(number(Usize, amount)),
    };
    let assign = |id, value| S::Assign { place: Place::Local { id }, value };
    let local = |id, ty, initializer| S::Let { id, ty: BodyType::Scalar(ty), initializer };
    let branch = |condition, then_branch| S::If { condition, then_branch, else_branch: vec![] };
    let reject = |condition| branch(condition, vec![S::Return { value: number(U64, 0) }]);
    let widen = |operand| E::IntegerConversion {
        source: Usize, target: U64, mode: ConversionMode::Proof, operand: Box::new(operand),
    };
    let widen_byte = |operand| E::WordCast {
        source: WordType::U8, target: WordType::U64, operand: Box::new(operand),
    };
    let mask = |operand, bits| E::BitwiseAnd {
        left: Box::new(operand), right: Box::new(number(U8, bits)),
    };
    let bits_or = |left, right| E::BitwiseOr { left: Box::new(left), right: Box::new(right) };
    let shift = |operand, count| E::WordShift { left_shift: true, operand: Box::new(operand), count };
    let at_end = || compare(Equal, binding(4), binding(2));
    let offset_word = || shift(widen(binding(4)), 8);
    let field_word = || widen_byte(binding(3));
    let wire_type = || mask(binding(3), 7);
    let remaining = E::CheckedArithmetic {
        operator: CheckedArithmetic::Subtract, left: Box::new(binding(2)), right: Box::new(binding(4)),
    };
    let piece = E::DynamicWordShift {
        left_shift: true,
        operand: Box::new(widen_byte(mask(binding(7), 127))),
        count: Box::new(widen(binding(6))),
    };
    let payload = S::Loop { body: vec![
        reject(or(at_end(), compare(GreaterOrEqual, binding(6), number(Usize, 70)))),
        local(7, U8, index(4)),
        assign(4, plus(4, 1)),
        reject(and(compare(Equal, binding(6), number(Usize, 63)), compare(Greater, binding(7), number(U8, 1)))),
        assign(5, bits_or(binding(5), piece)),
        branch(compare(Less, binding(7), number(U8, 128)), vec![
            reject(and(compare(NotEqual, binding(6), number(Usize, 0)), compare(Equal, binding(7), number(U8, 0)))),
            S::Break,
        ]),
        assign(6, plus(6, 7)),
    ] };
    Ok(ScalarBody {
        callable_form: Default::default(), callable_kind: Default::default(),
        parameters: vec![
            BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared },
            BodyType::Scalar(Usize),
        ],
        result: BodyType::Scalar(U64),
        statements: vec![
            local(2, Usize, E::SliceLen { operand: Box::new(binding(0)) }),
            reject(or(compare(GreaterOrEqual, binding(1), binding(2)), compare(Equal, index(1), number(U8, 0)))),
            local(3, U8, index(1)),
            local(4, Usize, plus(1, 1)),
            branch(compare(GreaterOrEqual, binding(3), number(U8, 128)), vec![
                reject(or(at_end(), compare(NotEqual, index(4), number(U8, 1)))),
                assign(4, plus(4, 1)),
            ]),
            local(5, U64, number(U64, 0)),
            local(6, Usize, number(Usize, 0)),
            payload,
            branch(compare(Equal, wire_type(), number(U8, 2)), vec![
                reject(compare(Greater, binding(5), widen(remaining))),
                S::Return { value: bits_or(bits_or(shift(binding(5), 24), offset_word()), field_word()) },
            ]),
            reject(compare(NotEqual, wire_type(), number(U8, 0))),
            S::Return { value: bits_or(offset_word(), field_word()) },
        ],
    })
}

/// Project the authored field validator through the comparison frontend.
fn source_wire_field(package: &Package, row: &serde_json::Value) -> Result<ScalarBody> {
    use syn::{Expr, Stmt};

    let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing wire field source"))?;
    let mut block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let [_, _, _, _, _, _, _, Stmt::Expr(Expr::Loop(loop_expr), None), _, _, _] = block.stmts.as_mut_slice() else {
        return Err(validation("changed wire field loop shape"));
    };
    let [_, _, _, _, Stmt::Expr(update, Some(_)), _, _] = loop_expr.body.stmts.as_mut_slice() else {
        return Err(validation("changed wire field loop updates"));
    };
    normalize_varint_update(update, syn::parse_quote!(byte))?;
    callable_source::project_with_imports(package, package.function_signature(row).map_err(validation)?,
        &block.to_token_stream().to_string(), &Default::default())
}

/// Boundary and exit changes must remain visible in the complete body.
#[test]
fn wire_field_reader_keeps_varint_and_wire_guards() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(
        &std::path::Path::new(PACKAGES).join(framing_projection::OWNER),
    )?.0.package();
    let mut row = package.tables["functions"][WIRE_FIELD].clone();
    let original = row["canonical_body"].as_str().unwrap().to_owned();
    assert_eq!(source_wire_field(&package, &row)?.body_hash().map_err(validation)?, WIRE_FIELD_HASH);
    for (before, after) in [
        ("cursor >= length", "cursor > length"),
        ("shift >= 70", "shift >= 77"),
        ("shift == 63 && byte > 1", "shift == 63 && byte > 2"),
        ("shift != 0 && byte == 0", "shift != 0 && byte == 1"),
        ("value > ((length - at) as U64)", "value >= ((length - at) as U64)"),
        ("tag & 7 != 0", "tag & 3 != 0"),
    ] {
        assert!(original.contains(before));
        row["canonical_body"] = original.replacen(before, after, 1).into();
        assert_ne!(source_wire_field(&package, &row)?.body_hash().map_err(validation)?, WIRE_FIELD_HASH);
    }
    row["canonical_body"] = original.replace("break;", "continue;").into();
    if let Ok(changed) = source_wire_field(&package, &row) {
        assert_ne!(changed.body_hash().map_err(validation)?, WIRE_FIELD_HASH);
    }
    Ok(())
}

/// Rebuild the loop from the matched emitted Rust. The count remains a
/// dynamic expression whose range is an obligation of the caller.
fn historical_varint(emitted: &syn::ItemFn, name: syn::Ident) -> Result<ScalarBody> {
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #name(bytes: &[u8]) -> u64 {
            let mut value: u64 = 0;
            let mut index: Usize = 0;
            while index < <[_]>::len(&(bytes)[..]) {
                value |= ((bytes[index] & 127) as u64) << (7 * index);
                index += 1;
            }
            value
        }
    };
    if expected.to_token_stream().to_string() != emitted.to_token_stream().to_string() {
        return Err(validation(format!("changed varint emission: {}", emitted.to_token_stream())));
    }
    let binding = |id| E::Binding { id };
    let integer = |ty, value: u8| E::Integer { ty, value: value.to_string() };
    let bound = E::SliceLen { operand: Box::new(binding(0)) };
    let read = E::Index { base: Box::new(binding(0)), index: Box::new(binding(2)) };
    let payload = E::BitwiseAnd { left: Box::new(read), right: Box::new(integer(U8, 127)) };
    let stride = E::CheckedArithmetic {
        operator: CheckedArithmetic::Multiply,
        left: Box::new(integer(Usize, 7)), right: Box::new(binding(2)),
    };
    let shifted = E::DynamicWordShift {
        left_shift: true,
        operand: Box::new(E::WordCast { source: WordType::U8, target: WordType::U64, operand: Box::new(payload) }),
        count: Box::new(E::IntegerConversion {
            source: Usize, target: U64, mode: ConversionMode::Proof, operand: Box::new(stride),
        }),
    };
    Ok(ScalarBody {
        callable_form: Default::default(), callable_kind: Default::default(),
        parameters: vec![BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared }],
        result: BodyType::Scalar(U64),
        statements: vec![
            S::Let { id: 1, ty: BodyType::Scalar(U64), initializer: integer(U64, 0) },
            S::Let { id: 2, ty: BodyType::Scalar(Usize), initializer: integer(Usize, 0) },
            S::While {
                condition: E::Compare {
                    operator: Comparison::Less, left: Box::new(binding(2)), right: Box::new(bound.clone()),
                },
                measure: LoopMeasure { counter: 2, bound, direction: LoopDirection::IncrementToBound },
                body: vec![
                    S::Assign { place: Place::Local { id: 1 }, value: E::BitwiseOr {
                        left: Box::new(binding(1)), right: Box::new(shifted),
                    } },
                    S::Assign { place: Place::Local { id: 2 }, value: E::CheckedArithmetic {
                        operator: CheckedArithmetic::Add,
                        left: Box::new(binding(2)), right: Box::new(integer(Usize, 1)),
                    } },
                ],
            },
            S::Return { value: binding(1) },
        ],
    })
}

/// Expand the compound update of the single local and make the inferred
/// byte mask and the lossless shift-count conversion explicit.
fn source_varint(package: &Package, row: &serde_json::Value) -> Result<ScalarBody> {
    use syn::{Expr, Stmt};

    let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing varint source"))?;
    let mut block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let [_, _, Stmt::Expr(Expr::While(loop_expr), None), _] = block.stmts.as_mut_slice() else {
        return Err(validation("changed varint loop shape"));
    };
    let [Stmt::Expr(update, Some(_)), _] = loop_expr.body.stmts.as_mut_slice() else {
        return Err(validation("changed varint loop updates"));
    };
    normalize_varint_update(update, syn::parse_quote!(bytes[index]))?;
    callable_source::project_with_imports(package, package.function_signature(row).map_err(validation)?,
        &block.to_token_stream().to_string(), &Default::default())
}

/// Expand the fixed local OR assignment while retaining its count expression.
fn normalize_varint_update(update: &mut syn::Expr, payload: syn::Expr) -> Result<()> {
    use quote::quote;
    use syn::{BinOp, Expr};

    let Expr::Binary(assign) = update else { return Err(validation("missing varint OR update")) };
    let Expr::Binary(shift) = assign.right.as_ref() else { return Err(validation("missing varint shift")) };
    if !assign.attrs.is_empty() || !shift.attrs.is_empty()
        || !matches!(assign.op, BinOp::BitOrAssign(_)) || !matches!(shift.op, BinOp::Shl(_))
        || assign.left.to_token_stream().to_string() != quote!(value).to_string()
        || shift.left.to_token_stream().to_string() != quote!(((#payload & 127) as U64)).to_string()
    {
        return Err(validation("changed varint mask, accumulator or shift"));
    }
    let count = &shift.right;
    *update = syn::parse_quote!(value = value | (((#payload & 127u8) as U64) << (#count as U64)));
    Ok(())
}

/// Keep the payload mask, the dynamic count and both ordered updates
/// observable to the equivalence comparison.
#[test]
fn varint_decoder_checks_mask_stride_and_updates() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(
        &std::path::Path::new(PACKAGES).join(framing_projection::OWNER),
    )?.0.package();
    let mut row = package.tables["functions"][VARINT].clone();
    let original = row["canonical_body"].as_str().unwrap().to_owned();
    assert_eq!(source_varint(&package, &row)?.body_hash().map_err(validation)?, VARINT_HASH);
    for (before, after) in [
        ("& 127", "& 63"),
        ("value |=", "value ^="),
        ("index += 1", "index += 2"),
    ] {
        assert!(original.contains(before));
        row["canonical_body"] = original.replace(before, after).into();
        assert!(source_varint(&package, &row).is_err());
    }
    row["canonical_body"] = original.replace("7 * index", "6 * index").into();
    assert_ne!(source_varint(&package, &row)?.body_hash().map_err(validation)?, VARINT_HASH);
    Ok(())
}

/// Compare the eight-byte little-endian span reader as emitted by the
/// shipped framing package. Keep the original index type and lane order.
pub(super) fn compare_span(
    package: &Package, bootstrap: &Bootstrap, file: &syn::File,
) -> Result<(String, String)> {
    check_private(package, bootstrap, framing_projection::OWNER, SPAN,
        "(fields: ByteSlice, field: U8) -> U64", 4, 0)?;
    let name = native::source_symbol(SPAN);
    let emitted = framing_projection::emitted(file, name.clone())?;
    let reference = historical_span(emitted, name)?;
    let row = &package.tables["functions"][SPAN];
    let candidate = source_span(package, row)?;
    let historical_hash = reference.body_hash().map_err(validation)?;
    assert_eq!(historical_hash, SPAN_HASH, "independently encoded span reader");
    Ok((historical_hash, candidate.body_hash().map_err(validation)?))
}

/// A changed lane must refuse the disjointness rewrite. A changed packing
/// operation remains representable but must yield a different BodyHash.
#[test]
fn span_reader_keeps_lane_layout_and_packed_result() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(
        &std::path::Path::new(PACKAGES).join(framing_projection::OWNER),
    )?.0.package();
    let mut row = package.tables["functions"][SPAN].clone();
    let source = row["canonical_body"].as_str().unwrap().to_owned();
    for (before, after) in [
        ("<< 24", "<< 16"),
        ("fields[base + 7]", "fields[base + 6]"),
    ] {
        assert!(source.contains(before));
        row["canonical_body"] = source.replacen(before, after, 1).into();
        assert!(source_span(&package, &row).is_err());
    }
    row["canonical_body"] = source.replace("<< 32", "<< 33").into();
    assert_ne!(source_span(&package, &row)?.body_hash().map_err(validation)?, SPAN_HASH);
    Ok(())
}

/// Reconstruct checked SPG arithmetic from the complete emitted function.
fn historical_span(emitted: &syn::ItemFn, name: syn::Ident) -> Result<ScalarBody> {
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #name(fields: &[u8], field: u8) -> u64 {
            let base = (field as Usize) * 8;
            let start = (fields[base] as Usize) | ((fields[base + 1] as Usize) << 8)
                | ((fields[base + 2] as Usize) << 16) | ((fields[base + 3] as Usize) << 24);
            let length = (fields[base + 4] as Usize) | ((fields[base + 5] as Usize) << 8)
                | ((fields[base + 6] as Usize) << 16) | ((fields[base + 7] as Usize) << 24);
            ((start as u64) << 32) | (length as u64)
        }
    };
    if expected.to_token_stream().to_string() != emitted.to_token_stream().to_string() {
        return Err(validation(format!("changed span reader emission: {}", emitted.to_token_stream())));
    }
    let binding = |id| E::Binding { id };
    let word = |number: u8| E::Integer { ty: Usize, value: number.to_string() };
    let arithmetic = |operator, left, right| E::CheckedArithmetic {
        operator, left: Box::new(left), right: Box::new(right),
    };
    let widen = |source, target, operand| E::IntegerConversion {
        source, target, mode: ConversionMode::Proof, operand: Box::new(operand),
    };
    let shift = |operand, count| E::WordShift { left_shift: true, operand: Box::new(operand), count };
    let lane = |offset: u8, count| {
        let index = if offset == 0 { binding(2) } else {
            arithmetic(CheckedArithmetic::Add, binding(2), word(offset))
        };
        let byte = widen(U8, Usize, E::Index { base: Box::new(binding(0)), index: Box::new(index) });
        if count == 0 { byte } else { shift(byte, count) }
    };
    // The shifted U8 lanes occupy disjoint bit ranges within 32 bits.
    // Their OR equals checked addition in the 64-bit Usize domain.
    let unpack = |first| (1_u8..4).fold(lane(first, 0), |acc, step| {
        arithmetic(CheckedArithmetic::Add, acc, lane(first + step, u32::from(step) * 8))
    });
    Ok(ScalarBody {
        callable_form: Default::default(), callable_kind: Default::default(),
        parameters: vec![
            BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared },
            BodyType::Scalar(U8),
        ],
        result: BodyType::Scalar(U64),
        statements: vec![
            S::Let { id: 2, ty: BodyType::Scalar(Usize), initializer:
                arithmetic(CheckedArithmetic::Multiply, widen(U8, Usize, binding(1)), word(8)) },
            S::Let { id: 3, ty: BodyType::Scalar(Usize), initializer: unpack(0) },
            S::Let { id: 4, ty: BodyType::Scalar(Usize), initializer: unpack(4) },
            S::Return { value: E::BitwiseOr {
                left: Box::new(shift(widen(Usize, U64, binding(3)), 32)),
                right: Box::new(widen(Usize, U64, binding(4))),
            } },
        ],
    })
}

/// Project the authored helper after checking the disjoint lane spelling.
/// Only the two unpack expressions are replaced by checked addition.
fn source_span(package: &Package, row: &serde_json::Value) -> Result<ScalarBody> {
    use quote::quote;
    let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing span reader source"))?;
    let mut block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let [_, syn::Stmt::Local(start), syn::Stmt::Local(length), _] = block.stmts.as_mut_slice() else {
        return Err(validation("changed span reader statement count"));
    };
    for (local, lanes, sum) in [
        (start, quote!((fields[base] as Usize) | ((fields[base + 1] as Usize) << 8)
            | ((fields[base + 2] as Usize) << 16) | ((fields[base + 3] as Usize) << 24)),
            syn::parse_quote!((fields[base] as Usize) + ((fields[base + 1] as Usize) << 8)
            + ((fields[base + 2] as Usize) << 16) + ((fields[base + 3] as Usize) << 24))),
        (length, quote!((fields[base + 4] as Usize) | ((fields[base + 5] as Usize) << 8)
            | ((fields[base + 6] as Usize) << 16) | ((fields[base + 7] as Usize) << 24)),
            syn::parse_quote!((fields[base + 4] as Usize) + ((fields[base + 5] as Usize) << 8)
            + ((fields[base + 6] as Usize) << 16) + ((fields[base + 7] as Usize) << 24))),
    ] {
        let initializer = local.init.as_mut().ok_or_else(|| validation("missing span lane initializer"))?;
        if initializer.diverge.is_some() || initializer.expr.to_token_stream().to_string() != lanes.to_string() {
            return Err(validation("span reader requires four disjoint little-endian byte lanes"));
        }
        initializer.expr = Box::new(sum);
    }
    callable_source::project_with_imports(package, package.function_signature(row).map_err(validation)?,
        &block.to_token_stream().to_string(), &Default::default())
}

pub(super) fn compare_field(
    package: &Package, bootstrap: &Bootstrap, file: &syn::File,
) -> Result<(String, String)> {
    check_private(
        package, bootstrap, super::bootstrap_tokens::OWNER, LENGTH_FIELD,
        "(input: ByteSlice, start: Usize) -> Usize", 5, 0,
    )?;
    let field = native::source_symbol(LENGTH_FIELD);
    let item = framing_projection::emitted(file, field.clone())?;
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #field(input: &[u8], start: Usize) -> Usize {
            let length = <[_]>::len(&(input)[..]);
            if start > length || length - start < 4 { return length + 1; }
            let count = (input[start] as Usize) + ((input[start + 1] as Usize) << 8)
                + ((input[start + 2] as Usize) << 16) + ((input[start + 3] as Usize) << 24);
            if count > length - start - 4 { return length + 1; }
            start + 4 + count
        }
    };
    if expected.to_token_stream().to_string() != item.to_token_stream().to_string() {
        return Err(validation(format!("changed length-field emission: {}", item.to_token_stream())));
    }

    let row = &package.tables["functions"][LENGTH_FIELD];
    let candidate = callable_source::project_with_imports(
        package, package.function_signature(row).map_err(validation)?,
        row["canonical_body"].as_str().ok_or_else(|| validation("missing length-field source"))?,
        &Default::default(),
    )?;
    let canonical = candidate.body_hash().map_err(validation)?;
    let native_shape = llmlang_spg::named_function_text::field_end_body().body_hash().map_err(validation)?;
    assert_eq!(native_shape, FIELD_HASH, "independently encoded length reader");
    assert_eq!(canonical, FIELD_HASH, "complete historical length reader");
    Ok((native_shape, canonical))
}

fn check_header_emission(item: &syn::ItemFn) -> Result<()> {
    let header = native::source_symbol(HEADER);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #header(header: &[u8]) -> u64 {
            if <[_]>::len(&(header)[..]) != 40 { return 0; }
            let compressed = (header[0] as u64) | ((header[1] as u64) << 8)
                | ((header[2] as u64) << 16) | ((header[3] as u64) << 24);
            let raw = (header[4] as u64) | ((header[5] as u64) << 8)
                | ((header[6] as u64) << 16) | ((header[7] as u64) << 24);
            if compressed == 0 || compressed > 1052704 || raw == 0 || raw > 1048576 {
                return 0;
            }
            (raw << 32) | compressed
        }
    };
    if expected.to_token_stream().to_string() != item.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed framing header emission: {}",
            item.to_token_stream()
        )));
    }
    Ok(())
}

pub(super) fn compare_header(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<(String, String)> {
    check_private(
        package,
        bootstrap,
        framing_projection::OWNER,
        HEADER,
        "(header: ByteSlice) -> U64",
        1,
        0,
    )?;
    let item = framing_projection::emitted(file, native::source_symbol(HEADER))?;
    check_header_emission(item)?;
    let row = &package.tables["functions"][HEADER];
    let candidate = callable_source::project_with_imports(
        package,
        package.function_signature(row).map_err(validation)?,
        row["canonical_body"]
            .as_str()
            .ok_or_else(|| validation("missing header source"))?,
        &Default::default(),
    )?;
    assert_eq!(candidate, llmlang_spg::named_function_text::framing_header_body());
    let hash = candidate.body_hash().map_err(validation)?;
    assert_eq!(hash, HEADER_HASH, "independently encoded header");
    Ok((HEADER_HASH.into(), hash))
}

#[test]
fn length_call_keeps_the_exact_pin_contract_and_roles() -> Result<()> {
    use super::{bootstrap_tokens::OWNER, native_projection::PACKAGES, Server};
    use quote::quote;
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(OWNER))?
        .0
        .package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    check_private(
        &package,
        &bootstrap,
        OWNER,
        LENGTH_FIELD,
        "(input: ByteSlice, start: Usize) -> Usize",
        5,
        0,
    )?;
    super::changes::check_exact_function_contract(&package, CONTRACT)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let token = native::source_symbol(LENGTH_FIELD);
    for caller in [
        "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5",
        "557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0",
        "64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0",
    ] {
        let item = framing_projection::emitted(&file, native::source_symbol(caller))?;
        assert_eq!(
            item.to_token_stream()
                .to_string()
                .matches(&quote!(#token(input, offset)).to_string())
                .count(),
            1
        );
    }
    let row = &package.tables["functions"][LENGTH_FIELD];
    let imports = bootstrap_calls::byte_vectors(&package)?;
    let project = |package: &Package, source: &str| {
        let signature = package.function_signature(row).map_err(validation)?;
        callable_source::project_with_imports(package, signature, source, &imports)?
            .body_hash()
            .map_err(validation)
    };
    let source = format!(r#"{{ call("{LENGTH_FIELD}", "{CONTRACT}", input, start) }}"#);
    assert_eq!(project(&package, &source)?, CALL_HASH);
    assert_ne!(
        project(&package, &source.replace("input, start", "input, 0"))?,
        CALL_HASH
    );
    for (before, after) in [
        ("input, start", "start, input"),
        ("input, start", "&input[1..], start"),
        ("input, start", "&mut input[..], start"),
        ("input, start", "input, 0_i64"),
        ("input, start", "input"),
        (LENGTH_FIELD, super::bootstrap_tokens::OPERATOR),
    ] {
        assert!(
            project(&package, &source.replace(before, after)).is_err(),
            "{after}"
        );
    }
    assert!(project(&package, &source.replace(CONTRACT, &"ab".repeat(32))).is_err());
    let mut changed = package.clone();
    changed
        .tables
        .get_mut("functions")
        .unwrap()
        .get_mut(LENGTH_FIELD)
        .unwrap()["canonical_body"] = serde_json::json!("{ start }");
    assert!(project(&changed, &source).is_err());
    Ok(())
}

#[test]
fn header_rejects_unbounded_shifts_and_distinguishes_byte_order() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(framing_projection::OWNER))?
        .0
        .package();
    let row = &package.tables["functions"][HEADER];
    let source = row["canonical_body"].as_str().unwrap();
    let project = |source: &str| {
        callable_source::project_with_imports(
            &package,
            package.function_signature(row).map_err(validation)?,
            source,
            &Default::default(),
        )?
        .body_hash()
        .map_err(validation)
    };
    assert_eq!(project(source)?, HEADER_HASH);
    for (old, new) in [
        ("<< 32", ">> 32"),
        ("<< 32", "<< 63"),
        ("header[1]", "header[2]"),
        ("1052704", "1052705"),
        ("| compressed", "| raw"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(changed, source);
        assert_ne!(project(&changed)?, HEADER_HASH);
    }
    for (old, new) in [
        ("<< 32", "<< 64"),
        ("<< 32", "<< raw"),
        ("<< 32", "<< 32_i64"),
        ("as U64", "as Usize"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(changed, source);
        assert!(project(&changed).is_err());
    }
    Ok(())
}
