//! U018 comparison for stdlib sequence operations and generic sum matches.
//! Recognize the complete emitted Rust functions, including the intrinsic
//! expansion. The historical trees fix binding numbers and the termination
//! measure independently of the callable source reader and its normalizer.
use super::{
    native,
    native_projection::{hashes, lower_leaves, PACKAGES},
    validation, Package, Result, Server,
};
use llmlang_spg::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, Expression as E, LoopDirection, LoopMeasure,
    MatchArm, OwnerBorrow, OwnerKind, Pattern, Place, ScalarBody,
    ScalarType::{Bool, Usize, U8},
    Statement as S,
};
use quote::{format_ident, quote, ToTokens};
use std::{collections::BTreeMap, path::Path};

const OK: &str = "stdlib.ok";
const AND_THEN: &str = "stdlib.and_then";
const EMPTY: &str = "stdlib.is_empty";
const FIRST: &str = "stdlib.first_byte";
const APPEND: &str = "stdlib.append_byte";
const EXTEND: &str = "stdlib.append_bytes";
const WRITE: &str = "stdlib.write_decimal_digits";
const DIGITS: &str = "19118acf82c50d9d93ef61edfa7ff6214802e41a48c66f5e6b06f085856afc2a";
const DIGIT_TYPE: &str = "0704a5da3b5c5109d302c5f627cef74c509602d4536b0fc7907f0bb7b396b63a";

pub(super) fn module<'a>(items: &'a [syn::Item], name: &str) -> Result<&'a [syn::Item]> {
    let mut modules = items.iter().filter_map(|item| match item {
        syn::Item::Mod(m) if m.ident == name => Some(m),
        _ => None,
    });
    match (modules.next().and_then(|m| m.content.as_ref()), modules.next()) {
        (Some((_, body)), None) => Ok(body),
        _ => Err(validation(format!("expected one emitted {name} module"))),
    }
}

pub(super) fn require_item(items: &[syn::Item], expected: proc_macro2::TokenStream) -> Result<()> {
    let expected = expected.to_string();
    if items
        .iter()
        .filter(|item| item.to_token_stream().to_string() == expected)
        .count()
        != 1
    {
        return Err(validation(format!(
            "missing or duplicated emitted item {expected}"
        )));
    }
    Ok(())
}

fn allocation(items: &[syn::Item]) -> Result<()> {
    // Check the imported helpers as well as their definitions. The generated
    // names alone would not establish the bounds check or the push result.
    let imported = |name: &str| {
        items.iter().any(|item| {
            let syn::Item::Use(import) = item else {
                return false;
            };
            let syn::UseTree::Path(path) = &import.tree else {
                return false;
            };
            let syn::UseTree::Group(group) = &*path.tree else {
                return false;
            };
            path.ident == "allocation"
                && group
                    .items
                    .iter()
                    .any(|item| matches!(item, syn::UseTree::Name(binding) if binding.ident == name))
        })
    };
    for name in [
        "Allocation",
        "llmlang_allocation_capacity",
        "llmlang_allocation_len",
        "llmlang_allocation_push",
    ] {
        if !imported(name) {
            return Err(validation(format!("missing runtime import {name}")));
        }
    }
    let runtime = module(items, "allocation")?;
    require_item(
        runtime,
        quote!(
            pub struct Allocation<T> {
                initialized: Vec<T>,
                capacity: usize,
            }
        ),
    )?;
    require_item(
        runtime,
        quote!(
            pub(super) fn llmlang_allocation_capacity<T>(owner: &Allocation<T>) -> usize {
                owner.capacity
            }
        ),
    )?;
    require_item(
        runtime,
        quote!(
            pub(super) fn llmlang_allocation_len<T>(owner: &Allocation<T>) -> usize {
                owner.initialized.len()
            }
        ),
    )?;
    require_item(
        runtime,
        quote!(
            pub(super) fn llmlang_allocation_push<T>(owner: &mut Allocation<T>, value: T) -> Result<(), T> {
                if owner.initialized.len() == owner.capacity {
                    return Err(value);
                }
                owner.initialized.push(value);
                Ok(())
            }
        ),
    )
}

fn historical(name: &str, symbol: &syn::Ident, items: &[syn::Item]) -> Result<ScalarBody> {
    let record = format_ident!("Record_{DIGITS}");
    let digits = (0..20)
        .rev()
        .map(|n| format_ident!("digit_{n:02}"))
        .collect::<Vec<_>>();
    if name == EXTEND {
        allocation(items)?;
    }
    require_item(items, quote!(pub use llmlang_record_owner_0::#symbol;))?;
    let items = module(items, "llmlang_record_owner_0")?;
    // The emitter adds one parent import, record definitions, geometry
    // checks and the generated functions. An additional import or alias
    // could change Result or its variants without changing a function.
    let parent = quote!(use super::*;);
    require_item(items, parent.clone())?;
    for item in items {
        match item {
            syn::Item::Use(import) if import.to_token_stream().to_string() == parent.to_string() => {}
            syn::Item::Struct(record) if record.ident.to_string().starts_with("Record_") => {}
            syn::Item::Fn(function) if function.sig.ident.to_string().starts_with("llmlang_source_") => {}
            syn::Item::Const(check) if check.ident == "_" => {}
            syn::Item::Impl(_) => {}
            _ => return Err(validation("unexpected declaration in the stdlib record owner")),
        }
    }
    let expected: syn::ItemFn = match name {
        OK => syn::parse_quote! {
            pub fn #symbol<T, E>(value: Result<T, E>) -> Option<T> {
                match value { Ok(item) => Some(item), Err(_) => None }
            }
        },
        AND_THEN => syn::parse_quote! {
            pub fn #symbol<T, U>(value: Option<T>, other: impl FnOnce(T) -> Option<U>) -> Option<U> {
                match value { Some(item) => other(item), None => None }
            }
        },
        EMPTY => syn::parse_quote! {
            pub fn #symbol<T>(value: &[T]) -> bool { <[_]>::len(&(value)[..]) == 0 }
        },
        FIRST => syn::parse_quote! {
            pub fn #symbol(bytes: &[u8], needle: u8) -> Option<Usize> {
                let mut index: Usize = 0;
                let length = <[_]>::len(&(bytes)[..]);
                while index < length {
                    if bytes[index] == needle { return Some(index); }
                    index = index + 1;
                }
                None
            }
        },
        APPEND => syn::parse_quote! {
            pub fn #symbol(dst: &mut [u8], prefix: Usize, byte: u8) -> Usize {
                let capacity = <[_]>::len(&(dst)[..]);
                if prefix < capacity {
                    dst[prefix] = byte;
                    prefix + 1
                } else {
                    prefix
                }
            }
        },
        EXTEND => syn::parse_quote! {
            pub fn #symbol(output: &mut Allocation<u8>, input: &[u8]) -> bool {
                let room = llmlang_allocation_capacity(output) - llmlang_allocation_len(output);
                if <[_]>::len(&(input)[..]) > room { return false; }
                for byte in input {
                    if let Err(_) = llmlang_allocation_push(output, *byte) { return false; }
                }
                true
            }
        },
        WRITE => {
            require_item(
                items,
                quote! {
                    #[derive(Clone, Copy)] #[repr(C)]
                    pub struct #record { #(pub #digits: u8,)* }
                },
            )?;
            syn::parse_quote! {
                pub fn #symbol(dst: &mut [u8], digits: #record) -> Usize {
                    let capacity = <[_]>::len(&(dst)[..]);
                    if capacity < 20 { return capacity; }
                    let ascii = [#(digits.#digits,)*];
                    let mut first: Usize = 0;
                    while first < 19 && ascii[first] == 48u8 {
                        first += 1;
                    }
                    let start: Usize = capacity - (20 - first);
                    let mut end: Usize = start;
                    while first < 20 {
                        dst[end] = ascii[first];
                        first += 1;
                        end += 1;
                    }
                    start
                }
            }
        }
        _ => return Err(validation("unknown stdlib traversal")),
    };
    let mut matching = items.iter().filter_map(|item| match item {
        syn::Item::Fn(item) if item.sig.ident == *symbol => Some(item),
        _ => None,
    });
    let actual = matching
        .next()
        .ok_or_else(|| validation(format!("missing emitted {name}")))?;
    if matching.next().is_some()
        || actual.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(validation(format!(
            "historical lowering changed for {name}: {}",
            actual.to_token_stream()
        )));
    }

    reference_body(name)
}

// Slot numbers start at the ordered parameters. The old channel states the
// role of each borrow, store and loop counter without consulting the reader.
fn reference_body(name: &str) -> Result<ScalarBody> {
    use BorrowRole::{Exclusive, Shared};
    use CheckedArithmetic::{Add, Subtract};
    use Comparison::{Equal, Greater, Less};
    const BYTE: BodyType = BodyType::Scalar(U8);
    const WORD: BodyType = BodyType::Scalar(Usize);
    const BOOL: BodyType = BodyType::Scalar(Bool);
    let seq = |role, element| BodyType::Sequence {
        element: Box::new(element),
        role,
    };
    let var = |id| E::Binding { id };
    let slot = |id| Box::new(var(id));
    let word = |n: u8| E::Integer {
        ty: Usize,
        value: n.to_string(),
    };
    let len = |id| E::SliceLen { operand: slot(id) };
    let at = |base, index| E::Index {
        base: slot(base),
        index: slot(index),
    };
    let cmp = |operator, left, right| E::Compare {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    };
    let op = |operator, left, right| E::CheckedArithmetic {
        operator,
        left: Box::new(left),
        right: Box::new(right),
    };
    let plus_one = |id| op(Add, var(id), word(1));
    let step = |id| S::Assign {
        place: Place::Local { id },
        value: plus_one(id),
    };
    let store = |index, value| S::Assign {
        place: Place::Element {
            base: slot(0),
            index: slot(index),
        },
        value,
    };
    let local = |id, initializer| S::Let {
        id,
        ty: WORD,
        initializer,
    };
    let ret = |value| S::Return { value };
    let early = |condition, value| S::If {
        condition,
        then_branch: vec![ret(value)],
        else_branch: vec![],
    };
    let measure = |counter, bound| LoopMeasure {
        counter,
        bound,
        direction: LoopDirection::IncrementToBound,
    };
    let (parameters, result, statements) = match name {
        OK | AND_THEN => {
            // The second declared variable is U even when named E by the
            // published result signature. Only and_then calls parameter 1.
            let t = BodyType::TypeVar { name: "T".into() };
            let u = BodyType::TypeVar { name: "U".into() };
            let option = |payload| BodyType::Option(Box::new(payload));
            let (inputs, payload, hit, value, miss) = if name == OK {
                (
                    vec![BodyType::Result(Box::new(t.clone()), Box::new(u))],
                    t,
                    Pattern::Ok { payload: Box::new(Pattern::Binding { id: 1 }) },
                    E::Some { operand: slot(1) },
                    Pattern::Err { payload: Box::new(Pattern::Wildcard) },
                )
            } else {
                (
                    vec![option(t.clone()), BodyType::Callable {
                        mutable: false, input: Box::new(t), result: Box::new(option(u.clone())),
                    }],
                    u,
                    Pattern::Some { payload: Box::new(Pattern::Binding { id: 2 }) },
                    E::CallbackCall { parameter: 1, arguments: vec![var(2)] },
                    Pattern::None,
                )
            };
            let dispatch = S::Match {
                scrutinee: var(0),
                temporary: None,
                arms: vec![
                    MatchArm { pattern: hit, statements: vec![ret(value)] },
                    MatchArm { pattern: miss, statements: vec![ret(E::None { payload: payload.clone() })] },
                ],
            };
            (inputs, option(payload), vec![dispatch])
        }
        EMPTY => (
            vec![seq(Shared, BodyType::TypeVar { name: "T".into() })],
            BOOL,
            vec![ret(cmp(Equal, len(0), word(0)))],
        ),
        FIRST => (
            vec![seq(Shared, BYTE), BYTE],
            BodyType::Option(Box::new(WORD)),
            vec![
                local(2, word(0)),
                local(3, len(0)),
                S::While {
                    condition: cmp(Less, var(2), var(3)),
                    measure: measure(2, var(3)),
                    body: vec![
                        early(
                            cmp(Equal, at(0, 2), var(1)),
                            E::SomeInteger {
                                payload: Usize,
                                operand: slot(2),
                            },
                        ),
                        step(2),
                    ],
                },
                ret(E::OptionNone { payload: Usize }),
            ],
        ),
        // The successful store has prefix < capacity, so prefix + 1 fits.
        APPEND => (
            vec![seq(Exclusive, BYTE), WORD, BYTE],
            WORD,
            vec![
                local(3, len(0)),
                S::If {
                    condition: cmp(Less, var(1), var(3)),
                    then_branch: vec![store(1, var(2)), ret(plus_one(1))],
                    else_branch: vec![ret(var(1))],
                },
            ],
        ),
        EXTEND => {
            let allocation = BodyType::Owner {
                element: Box::new(BYTE),
                kind: OwnerKind::Allocation,
                borrow: OwnerBorrow::Exclusive,
            };
            let room = op(
                Subtract,
                E::Capacity { owner: slot(0) },
                E::Len { owner: slot(0) },
            );
            let push = S::Match {
                scrutinee: E::Push {
                    owner: slot(0),
                    value: slot(3),
                },
                arms: vec![
                    MatchArm {
                        pattern: Pattern::Err {
                            payload: Box::new(Pattern::Wildcard),
                        },
                        statements: vec![ret(E::Bool { value: false })],
                    },
                    MatchArm {
                        pattern: Pattern::Wildcard,
                        statements: vec![],
                    },
                ],
                temporary: None,
            };
            (
                vec![allocation, seq(Shared, BYTE)],
                BOOL,
                vec![
                    local(2, room),
                    early(cmp(Greater, len(1), var(2)), E::Bool { value: false }),
                    S::For {
                        iterator: var(1),
                        pattern: Pattern::Binding { id: 3 },
                        body: vec![push],
                    },
                    ret(E::Bool { value: true }),
                ],
            )
        }
        WRITE => {
            let elements = (0..20)
                .rev()
                .map(|n| E::FieldAccess {
                    base: slot(1),
                    field: format!("digit_{n:02}"),
                    ty: BYTE,
                })
                .collect();
            let ascii = S::Let {
                id: 3,
                ty: BodyType::Array {
                    element: Box::new(BYTE),
                    length: 20,
                },
                initializer: E::ArrayLiteral { length: 20, elements },
            };
            let leading_zero = E::LogicalAnd {
                left: Box::new(cmp(Less, var(4), word(19))),
                right: Box::new(cmp(
                    Equal,
                    at(3, 4),
                    E::Integer {
                        ty: U8,
                        value: "48".into(),
                    },
                )),
            };
            (
                vec![seq(Exclusive, BYTE), BodyType::Record(DIGIT_TYPE.into())],
                WORD,
                vec![
                    local(2, len(0)),
                    early(cmp(Less, var(2), word(20)), var(2)),
                    ascii,
                    local(4, word(0)),
                    S::While {
                        condition: leading_zero,
                        measure: measure(4, word(19)),
                        body: vec![step(4)],
                    },
                    local(5, op(Subtract, var(2), op(Subtract, word(20), var(4)))),
                    local(6, var(5)),
                    S::While {
                        condition: cmp(Less, var(4), word(20)),
                        measure: measure(4, word(20)),
                        body: vec![store(6, at(3, 4)), step(4), step(6)],
                    },
                    ret(var(5)),
                ],
            )
        }
        _ => return Err(validation("unknown stdlib traversal")),
    };
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters,
        result,
        statements,
    })
}

fn lower(package: &Package) -> Result<(BTreeMap<String, String>, native::Output)> {
    if package.tables["structures"]
        .get(DIGITS)
        .is_none_or(|row| row["type_hash"] != DIGIT_TYPE)
    {
        return Err(validation("missing DecimalDigits revision"));
    }
    let writer = format!(r#"(dst: "&mut [U8]", digits: {{"struct_impl_hash":"{DIGITS}"}}) -> Usize"#);
    let expected = BTreeMap::from([
        (OK, "<T, E>(value: Result<T,E>) -> Option<T>"),
        (AND_THEN, "<T, U>(value: Option<T>, other: Callable<T,Option<U>>) -> Option<U>"),
        (EMPTY, "<T>(value: Sequence<T>) -> Bool"),
        (FIRST, "(bytes: ByteSlice, needle: U8) -> Option<Usize>"),
        (APPEND, r#"(dst: "&mut [U8]", prefix: Usize, byte: U8) -> Usize"#),
        (
            EXTEND,
            r#"(output: "&mut Allocation<U8>", input: Sequence<U8>) -> Bool"#,
        ),
        (WRITE, writer.as_str()),
    ]);
    let version = &package.manifest.language_version;
    lower_leaves(
        "stdlib",
        package,
        ("", ""),
        expected.keys().copied(),
        |name, typed, visible| {
            if llmlang_spg::function_signature_text(typed).map_err(validation)? != expected[name]
                || !native::slice_len_is_intrinsic(version, visible)
                || name == EXTEND
                    && ["allocation::capacity", "allocation::len", "allocation::push"]
                        .iter()
                        .any(|op| !native::collection_operation_is_intrinsic(op, version, visible))
            {
                return Err(validation(format!(
                    "unexpected prototype or intrinsic resolution for {name}"
                )));
            }
            Ok(())
        },
    )
}

pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (exports, output) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    require_item(
        &file.items,
        quote!(
            type Usize = usize;
        ),
    )?;
    let mut pairs = BTreeMap::new();
    for (name, id) in exports {
        let symbol = native::source_symbol(&id);
        let old = historical(&name, &symbol, &file.items)?;
        let hashes = hashes(package, &id, &old)?;
        if pairs.insert(id, hashes).is_some() {
            return Err(validation("duplicate stdlib traversal"));
        }
    }
    Ok(pairs)
}

#[test]
fn shipped_traversals_agree_and_require_the_snapshot() -> Result<()> {
    let mut package = Server::load_snapshot(&Path::new(PACKAGES).join("stdlib"))?
        .0
        .package();
    let pairs = compare(&package)?;
    assert_eq!(pairs.len(), 7);
    for (id, (historical, projected)) in &pairs {
        assert_eq!(historical, projected, "{id}");
    }
    package
        .tables
        .get_mut("functions")
        .unwrap()
        .remove(pairs.first_key_value().unwrap().0);
    assert!(compare(&package).is_err());
    Ok(())
}

#[test]
fn changed_runtime_record_or_traversal_is_rejected() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(PACKAGES).join("stdlib"))?
        .0
        .package();
    let (exports, output) = lower(&package)?;
    for (name, from, to) in [
        (OK, "use super :: * ;", "use super :: * ; type Result<T,E> = core::result::Result<E,T>;"),
        (OK, "use super :: * ;", "use super :: * ; use core::result::Result::{Err as Ok, Ok as Err};"),
        (OK, "Result < T , E >", "Result < E , T >"),
        (OK, "Ok (item)", "Err (item)"),
        (OK, "Err (_) => None", "Err (_) => Some (item)"),
        (AND_THEN, "FnOnce (T)", "FnMut (T)"),
        (AND_THEN, "other (item)", "other (value)"),
        (AND_THEN, "None => None", "None => other (item)"),
        (EMPTY, "== 0", "!= 0"),
        (EMPTY, "len (& (value)", "other (& (value)"),
        (FIRST, "index < length", "index <= length"),
        (FIRST, "bytes [index]", "bytes [0]"),
        (FIRST, "index + 1", "index + 2"),
        (FIRST, "Some (index)", "Some (length)"),
        (APPEND, "prefix < capacity", "prefix <= capacity"),
        (APPEND, "dst [prefix] = byte", "dst [0] = byte"),
        (
            EXTEND,
            "llmlang_allocation_capacity (output)",
            "llmlang_allocation_len (output)",
        ),
        (
            EXTEND,
            "initialized.len() == owner.capacity",
            "initialized.len() > owner.capacity",
        ),
        (EXTEND, "Err (_)", "Ok (_)"),
        (
            EXTEND,
            "llmlang_allocation_len, llmlang_allocation_pop",
            "llmlang_allocation_pop",
        ),
        (WRITE, "pub digit_19 : u8", "pub digit_19 : u16"),
        (WRITE, "digits . digit_19", "digits . digit_18"),
        (WRITE, "first < 19", "first < 20"),
        (WRITE, "dst [end]", "dst [first]"),
    ] {
        let changed = output.source.replace(from, to);
        assert!(changed != output.source, "missing mutation site {from}");
        let file = syn::parse_file(&changed).map_err(validation)?;
        let symbol = native::source_symbol(&exports[name]);
        assert!(historical(name, &symbol, &file.items).is_err(), "{from}");
    }
    Ok(())
}
