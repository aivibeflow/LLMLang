//! Check and lower the bootstrap's guarded byte read and framing scans.
use super::{changes, validation, Package, Result};
use llmlang_spg::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, Expression, GuardedByteRange,
    LoopDirection, LoopMeasure, Place, ScalarBody, ScalarCallableForm, ScalarCallableKind, ScalarType,
    Statement,
};
use quote::quote;
use serde_json::Value;

pub(super) fn is_field_end(signature: &Value) -> bool {
    signature["result"] == "USize" && signature["parameters"].as_array().is_some_and(|parameters| {
        matches!(parameters.as_slice(), [bytes, offset] if bytes["type"] == "ByteSlice" && offset["type"] == "USize")
    })
}

pub(super) fn is_token_scan(signature: &Value) -> bool {
    signature["result"] == "USize" && signature["parameters"].as_array().is_some_and(|parameters| {
        matches!(parameters.as_slice(), [input, start, token]
            if input["type"] == "ByteSlice" && start["type"] == "USize" && token["type"] == "ByteSlice")
    })
}

pub(super) fn is_framing_header(signature: &Value) -> bool {
    signature["result"] == "U64" && signature["parameters"].as_array().is_some_and(|parameters| {
        matches!(parameters.as_slice(), [header] if header["type"] == "ByteSlice")
    })
}

pub(super) fn covers(signature: &Value) -> bool {
    is_field_end(signature) || is_token_scan(signature) || is_framing_header(signature) || signature["parameters"]
        .as_array()
        .is_some_and(|parameters| {
            let types: Vec<_> = parameters.iter().map(|p| p["type"].as_str()).collect();
            match types.as_slice() {
                [Some("ByteSlice"), Some("I32")] => signature["result"] == "I32",
                [Some("ByteSlice"), Some("Bool")] => signature["result"] == "Bool",
                slots if slots.len() <= 3 && slots.iter().filter(|ty| **ty == Some("ByteSlice")).count() == 1
                    && slots.iter().all(|ty| matches!(ty, Some("ByteSlice" | "USize"))) => {
                    signature["result"] == "Bool"
                }
                _ => false,
            }
        })
}

pub(super) fn checked_lowering(
    package: &Package,
    provided: &str,
    signature: &Value,
    body: &ScalarBody,
) -> Result<syn::Block> {
    let empty = changes::contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    if provided != empty {
        let accepted = match llmlang_spg::canonical_ast::byte_program::refusal::scalar_rule(provided) {
            Some("reject_unless(n0 == 40)" | "frame_header_le()") => is_framing_header(signature),
            Some("reject_unless(n0 == 64)" | "accept_empty_input()" | "utf8_bytes()" | "lower_hex_key()") =>
                signature["result"] == "Bool" && body.parameters == [sequence()],
            Some("reject_unless(1 <= n0 <= 64)") if llmlang_spg::named_function_text::bounded_c_str::extent(body).is_some() => true,
            Some("reject_unless(1 <= n0 <= 64)" | "identifier_bytes()") => signature["result"] == "Bool"
                && body.parameters == [sequence(), BodyType::Scalar(ScalarType::Bool)],
            _ => false,
        };
        if !accepted {
            return Err(validation("unsupported guarded byte read contract or signature"));
        }
        changes::check_exact_function_contract(package, provided)?;
    }

    if body.callable_form != ScalarCallableForm::Ordinary
        || body.callable_kind != ScalarCallableKind::Synchronous
    {
        return Err(validation(
            "guarded byte reads require an ordinary synchronous body",
        ));
    }
    if let Some(width) = llmlang_spg::named_function_text::bounded_c_str::extent(body) {
        use llmlang_spg::{canonical_ast::byte_program::refusal, named_function_text::bounded_c_str};
        check_c_str_guard(package)?;
        if !refusal::scalar_rule(provided).is_some_and(|rule| bounded_c_str::admits(width, rule))
            || signature["result"] != "Bool" || signature["parameters"].as_array().map(Vec::len) != Some(1)
            || signature["parameters"][0]["type"] != "ByteSlice"
        {
            return Err(validation("wrong shared C-string guard contract, intrinsic or parameter"));
        }
        let input = parameter(signature, 0)?;
        let length = super::primitive_contracts::sequence_length(syn::parse_quote!(#input));
        return Ok(syn::parse_quote!({
            if #length != #width { return Ok(false); }
            Ok(core::ffi::CStr::from_bytes_with_nul(#input).is_ok())
        }));
    }
    if is_framing_header(signature) {
        if *body != llmlang_spg::named_function_text::framing_header_body() {
            return Err(validation("framing header requires the exact length guard, ordered bytes and both size bounds"));
        }
        let header = parameter(signature, 0)?;
        let length = checked_length(package, syn::parse_quote!(__header))?;
        return Ok(syn::parse_quote!({
            let __header = #header;
            if #length != 40 { return Ok(0); }
            let __compressed = u64::from(u32::from_le_bytes([__header[0], __header[1], __header[2], __header[3]]));
            let __raw = u64::from(u32::from_le_bytes([__header[4], __header[5], __header[6], __header[7]]));
            if __compressed == 0 || __compressed > 1052704 || __raw == 0 || __raw > 1048576 {
                return Ok(0);
            }
            Ok((__raw << 32) | __compressed)
        }));
    }
    if is_field_end(signature) {
        if *body != llmlang_spg::named_function_text::field_end_body() {
            return Err(validation("field end requires both length guards and the four ordered little-endian bytes"));
        }
        let input = parameter(signature, 0)?;
        let start = parameter(signature, 1)?;
        let length = checked_length(package, syn::parse_quote!(__input))?;
        // The first guard establishes start + 4 <= length before
        // converting start to a machine index. Widening the U32 count and
        // checking the remainder proves the final U64 additions.
        return Ok(syn::parse_quote!({
            let (__input, __start) = (#input, #start);
            let __length = #length as u64;
            if __start > __length || __length - __start < 4 {
                return Ok(__length + 1);
            }
            let __at = __start as usize;
            let __count = u64::from(u32::from_le_bytes([
                __input[__at], __input[__at + 1], __input[__at + 2], __input[__at + 3],
            ]));
            if __count > __length - __start - 4 {
                return Ok(__length + 1);
            }
            Ok(__start + 4 + __count)
        }));
    }
    if is_token_scan(signature) {
        if *body != llmlang_spg::named_function_text::token_scan_body() {
            return Err(validation("token scan requires the exact cursors, guarded window and word boundary"));
        }
        let input = parameter(signature, 0)?;
        let start = parameter(signature, 1)?;
        let token = parameter(signature, 2)?;
        let length = checked_length(package, syn::parse_quote!(__input))?;
        let count = super::primitive_contracts::sequence_length(syn::parse_quote!(__token));
        // The length checks dominate both view endpoints, while the
        // boundary checks dominate the two final indexed reads.
        return Ok(syn::parse_quote!({
            let (__input, __start, __token) = (#input, #start, #token);
            let __length = #length as u64;
            let mut __at = __start;
            while __at < __length && matches!(__input[__at as usize], b' ' | b'\t' | b'\r' | b'\n') {
                __at += 1;
            }
            let __count = #count as u64;
            if __at > __length || __count > __length - __at
                || &__input[__at as usize..(__at + __count) as usize] != __token
            {
                return Ok(__length + 1);
            }
            let __end = __at + __count;
            if __count > 0 && __end < __length {
                let __word_end = match __token[(__count - 1) as usize] {
                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' => true,
                    _ => false,
                };
                if __word_end {
                    match __input[__end as usize] {
                        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | 128..=255 => return Ok(__length + 1),
                        _ => (),
                    }
                }
            }
            Ok(__end)
        }));
    }
    if signature["result"] == "Bool" {
        if body.parameters == [sequence()] && *body == llmlang_spg::canonical_ast::framing_utf8::scan() {
            let input = parameter(signature, 0)?;
            // The checked lead ranges, first continuation restrictions, and
            // remaining continuation loop recognize precisely valid UTF-8.
            return Ok(syn::parse_quote!({ Ok(core::str::from_utf8(#input).is_ok()) }));
        }
        if let Some(range) = GuardedByteRange::check(body) {
            changes::check_intrinsic_path(package, super::native::SLICE_LEN)?;
            return bounded_range(signature, range);
        }
        if signature["parameters"][2]["type"] == "USize"
            || matches!(body.statements.first(), Some(Statement::Let {
                initializer: Expression::ByteString { .. }, ..
            }))
        {
            return Err(validation("byte range comparison needs dominating bounds on the exact shared slice"));
        }
        framing(package, signature, body)
    } else {
        signed_offset(package, provided, signature, body)
    }
}

fn bounded_range(signature: &Value, range: GuardedByteRange<'_>) -> Result<syn::Block> {
    let slot = |index: usize, ty: &str| {
        if signature["parameters"][index]["type"] != ty {
            return Err(validation("byte range operand does not match its declared type"));
        }
        parameter(signature, index)
    };
    let parameter_count = signature["parameters"].as_array().map(Vec::len);
    let length = super::primitive_contracts::sequence_length(syn::parse_quote!(__bytes));
    match (range, parameter_count) {
        (GuardedByteRange::ProperPrefix(bytes), Some(1)) => {
            let input = slot(0, "ByteSlice")?;
            let prefix = syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
            let width = super::primitive_contracts::sequence_length(syn::parse_quote!(__prefix));
            Ok(syn::parse_quote!({
                let __bytes = #input;
                let __prefix = #prefix;
                let __width = #width;
                if #length <= __width { return Ok(false); }
                Ok(&__bytes[..__width] == __prefix)
            }))
        }
        (GuardedByteRange::OpenSuffix { bytes, input, start }, Some(2)) => {
            let input = slot(input, "ByteSlice")?;
            let literal = syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
            let start = slot(start, "USize")?;
            Ok(syn::parse_quote!({
                let (__bytes, __start) = (#input, #start);
                if __start > #length as u64 { return Ok(false); }
                Ok(&__bytes[__start as usize..] == #literal)
            }))
        }
        (GuardedByteRange::Bounded { bytes, input, start, end }
        | GuardedByteRange::BoundedInline { bytes, input, start, end }, Some(3)) => {
            let input = slot(input, "ByteSlice")?;
            let prefix = syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
            let start = slot(start, "USize")?;
            let end = slot(end, "USize")?;
            Ok(syn::parse_quote!({
                let (__bytes, __start, __end) = (#input, #start, #end);
                if __start > __end || __end > #length as u64 { return Ok(false); }
                Ok(&__bytes[__start as usize..__end as usize] == #prefix)
            }))
        }
        _ => Err(validation("byte range body does not match the exact signature")),
    }
}

/// Check both legacy paths against the same namespace at authoring and replay.
pub(super) fn check_c_str_guard(package: &Package) -> Result<()> {
    super::unified_source::check_c_str_intrinsic(package)?;
    changes::check_intrinsic_path(package, super::native::SLICE_LEN)
}

fn sequence() -> BodyType {
    BodyType::Sequence {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        role: BorrowRole::Shared,
    }
}

fn binding(id: u32) -> Box<Expression> {
    Box::new(Expression::Binding { id })
}

fn signed_offset(
    package: &Package, provided: &str, signature: &Value, body: &ScalarBody,
) -> Result<syn::Block> {
    let signed = BodyType::Scalar(ScalarType::I32);
    if body.parameters != [sequence(), signed.clone()] || body.result != signed
        || signature["result"] != "I32" || signature["parameters"][0]["type"] != "ByteSlice"
        || signature["parameters"][1]["type"] != "I32"
        || signature["parameters"].as_array().map(Vec::len) != Some(2)
    {
        return Err(validation("signed byte lookup signature differs from its typed body"));
    }
    // Preserve the existing out-of-range result and prove that only valid
    // requests read, exactly once, from the requested slot. The checker
    // includes the typed body and the generated query in the subject.
    let subject = serde_json::json!([package.manifest, signature, provided]);
    crate::sequence_proof::typed_index::checked_guarded(body, -1, &subject)
        .map_err(|error| validation(format!(
            "cannot establish signed byte lookup with strict length bound and out-of-range sentinel ({error})"
        )))?;
    let inputs = [parameter(signature, 0)?, parameter(signature, 1)?];
    let block = crate::callable_source::validator_native_comparison::scalar_block(body, &inputs)?;
    crate::frame_validator::ordinary_rust::scalar_block(body, &inputs, &block)?;
    Ok(block)
}

fn parameter(signature: &Value, id: usize) -> Result<syn::Ident> {
    syn::parse_str(
        signature["parameters"][id]["name"]
            .as_str()
            .ok_or_else(|| validation("missing guarded byte read parameter"))?,
    )
    .map_err(validation)
}

/// Retained parser bodies use the historical length spelling. A binding
/// in the reopened graph must never silently become a primitive read.
fn checked_length(package: &Package, operand: syn::Expr) -> Result<syn::Expr> {
    changes::check_intrinsic_path(package, super::native::SLICE_LEN)?;
    Ok(super::primitive_contracts::sequence_length(operand))
}

fn framing(package: &Package, signature: &Value, body: &ScalarBody) -> Result<syn::Block> {
    use ScalarType::{Bool, Usize, U8};
    let invalid = || {
        validation(
        "the byte scan requires a zero-based unit-step counter strictly below this slice's length",
    )
    };
    let input = parameter(signature, 0)?;
    let word = |n: &str| Expression::Integer {
        ty: Usize,
        value: n.into(),
    };
    let length = Expression::SliceLen {
        operand: binding(0),
    };
    let cmp = |operator, left, right| Expression::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    };
    let reject = |condition| Statement::If {
        condition,
        then_branch: vec![Statement::Return {
            value: Expression::Bool { value: false },
        }],
        else_branch: vec![],
    };

    let count = checked_length(package, syn::parse_quote!(__slice))?;
    let (counter, bound, setup, rest) = match body.statements.as_slice() {
        [guard, rest @ ..]
            if body.parameters == [sequence()]
                && guard == &reject(cmp(Comparison::NotEqual, length.clone(), word("64"))) =>
        {
            (
                1,
                word("64"),
                quote! {
                    let __slice = #input;
                    let __mixed = false;
                    if #count != 64 { return Ok(false); }
                },
                rest,
            )
        }
        [let_length, guard, rest @ ..]
            if body.parameters == [sequence(), BodyType::Scalar(Bool)]
                && let_length
                    == &(Statement::Let {
                        id: 2,
                        ty: BodyType::Scalar(Usize),
                        initializer: length,
                    })
                && guard
                    == &reject(Expression::LogicalOr {
                        left: Box::new(cmp(Comparison::Equal, *binding(2), word("0"))),
                        right: Box::new(cmp(Comparison::Greater, *binding(2), word("64"))),
                    }) =>
        {
            let mixed = parameter(signature, 1)?;
            (
                3,
                *binding(2),
                quote! {
                    let (__slice, __mixed) = (#input, #mixed);
                    let __length = #count;
                    if __length == 0 || __length > 64 { return Ok(false); }
                },
                rest,
            )
        }
        _ => return Err(invalid()),
    };
    let [Statement::Let {
        id,
        ty: BodyType::Scalar(Usize),
        initializer,
    }, Statement::While {
        condition,
        body: loop_body,
        measure,
    }, Statement::Return {
        value: Expression::Bool { value: true },
    }] = rest
    else {
        return Err(invalid());
    };
    let [read, Statement::If {
        condition: predicate,
        ..
    }, step] = loop_body.as_slice()
    else {
        return Err(invalid());
    };
    if body.result != BodyType::Scalar(Bool)
        || *id != counter
        || initializer != &word("0")
        || condition != &cmp(Comparison::Less, *binding(counter), bound.clone())
        || measure
            != &(LoopMeasure {
                counter,
                bound,
                direction: LoopDirection::IncrementToBound,
            })
        || read
            != &(Statement::Let {
                id: counter + 1,
                ty: BodyType::Scalar(U8),
                initializer: Expression::Index {
                    base: binding(0),
                    index: binding(counter),
                },
            })
        || loop_body[1] != reject(predicate.clone())
        || step
            != &(Statement::Assign {
                place: Place::Local { id: counter },
                value: Expression::CheckedArithmetic {
                    operator: CheckedArithmetic::Add,
                    left: binding(counter),
                    right: Box::new(word("1")),
                },
            })
    {
        return Err(invalid());
    }

    let predicate = lower_predicate(predicate, counter)?;
    // On either accepted prefix, the immutable bound is the slice length,
    // at most 64. Each visit is in bounds and the unit step fits USize.
    // Enumerating the same slice preserves read and early-return order.
    Ok(syn::parse_quote!({
        #setup
        for (__index, &__byte) in __slice.iter().enumerate() {
            let __index = __index as u64;
            if #predicate { return Ok(false); }
        }
        Ok(true)
    }))
}

fn lower_predicate(expression: &Expression, counter: u32) -> Result<proc_macro2::TokenStream> {
    let lower = |operand| lower_predicate(operand, counter);
    match expression {
        Expression::Binding { id } if *id == counter => Ok(quote!(__index)),
        Expression::Binding { id } if *id == counter + 1 => Ok(quote!(__byte)),
        Expression::Binding { id: 1 } if counter == 3 => Ok(quote!(__mixed)),
        Expression::Integer {
            ty: ScalarType::U8,
            value,
        } => {
            let value = value.parse::<u8>().map_err(validation)?;
            Ok(quote!(#value))
        }
        Expression::Integer {
            ty: ScalarType::Usize,
            value,
        } => {
            let value = value.parse::<u64>().map_err(validation)?;
            Ok(quote!(#value))
        }
        Expression::Compare {
            operator,
            left,
            right,
        } => {
            let operator = match operator {
                Comparison::Equal => quote!(==),
                Comparison::NotEqual => quote!(!=),
                Comparison::Less => quote!(<),
                Comparison::LessOrEqual => quote!(<=),
                Comparison::Greater => quote!(>),
                Comparison::GreaterOrEqual => quote!(>=),
            };
            let (left, right) = (lower(left)?, lower(right)?);
            Ok(quote!((#left #operator #right)))
        }
        Expression::LogicalAnd { left, right } => {
            let (left, right) = (lower(left)?, lower(right)?);
            Ok(quote!((#left && #right)))
        }
        Expression::LogicalOr { left, right } => {
            let (left, right) = (lower(left)?, lower(right)?);
            Ok(quote!((#left || #right)))
        }
        Expression::LogicalNot { operand } => {
            let operand = lower(operand)?;
            Ok(quote!(!#operand))
        }
        _ => Err(validation(
            "the byte scan predicate is outside pure boolean and scalar comparisons",
        )),
    }
}

#[test]
fn signed_lookup_lowers_the_proved_comparison_and_checks_its_operands() {
    use llmlang_spg::{language_component_registry_digest, Manifest, CALLABLE_EFFECTS_LANGUAGE_VERSION};
    use quote::ToTokens;
    let package = Package::empty(Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    });
    let sig = llmlang_spg::parse_function_signature(
        &package.manifest, "(b1: ByteSlice, b0: I32) -> I32",
    ).unwrap();
    let empty = changes::contract_identity(&package.manifest, "function", &Value::Null, std::iter::empty()).unwrap();
    let mut body = llmlang_spg::named_function_text::signed_read_body();
    let lower = |body: &ScalarBody| checked_lowering(&package, &empty, &sig.typed, body);
    let prior = lower(&body).unwrap();
    let Statement::If { condition: Expression::Compare { operator, left, right }, .. } =
        &mut body.statements[0] else { panic!() };
    std::mem::swap(left, right);
    *operator = Comparison::Greater;
    let emitted = lower(&body).unwrap();
    assert_ne!(prior.to_token_stream().to_string(), emitted.to_token_stream().to_string());
    let inputs = [parameter(&sig.typed, 0).unwrap(), parameter(&sig.typed, 1).unwrap()];
    assert!(crate::frame_validator::ordinary_rust::scalar_block(&body, &inputs, &prior).is_err());
    let Statement::If { condition: Expression::Compare { operator, .. }, .. } =
        &mut body.statements[2] else { panic!() };
    *operator = Comparison::Greater;
    assert!(lower(&body).is_err());
}

#[test]
fn shared_guard_rejects_shadowing_of_either_operation() {
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    }).as_unified_profile().unwrap();
    check_c_str_guard(&package).unwrap();
    for name in ["slice.len", "slice::len", "slice.as_c_str", "slice::as_c_str"] {
        package.tables.get_mut("interfaces").unwrap().insert("prototype".into(), serde_json::json!({"name": name}));
        assert!(check_c_str_guard(&package).is_err(), "{name}");
    }
}

#[test]
fn retained_parser_lengths_reject_a_rebound_path() {
    use llmlang_spg::named_function_text::{field_end_body, framing_header_body, token_scan_body};
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    }).as_unified_profile().unwrap();
    let empty = changes::contract_identity(&package.manifest, "function", &Value::Null, std::iter::empty()).unwrap();
    for (header, body) in [
        ("(bytes: ByteSlice) -> U64", framing_header_body()),
        ("(data: ByteSlice, start: USize) -> USize", field_end_body()),
        ("(src: ByteSlice, at: USize, key: ByteSlice) -> USize", token_scan_body()),
    ] {
        let sig = llmlang_spg::parse_function_signature(&package.manifest, header).unwrap();
        for (name, accepts) in [("other.len", true), ("slice.len", false), ("slice::len", false)] {
            package.tables.get_mut("interfaces").unwrap()
                .insert("prototype".into(), serde_json::json!({"name": name}));
            let result = checked_lowering(&package, &empty, &sig.typed, &body);
            assert_eq!(result.is_ok(), accepts, "{header} with {name}");
        }
    }
}

#[test]
fn range_replay_rechecks_the_length_namespace() {
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    }).as_unified_profile().unwrap();
    let sig = llmlang_spg::parse_function_signature(
        &package.manifest, "(data: ByteSlice, a: USize, b: USize) -> Bool",
    ).unwrap();
    let empty = changes::contract_identity(&package.manifest, "function", &Value::Null, std::iter::empty()).unwrap();
    let block = syn::parse_quote!({
        if a > b || b > slice::len(data) || &data[a..b] != b"window" {
            return false;
        }
        true
    });
    let body = super::callable_source::project_named_byte_body(&package, sig.clone(), &block).unwrap();
    let lower = |p: &Package| checked_lowering(p, &empty, &sig.typed, &body);
    assert!(lower(&package).is_ok());
    for (name, accepts) in [("other.len", true), ("slice.len", false), ("slice::len", false)] {
        package.tables.get_mut("interfaces").unwrap()
            .insert("prototype".into(), serde_json::json!({"name": name}));
        assert_eq!(lower(&package).is_ok(), accepts, "{name}");
    }
}
