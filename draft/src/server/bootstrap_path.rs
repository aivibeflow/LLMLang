//! Independent U018 reference for the framing byte vector helpers. Check the whole
//! emitted function and its historical edges before projecting the two calls.
use super::{
    bootstrap_profile::{self, PROFILE},
    changes,
    framing_projection::{self, Bootstrap, OWNER},
    native, obligations, validation, Package, Result,
};
use llmlang_spg::canonical_ast::{
    ArgumentRole::{Exclusive, Shared},
    BodyType, BorrowRole, Expression as E, OwnerBorrow, OwnerKind, PackageCall, PackageCallSignature, ScalarBody,
    ScalarType::U8,
    Statement as S,
};
use quote::{quote, ToTokens};

pub(super) const PATH: &str = "987d54e8780cd92bda863e5242f2c2f41a9ceb6a8b067a516002976794a8dc0c";
pub(super) const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
pub(super) const TO_VEC: &str = "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832";
pub(super) const EXTEND: &str = "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1";
pub(super) const FIELD_BYTES: &str = "5afdaf521125f45334465401962548574ecb08fed2642580764b07f167987c37";
const FIELD_BYTES_HASH: &str = "8bf276cbf32f5ab687e7ff11664e05ca525b66ae9edbc5eeb61c030b10988a62";
pub(super) const VERIFICATION_RECORD: &str = "f6045add4c817073f1fa4da5e1ed56e5131d2efe516fb486d51604c821f3aa76";
pub(super) const PUSH: &str = "9ec49a7e4d5c1fc2c79604042ec41ba723a9532a66b01eb0d360fc1accaa23b5";
const VERIFICATION_RECORD_HASH: &str = "5793a0f82f99ddb46659668a44f216d4022d91fe05f65066ed5308e6b9220860";

/// Compare the full caller of the packed field-span helper.
pub(super) fn compare_field_bytes(
    package: &Package, bootstrap: &Bootstrap, file: &syn::File,
) -> Result<(String, String)> {
    use llmlang_spg::canonical_ast::BOOTSTRAP_FIELD_SPAN;

    check_private(package, bootstrap, OWNER, FIELD_BYTES,
        "(record: ByteSlice, fields: ByteSlice, count: U8) -> ByteVec", 1, 3)?;
    if !direct(bootstrap, FIELD_BYTES, BOOTSTRAP_FIELD_SPAN) {
        return Err(validation("missing exact framing field-span call"));
    }
    let item = framing_projection::emitted(file, native::source_symbol(FIELD_BYTES))?;
    let vectors = byte_vectors(bootstrap, FIELD_BYTES)?;
    let old = historical_field_bytes(item, &vectors)?;
    let candidate = source_field_bytes(package, &package.tables["functions"][FIELD_BYTES])?;
    let historical_hash = old.body_hash().map_err(validation)?;
    assert_eq!(historical_hash, FIELD_BYTES_HASH, "independently encoded framing field emitter");
    Ok((historical_hash, candidate.body_hash().map_err(validation)?))
}

/// Match the emitted borrowed arguments and reconstruct every loop update.
fn historical_field_bytes(item: &syn::ItemFn, calls: &ByteVectors) -> Result<ScalarBody> {
    use llmlang_spg::canonical_ast::{
        ArgumentRole::Value, CheckedArithmetic, Comparison, ConversionMode, DirectCall,
        DirectCallSignature, LoopDirection, LoopMeasure, Place, ScalarType::{U32, U64, Usize},
        WordType, BOOTSTRAP_FIELD_SPAN,
    };

    let [name, clone, extend, span] = [FIELD_BYTES, TO_VEC, EXTEND, BOOTSTRAP_FIELD_SPAN].map(native::source_symbol);
    let expected = quote! {
        fn #name(record: &[u8], fields: &[u8], count: u8) -> Vec<u8> {
            let mut output = #clone(&(&b""[..])[..]);
            let mut field: u8 = 0;
            while field < count {
                let value = #span(fields, field);
                let start = (value >> 32) as Usize;
                let length = (value as u32) as Usize;
                let base = (field as Usize) * 8;
                #extend(&mut (output), &(&fields[base + 4..base + 8])[..]);
                #extend(&mut (output), &(&record[start..start + length])[..]);
                field += 1;
            }
            output
        }
    };
    if item.to_token_stream().to_string() != expected.to_string() {
        return Err(validation(format!("changed field-byte emission: {}", item.to_token_stream())));
    }

    let v = |id| E::Binding { id };
    let number = |ty, value: u8| E::Integer { ty, value: value.to_string() };
    let convert = |source, operand| E::IntegerConversion {
        source, target: Usize, mode: ConversionMode::Proof, operand: Box::new(operand),
    };
    let op = |operator, left, right| E::CheckedArithmetic {
        operator, left: Box::new(left), right: Box::new(right),
    };
    let local = |id, ty, initializer| S::Let { id, ty: BodyType::Scalar(ty), initializer };
    let window = |input, start, end| E::RangeSlice {
        base: Box::new(v(input)), start: Box::new(start), end: Some(Box::new(end)),
    };
    let base_offset = |n| op(CheckedArithmetic::Add, v(8), number(Usize, n));
    let result = vector(OwnerBorrow::Owned);
    Ok(ScalarBody {
        callable_form: Default::default(), callable_kind: Default::default(),
        parameters: vec![slice(), slice(), BodyType::Scalar(U8)],
        result: result.clone(),
        statements: vec![
            S::Let { id: 3, ty: result, initializer: calls.clone_bytes(literal(b"")) },
            local(4, U8, number(U8, 0)),
            S::While {
                condition: E::Compare { operator: Comparison::Less, left: Box::new(v(4)), right: Box::new(v(2)) },
                measure: LoopMeasure { counter: 4, bound: v(2), direction: LoopDirection::IncrementToBound },
                body: vec![
                    local(5, U64, E::DirectCall {
                        reference: DirectCall { impl_hash: BOOTSTRAP_FIELD_SPAN.into(), required_contract_hash: CONTRACT.into() },
                        signature: DirectCallSignature::Borrowed {
                            parameters: vec![slice(), BodyType::Scalar(U8)],
                            argument_roles: vec![Shared, Value], result: BodyType::Scalar(U64),
                        },
                        arguments: vec![v(1), v(4)],
                    }),
                    local(6, Usize, convert(U64, E::WordShift { left_shift: false, operand: Box::new(v(5)), count: 32 })),
                    local(7, Usize, convert(U32, E::WordCast { source: WordType::U64, target: WordType::U32, operand: Box::new(v(5)) })),
                    local(8, Usize, op(CheckedArithmetic::Multiply, convert(U8, v(4)), number(Usize, 8))),
                    calls.append(3, window(1, base_offset(4), base_offset(8))),
                    calls.append(3, window(0, v(6), op(CheckedArithmetic::Add, v(6), v(7)))),
                    S::Assign { place: Place::Local { id: 4 }, value: op(CheckedArithmetic::Add, v(4), number(U8, 1)) },
                ],
            },
            S::Return { value: v(3) },
        ],
    })
}

/// Project the caller using its published stdlib dependency and exact direct pin.
fn source_field_bytes(package: &Package, row: &serde_json::Value) -> Result<ScalarBody> {
    let imports = super::bootstrap_calls::byte_vectors(package)?;
    super::callable_source::project_with_imports(
        package, package.function_signature(row).map_err(validation)?,
        row["canonical_body"].as_str().ok_or_else(|| validation("missing field-byte source"))?,
        &imports,
    )
}

/// Compare the historical verification record writer and its final check.
pub(super) fn compare_verification_record(
    package: &Package, bootstrap: &Bootstrap, file: &syn::File,
) -> Result<(String, String)> {
    use llmlang_spg::canonical_ast::{BOOTSTRAP_FIELD_SPAN, BOOTSTRAP_VERIFY_MATERIAL};

    check_private(package, bootstrap, OWNER, VERIFICATION_RECORD, "(record: ByteSlice, fields: ByteSlice) -> Bool", 1, 5)?;
    if !direct(bootstrap, CONTENT_CALLER, VERIFICATION_RECORD)
        || !direct(bootstrap, VERIFICATION_RECORD, BOOTSTRAP_FIELD_SPAN)
        || !direct(bootstrap, VERIFICATION_RECORD, BOOTSTRAP_VERIFY_MATERIAL)
    {
        return Err(validation("changed verification record call sequence"));
    }
    let item = framing_projection::emitted(file, native::source_symbol(VERIFICATION_RECORD))?;
    let vectors = byte_vectors(bootstrap, VERIFICATION_RECORD)?;
    let push = requirement(bootstrap, VERIFICATION_RECORD, PUSH,
        "stdlib.push_value", "<T>(output: MutVector<T>, value: T) -> Unit")?;
    let old = historical_verification_record(item, &vectors, &push)?.body_hash().map_err(validation)?;
    assert_eq!(old, VERIFICATION_RECORD_HASH, "independently encoded verification record");
    let row = &package.tables["functions"][VERIFICATION_RECORD];
    let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing verification record source"))?;
    let candidate = verification_record_source(package, row, source)?.body_hash().map_err(validation)?;
    Ok((old, candidate))
}

/// Project the source using the caller's original stdlib version.
fn verification_record_source(package: &Package, row: &serde_json::Value, source: &str) -> Result<ScalarBody> {
    super::callable_source::project_with_imports(
        package, package.function_signature(row).map_err(validation)?, source,
        &super::bootstrap_calls::verification_vectors(package)?,
    )
}

/// Match the complete emitted Rust before rebuilding its canonical operations.
fn historical_verification_record(item: &syn::ItemFn, calls: &ByteVectors, push: &PackageCall) -> Result<ScalarBody> {
    use llmlang_spg::canonical_ast::{
        ArgumentRole::Value, CheckedArithmetic::Add, Comparison::Less, ConversionMode::Proof,
        DirectCall, DirectCallSignature, LoopDirection::IncrementToBound, LoopMeasure, Place,
        ScalarType::{Bool, U32, U64, Usize}, WordType, BOOTSTRAP_FIELD_SPAN, BOOTSTRAP_VERIFY_MATERIAL,
    };
    let [name, clone, extend, push_symbol, span, check] = [
        VERIFICATION_RECORD, TO_VEC, EXTEND, PUSH, BOOTSTRAP_FIELD_SPAN, BOOTSTRAP_VERIFY_MATERIAL,
    ].map(native::source_symbol);
    let expected = quote! {
        fn #name(record: &[u8], fields: &[u8]) -> bool {
            let mut data = #clone(&(&b"[\"llmlang-verification-run/v2\""[..])[..]);
            let mut field: u8 = 1;
            while field < 5 {
                let span = #span(fields, field);
                let start = (span >> 32) as Usize;
                let length = (span as u32) as Usize;
                #extend(&mut (data), &(b",\"")[..]);
                #extend(&mut (data), &(&record[start..start + length])[..]);
                #push_symbol(&mut (data), b'"');
                field += 1;
            }
            #push_symbol(&mut (data), b']');
            #check(&record[2..66], &data[..])
        }
    };
    if item.to_token_stream().to_string() != expected.to_string() {
        return Err(validation(format!("changed verification record emission: {}", item.to_token_stream())));
    }

    let v = |id| E::Binding { id };
    let n = |ty, value: u8| E::Integer { ty, value: value.to_string() };
    let local = |id, ty, initializer| S::Let { id, ty: BodyType::Scalar(ty), initializer };
    let window = |start, end| E::RangeSlice { base: Box::new(v(0)), start: Box::new(start), end: Some(Box::new(end)) };
    let widen = |source, operand| E::IntegerConversion { source, target: Usize, mode: Proof, operand: Box::new(operand) };
    let add = |left, right| E::CheckedArithmetic { operator: Add, left: Box::new(left), right: Box::new(right) };
    let direct_call = |id: &str, parameters, argument_roles, result, arguments| E::DirectCall {
        reference: DirectCall { impl_hash: id.into(), required_contract_hash: CONTRACT.into() },
        signature: DirectCallSignature::Borrowed { parameters, argument_roles, result },
        arguments,
    };
    let push_signature = PackageCallSignature::byte_vector(push).map_err(validation)?;
    let push_byte = |byte| S::Discard { value: E::PackageCall {
        reference: push.clone(),
        signature: push_signature.clone(),
        arguments: vec![v(2), n(U8, byte)],
    } };
    Ok(ScalarBody {
        callable_form: Default::default(), callable_kind: Default::default(),
        parameters: vec![slice(), slice()],
        result: BodyType::Scalar(Bool),
        statements: vec![
            S::Let { id: 2, ty: vector(OwnerBorrow::Owned),
                initializer: calls.clone_bytes(literal(b"[\"llmlang-verification-run/v2\"")) },
            local(3, U8, n(U8, 1)),
            S::While {
                condition: E::Compare { operator: Less, left: Box::new(v(3)), right: Box::new(n(U8, 5)) },
                measure: LoopMeasure { counter: 3, bound: n(U8, 5), direction: IncrementToBound },
                body: vec![
                    local(4, U64, direct_call(BOOTSTRAP_FIELD_SPAN, vec![slice(), BodyType::Scalar(U8)],
                        vec![Shared, Value], BodyType::Scalar(U64), vec![v(1), v(3)])),
                    local(5, Usize, widen(U64, E::WordShift { left_shift: false, operand: Box::new(v(4)), count: 32 })),
                    local(6, Usize, widen(U32, E::WordCast { source: WordType::U64, target: WordType::U32, operand: Box::new(v(4)) })),
                    calls.append(2, literal(b",\"")),
                    calls.append(2, window(v(5), add(v(5), v(6)))),
                    push_byte(b'"'),
                    S::Assign { place: Place::Local { id: 3 }, value: add(v(3), n(U8, 1)) },
                ],
            },
            push_byte(b']'),
            S::Return { value: direct_call(BOOTSTRAP_VERIFY_MATERIAL, vec![slice(), slice()],
                vec![Shared, Shared], BodyType::Scalar(Bool), vec![window(n(Usize, 2), n(Usize, 66)), v(2)]) },
        ],
    })
}

/// Distinguish the ordered writes, exact key range and pinned final checker.
#[test]
fn verification_record_preserves_bytes_window_and_checker() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let row = &package.tables["functions"][VERIFICATION_RECORD];
    let source = row["canonical_body"].as_str().unwrap();
    let project = |source: &str| verification_record_source(&package, row, source)?.body_hash().map_err(validation);
    assert_eq!(project(source)?, VERIFICATION_RECORD_HASH);
    for (before, after) in [
        ("field < 5", "field < 4"),
        ("data, b'\"'", "data, b'!'"),
        ("data, b']'", "data, b'}'"),
        ("&record[2..66]", "&record[3..67]"),
    ] {
        assert!(source.contains(before), "{before}");
        assert_ne!(project(&source.replace(before, after))?, VERIFICATION_RECORD_HASH, "{after}");
    }
    for (before, after) in [
        ("data, b']'", "data, 93"),
        ("&record[2..66]", "&mut record[2..66]"),
        (llmlang_spg::canonical_ast::BOOTSTRAP_VERIFY_MATERIAL, CONTENT),
    ] {
        assert!(source.contains(before), "{before}");
        assert!(project(&source.replace(before, after)).is_err(), "{after}");
    }
    Ok(())
}

/// Distinguish changes to the caller's packed halves, inputs and borrows.
#[test]
fn field_bytes_rejects_changed_pin_and_keeps_copy_operands() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use llmlang_spg::canonical_ast::BOOTSTRAP_FIELD_SPAN;

    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let mut row = package.tables["functions"][FIELD_BYTES].clone();
    let source = row["canonical_body"].as_str().unwrap().to_owned();
    assert_eq!(source_field_bytes(&package, &row)?.body_hash().map_err(validation)?, FIELD_BYTES_HASH);
    for (before, after) in [
        ("value >> 32", "value >> 31"),
        ("fields, field);", "record, field);"),
        ("base + 4..base + 8", "base..base + 4"),
        ("&record[start..start + length]", "&fields[start..start + length]"),
    ] {
        assert!(source.contains(before));
        row["canonical_body"] = source.replacen(before, after, 1).into();
        assert_ne!(source_field_bytes(&package, &row)?.body_hash().map_err(validation)?, FIELD_BYTES_HASH);
    }
    for pin in [BOOTSTRAP_FIELD_SPAN, CONTRACT] {
        row["canonical_body"] = source.replace(pin, &"00".repeat(32)).into();
        assert!(source_field_bytes(&package, &row).is_err());
    }
    Ok(())
}

fn check_emission(item: &syn::ItemFn) -> Result<()> {
    let [path, clone, extend] = [PATH, TO_VEC, EXTEND].map(native::source_symbol);
    let expected = quote! {
        fn #path(directory: &[u8], suffix: &[u8]) -> Vec<u8> {
            let mut path: Vec<u8> = #clone(&(directory)[..]);
            #extend(&mut (path), &(suffix)[..]);
            path
        }
    };
    if item.to_token_stream().to_string() != expected.to_string() {
        return Err(validation(format!("changed framing path emission: {}", item.to_token_stream())));
    }
    Ok(())
}

// The reference path uses independent byte constants. Native emission
// preserves the literal spelling and adapts each full source separately.
pub(super) const CONTENT: &str = "2746b7f7ab91c46b0a6514a5f98111844ca5bfc2fe04259bfdbf20932e7291bc";
pub(super) const CONTENT_CALLER: &str = "4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc";

fn check_content_emission(item: &syn::ItemFn) -> Result<()> {
    let [content, clone, extend] = [CONTENT, TO_VEC, EXTEND].map(native::source_symbol);
    let expected = quote! {
        fn #content(key: &[u8], content: &[u8]) -> Vec<u8> {
            let mut material: Vec<u8> = #clone(&(&b"llmlang-spg-content/v1\0{\"content\":"[..])[..]);
            #extend(&mut (material), &(content)[..]);
            #extend(&mut (material), &(b",\"key\":\"")[..]);
            #extend(&mut (material), &(key)[..]);
            #extend(&mut (material), &(b"\"}")[..]);
            material
        }
    };
    if item.to_token_stream().to_string() != expected.to_string() {
        return Err(validation(format!("changed framing content emission: {}", item.to_token_stream())));
    }
    Ok(())
}

pub(super) fn direct(bootstrap: &Bootstrap, caller: &str, callee: &str) -> bool {
    bootstrap.output.calls.get(caller).is_some_and(|edges| {
        edges.iter().any(|edge| {
            edge.callee_impl_hash == callee && edge.binding.is_none() && edge.required_contract_hash == CONTRACT
        })
    })
}

fn check_edges(package: &Package, bootstrap: &Bootstrap, id: &str) -> Result<()> {
    let (expected, incoming) = match id {
        PATH => ("(directory: ByteSlice, suffix: ByteSlice) -> ByteVec", 2),
        CONTENT => ("(key: ByteSlice, content: ByteSlice) -> ByteVec", 2),
        PROFILE => ("(input: ByteSlice, root: ByteSlice) -> Bool", 1),
        _ => return Err(validation("unknown framing vector helper")),
    };
    let reachable = if id == CONTENT {
        direct(bootstrap, &bootstrap.root, CONTENT_CALLER) && direct(bootstrap, CONTENT_CALLER, id)
    } else {
        direct(bootstrap, &bootstrap.root, id)
    };
    if !reachable {
        return Err(validation("unreachable framing helper"));
    }
    check_private(package, bootstrap, OWNER, id, expected, incoming, 2)
}

// Check the full set of persisted obligations touching a reachable private
// helper. Repeated occurrences of one edge are checked in the emitted body.
pub(super) fn check_private(
    package: &Package,
    bootstrap: &Bootstrap,
    owner: &str,
    id: &str,
    expected: &str,
    incoming: usize,
    outgoing: usize,
) -> Result<()> {
    let calls = &bootstrap.output.calls;
    let row = package.tables["functions"].get(id).ok_or_else(|| validation("missing vector helper"))?;
    let signature = package.function_signature(row).map_err(validation)?;
    if !bootstrap.output.executable
        || row["impl_hash"] != id
        || package.tables["bindings"].values().any(|binding| binding["impl_hash"] == id)
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != expected
        || row["provided_contract_hash"] != CONTRACT
        || changes::function_identity(&signature.typed, &row["canonical_body"], CONTRACT, ("", ""))? != id
    {
        return Err(validation("changed private bootstrap helper"));
    }
    let resolved = native::resolved_calls(owner, &bootstrap.linked, row, &bootstrap.bindings)?;
    if resolved.len() != outgoing || calls.get(id) != Some(&resolved) {
        return Err(validation("changed bootstrap call selection"));
    }
    let mut touching = obligations::CallsByCaller::from([(id.into(), resolved)]);
    for (caller, edges) in calls {
        for edge in edges.iter().filter(|edge| edge.callee_impl_hash == id) {
            if edge.binding.is_some() || edge.required_contract_hash != CONTRACT {
                return Err(validation("changed direct bootstrap requirement"));
            }
            touching.entry(caller.clone()).or_default().insert(edge.clone());
        }
    }
    let stored: llmlang_spg::Rows = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility" && (row["caller_impl_hash"] == id || row["callee_impl_hash"] == id)
        })
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if touching.len() != incoming + 1 || obligations::rows(&bootstrap.linked, &touching)? != stored {
        return Err(validation("changed incoming or outgoing bootstrap obligations"));
    }
    Ok(())
}

// The historical interface binds a name and public contract. Recover the
// generic signature from the selected function before forming the v2 pin.
pub(super) fn requirement(bootstrap: &Bootstrap, caller: &str, id: &str, name: &str, signature: &str) -> Result<PackageCall> {
    let edge = bootstrap.output.calls[caller]
        .iter()
        .find(|edge| edge.callee_impl_hash == id)
        .ok_or_else(|| validation(format!("missing {name} edge")))?;
    let binding = edge.binding.as_ref().ok_or_else(|| validation("missing stdlib binding"))?;
    let pin = &binding.interface;
    let version = bootstrap
        .linked
        .manifest
        .dependencies
        .get("stdlib")
        .ok_or_else(|| validation("missing historical stdlib dependency"))?;
    let row = bootstrap.linked.tables["functions"].get(id).ok_or_else(|| validation("missing provider"))?;
    let typed = bootstrap.linked.function_signature(row).map_err(validation)?.typed;
    let required = &edge.required_contract_hash;
    if pin.name != name
        || changes::version_identity(version)? != pin.version_hash
        || &pin.required_contract_hash != required
        || row["provided_contract_hash"] != *required
        || changes::interface_identity(name, required)? != pin.interface_hash
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
        || !binding.binding_arch.is_empty()
        || !binding.binding_os.is_empty()
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || llmlang_spg::function_signature_text(&typed).map_err(validation)? != signature
        || changes::function_identity(&typed, &row["canonical_body"], required, ("", ""))? != id
    {
        return Err(validation(format!("changed {name} binding or signature")));
    }
    let hash = row["function_signature_hash"].as_str().ok_or_else(|| validation("missing signature pin"))?;
    Ok(PackageCall {
        package_slot: "stdlib".into(),
        qualified_interface: name.into(),
        required_interface_hash: llmlang_spg::semantic_identity::interface_hash(name, required, hash)
            .map_err(validation)?,
        required_contract_hash: required.clone(),
        function_signature_hash: hash.into(),
    })
}

pub(super) struct ByteVectors {
    clone: PackageCall,
    extend: PackageCall,
}

pub(super) fn slice() -> BodyType {
    BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared }
}

pub(super) fn vector(borrow: OwnerBorrow) -> BodyType {
    BodyType::Owner { element: Box::new(BodyType::Scalar(U8)), kind: OwnerKind::Vector, borrow }
}

pub(super) fn literal(bytes: &[u8]) -> E {
    E::ByteString { length: bytes.len() as u64, bytes: bytes.to_vec() }
}

impl ByteVectors {
    pub(super) fn into_requirements(self) -> (PackageCall, PackageCall) {
        (self.clone, self.extend)
    }

    pub(super) fn clone_bytes(&self, input: E) -> E {
        E::PackageCall {
            reference: self.clone.clone(),
            signature: PackageCallSignature::Specialized {
                type_arguments: [U8],
                parameters: vec![slice()],
                argument_roles: vec![Shared],
                result: vector(OwnerBorrow::Owned),
            },
            arguments: vec![input],
        }
    }

    pub(super) fn append(&self, owner: u32, source: E) -> S {
        S::Discard {
            value: E::PackageCall {
                reference: self.extend.clone(),
                signature: PackageCallSignature::Specialized {
                    type_arguments: [U8],
                    parameters: vec![vector(OwnerBorrow::Exclusive), slice()],
                    argument_roles: vec![Exclusive, Shared],
                    result: BodyType::Unit,
                },
                arguments: vec![E::Binding { id: owner }, source],
            },
        }
    }
}

pub(super) fn byte_vectors(bootstrap: &Bootstrap, id: &str) -> Result<ByteVectors> {
    Ok(ByteVectors {
        clone: requirement(bootstrap, id, TO_VEC, "stdlib.to_vec", "<T>(value: CloneSequence<T>) -> Vector<T>")?,
        extend: requirement(
            bootstrap,
            id,
            EXTEND,
            "stdlib.extend_from_slice",
            "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit",
        )?,
    })
}

pub(super) fn historical(
    package: &Package,
    bootstrap: &Bootstrap,
    id: &str,
    item: &syn::ItemFn,
) -> Result<ScalarBody> {
    check_edges(package, bootstrap, id)?;
    let calls = byte_vectors(bootstrap, id)?;
    let (first, rest) = match id {
        PROFILE => return bootstrap_profile::historical(item, &calls),
        PATH => {
            check_emission(item)?;
            (E::Binding { id: 0 }, vec![E::Binding { id: 1 }])
        }
        CONTENT => {
            check_content_emission(item)?;
            (
                literal(b"llmlang-spg-content/v1\0{\"content\":"),
                vec![E::Binding { id: 1 }, literal(br#","key":""#), E::Binding { id: 0 }, literal(br#""}"#)],
            )
        }
        _ => return Err(validation("unknown framing vector helper")),
    };
    let owned = vector(OwnerBorrow::Owned);
    let mut statements = vec![S::Let { id: 2, ty: owned.clone(), initializer: calls.clone_bytes(first) }];
    statements.extend(rest.into_iter().map(|arg| calls.append(2, arg)));
    statements.push(S::Return { value: E::Binding { id: 2 } });
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice(), slice()],
        result: owned,
        statements,
    })
}

#[test]
fn rejects_wrong_path_borrows_and_source_order() -> Result<()> {
    let path = std::path::Path::new(super::native_projection::PACKAGES).join(crate::framing_projection::ARCHIVE);
    let package = super::Server::load_snapshot(&path)?.0.package();
    let mut bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let item = framing_projection::emitted(&file, native::source_symbol(PATH))?;
    historical(&package, &bootstrap, PATH, item)?;
    let source = item.to_token_stream().to_string();
    for (from, to) in [
        (quote!(&(directory)[..]), quote!(directory)),
        (quote!(&(directory)[..]), quote!(&(directory)[1..])),
        (quote!(&mut (path)), quote!(&(path))),
        (quote!(&(suffix)[..]), quote!(&(directory)[..])),
    ] {
        let changed = source.replace(&from.to_string(), &to.to_string());
        assert_ne!(source, changed);
        assert!(check_emission(&syn::parse_str(&changed).map_err(validation)?).is_err());
    }
    let content = framing_projection::emitted(&file, native::source_symbol(CONTENT))?;
    historical(&package, &bootstrap, CONTENT, content)?;
    let mut swapped = content.clone();
    swapped.block.stmts.swap(1, 3);
    let mut fewer = content.clone();
    fewer.block.stmts.remove(2);
    let mut extra = content.clone();
    extra.block.stmts.insert(2, content.block.stmts[2].clone());
    let source = content.to_token_stream().to_string();
    let changed = source.replace(r"\0", r"\x01");
    assert_ne!(changed, source);
    for altered in [swapped, fewer, extra, syn::parse_str(&changed).map_err(validation)?] {
        assert!(check_content_emission(&altered).is_err());
    }
    bootstrap.output.calls.get_mut(CONTENT).unwrap().retain(|edge| edge.callee_impl_hash != EXTEND);
    assert!(check_edges(&package, &bootstrap, CONTENT).is_err());
    bootstrap.output.calls.get_mut(PATH).unwrap().clear();
    assert!(check_edges(&package, &bootstrap, PATH).is_err());
    Ok(())
}
