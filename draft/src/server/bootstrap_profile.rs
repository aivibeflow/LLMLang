//! U018 reference for the private historical Stage 0 profile matcher.
use super::{
    bootstrap_path::{literal, ByteVectors, EXTEND, TO_VEC},
    native, validation, Result,
};
use llmlang_spg::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic,
    Comparison::{Equal, Less, NotEqual},
    Expression as E, LoopDirection, LoopMeasure, OwnerBorrow, OwnerKind, Place, ScalarBody,
    ScalarType::{Bool, Usize, U8},
    Statement as S,
};
use quote::ToTokens;
use syn::visit_mut::VisitMut;

pub(super) const PROFILE: &str = "3c7d8a242c587b1f459453af53ba31654cf4b4e4831f6639eb3ea019d4b92f1d";

// These bytes belong to the shipped reader's input language. The root pin
// is supplied by the caller between the two literal fragments.
const PREFIX: &[u8] = b"{\"profile\":\"llmlang.stage0.linux-x86_64.v1\",\
    \"package\":{\"path\":\"bootstrap_scalar\",\"snapshot_id\":\"";
const SUFFIX: &[u8] = b"\"},\"dependencies\":[\
    {\"path\":\"builtin\",\"snapshot_id\":\"d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f\"},\
    {\"path\":\"syscalls\",\"snapshot_id\":\"01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661\"},\
    {\"path\":\"stdlib\",\"snapshot_id\":\"8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c\"}]}";

fn check_emission(item: &syn::ItemFn) -> Result<()> {
    // Compare the decoded bytes even when a literal spans source lines.
    struct Bytes;
    impl VisitMut for Bytes {
        fn visit_lit_byte_str_mut(&mut self, lit: &mut syn::LitByteStr) {
            if lit.suffix().is_empty() {
                *lit = syn::LitByteStr::new(&lit.value(), lit.span());
            }
        }
    }
    let mut actual = item.clone();
    Bytes.visit_item_fn_mut(&mut actual);
    let [profile, clone, extend] = [PROFILE, TO_VEC, EXTEND].map(native::source_symbol);
    let [prefix, suffix] = [PREFIX, SUFFIX].map(|bytes| syn::LitByteStr::new(bytes, profile.span()));
    let reference: syn::ItemFn = syn::parse_quote! {
        fn #profile(input: &[u8], root: &[u8]) -> bool {
            let mut expected = #clone(&(&#prefix[..])[..]);
            #extend(&mut (expected), &(root)[..]);
            #extend(&mut (expected), &(#suffix)[..]);
            let mut cursor: Usize = 0;
            let mut index: Usize = 0;
            let mut quoted = false;
            let mut token_end = false;
            while index < <[_]>::len(&(input)[..]) {
                let byte = input[index];
                index += 1;
                if !quoted && (byte == b' ' || byte == b'\r' || byte == b'\n' || byte == b'\t') {
                    continue;
                }
                if cursor == <[_]>::len(&(expected)[..]) || byte != expected[cursor] {
                    return false;
                }
                if byte == b'"' {
                    quoted = !quoted;
                }
                token_end = !quoted;
                cursor += 1;
            }
            cursor == <[_]>::len(&(expected)[..]) && token_end
        }
    };
    if actual.to_token_stream().to_string() != reference.to_token_stream().to_string() {
        return Err(validation(format!("changed framing profile emission: {}", actual.to_token_stream())));
    }
    Ok(())
}

pub(super) fn historical(item: &syn::ItemFn, calls: &ByteVectors) -> Result<ScalarBody> {
    check_emission(item)?;
    // Preserve binding order and both independent cursors. Only index
    // advances when whitespace outside a quoted token skips the comparison.
    let [input, root, expected, cursor, index, quoted, token_end, byte] = [0, 1, 2, 3, 4, 5, 6, 7];
    let var = |id| E::Binding { id };
    let word = |n: u8| E::Integer { ty: Usize, value: n.to_string() };
    let length = |id| E::SliceLen { operand: Box::new(var(id)) };
    let read = |base, offset| E::Index { base: Box::new(var(base)), index: Box::new(var(offset)) };
    let cmp = |operator, left, right| E::Compare { operator, left: Box::new(left), right: Box::new(right) };
    let is = |n: u8| cmp(Equal, var(byte), E::Integer { ty: U8, value: n.to_string() });
    let and = |left, right| E::LogicalAnd { left: Box::new(left), right: Box::new(right) };
    let or = |left, right| E::LogicalOr { left: Box::new(left), right: Box::new(right) };
    let unquoted = || E::LogicalNot { operand: Box::new(var(quoted)) };
    let at_end = || cmp(Equal, var(cursor), length(expected));
    let assign = |id, value| S::Assign { place: Place::Local { id }, value };
    let advance = |id| {
        assign(
            id,
            E::CheckedArithmetic {
                operator: CheckedArithmetic::Add,
                left: Box::new(var(id)),
                right: Box::new(word(1)),
            },
        )
    };
    let branch = |condition, then| S::If { condition, then_branch: vec![then], else_branch: vec![] };
    let whitespace = or(or(or(is(b' '), is(b'\r')), is(b'\n')), is(b'\t'));
    let slice = BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared };
    let vector = BodyType::Owner {
        element: Box::new(BodyType::Scalar(U8)),
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice.clone(), slice],
        result: BodyType::Scalar(Bool),
        statements: vec![
            S::Let { id: expected, ty: vector, initializer: calls.clone_bytes(literal(PREFIX)) },
            calls.append(expected, var(root)),
            calls.append(expected, literal(SUFFIX)),
            S::Let { id: cursor, ty: BodyType::Scalar(Usize), initializer: word(0) },
            S::Let { id: index, ty: BodyType::Scalar(Usize), initializer: word(0) },
            S::Let { id: quoted, ty: BodyType::Scalar(Bool), initializer: E::Bool { value: false } },
            S::Let { id: token_end, ty: BodyType::Scalar(Bool), initializer: E::Bool { value: false } },
            S::While {
                condition: cmp(Less, var(index), length(input)),
                measure: LoopMeasure {
                    counter: index,
                    bound: length(input),
                    direction: LoopDirection::IncrementToBound,
                },
                body: vec![
                    S::Let { id: byte, ty: BodyType::Scalar(U8), initializer: read(input, index) },
                    advance(index),
                    branch(and(unquoted(), whitespace), S::Continue),
                    branch(
                        or(at_end(), cmp(NotEqual, var(byte), read(expected, cursor))),
                        S::Return { value: E::Bool { value: false } },
                    ),
                    branch(is(b'"'), assign(quoted, unquoted())),
                    assign(token_end, unquoted()),
                    advance(cursor),
                ],
            },
            S::Return { value: and(at_end(), var(token_end)) },
        ],
    })
}

#[test]
fn profile_requires_both_appends_and_progress_before_continue() -> Result<()> {
    use super::{
        framing_projection::{emitted, lower_entry, OWNER},
        native_projection::PACKAGES,
        Server,
    };
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let item = emitted(&file, native::source_symbol(PROFILE))?;
    check_emission(item)?;
    for index in [1, 2] {
        let mut dropped = item.clone();
        dropped.block.stmts.remove(index);
        assert!(check_emission(&dropped).is_err());
    }
    let mut reordered = item.clone();
    let syn::Stmt::Expr(syn::Expr::While(scan), _) = &mut reordered.block.stmts[7] else {
        panic!("expected the profile scan");
    };
    scan.body.stmts.swap(1, 2);
    assert!(check_emission(&reordered).is_err());
    Ok(())
}
