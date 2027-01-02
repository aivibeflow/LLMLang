//! Exact multi-exit forms for complete owners. No collection has an
//! owner-valued element. Only match payloads and cursor captures do.
use super::*;
use crate::canonical_ast::{utf8_transfer::owner_type, AuthoredMatchArm, AuthoredPattern as P};
use syn::Expr;

pub(super) fn context(signature: &str) -> Option<Context> {
    let (parameters, result) = signature.strip_prefix('(')?.split_once(") -> ")?;
    let (names, types): (Vec<_>, Vec<_>) = parameters
        .split(", ")
        .map(|param| param.split_once(": "))
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .unzip();
    let id = |index: usize| syn::parse_str(names.get(index)?).ok();
    match (types.as_slice(), result) {
        (["Allocation<U8>", "Allocation<U8>", "Bool"], "Iterator<U8>") => {
            Some(Context::Choose([id(0)?, id(1)?, id(2)?]))
        }
        (["Allocation<U8>", "USize", "U8", "Bool"], r#"{"result":["Allocation<U8>","U8"]}"#) => {
            Some(Context::Transfer([id(0)?, id(1)?, id(2)?, id(3)?]))
        }
        _ => None,
    }
}

fn local(stmt: &Stmt) -> Option<&Ident> {
    let Stmt::Local(local) = stmt else {
        return None;
    };
    let Pat::Type(ty) = &local.pat else {
        return None;
    };
    binding(&ty.pat)
}

fn binding(pat: &Pat) -> Option<&Ident> {
    let Pat::Ident(id) = pat else { return None };
    Some(&id.ident)
}

fn payload(branch: &syn::ExprMatch, index: usize) -> Option<&Ident> {
    let Pat::TupleStruct(tuple) = &branch.arms.get(index)?.pat else {
        return None;
    };
    binding(tuple.elems.first()?)
}

fn exact(block: &Block, expected: Block, names: &[&Ident]) -> Result<()> {
    if names.iter().enumerate().any(|(i, id)| {
        names[..i].contains(id)
            || id.to_string().starts_with("r#")
            || matches!(id.to_string().as_str(), "Some" | "None" | "Ok" | "Err")
    }) || block.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(invalid(
            "expected exact single transfers of distinct owned bindings",
        ));
    }
    Ok(())
}

fn name(id: &Ident) -> Box<E> {
    Box::new(E::Name(id.to_string()))
}
fn bind(id: &Ident, ty: BodyType, initializer: E) -> S {
    S::Let {
        name: id.to_string(),
        ty,
        initializer,
    }
}

pub(super) fn choose(
    block: &Block,
    [left, right, take_left]: &[Ident; 3],
) -> Result<(ScalarBody, Operation)> {
    let reject = || invalid("expected two owned cursors and a conditional move");
    let [first, state, last, _, _] = block.stmts.as_slice() else {
        return Err(reject());
    };
    let first = local(first).ok_or_else(reject)?;
    let state = local(state).ok_or_else(reject)?;
    let last = local(last).ok_or_else(reject)?;
    exact(
        block,
        parse_quote!({
            let #first: Iterator<U8> = iterator::into_iter(#left);
            let mut #state: Allocation<U8> = #right;
            let #last: Iterator<U8> = iterator::from_fn(move || -> Option<U8> {
                allocation::pop(&mut #state)
            });
            if #take_left { return #first; }
            #last
        }),
        &[left, right, take_left, first, state, last],
    )?;
    let byte = Box::new(BodyType::Scalar(ScalarType::U8));
    let iter = BodyType::Iterator {
        element: byte.clone(),
        role: None,
    };
    let body = ScalarBody::normalize(
        &[
            (left.to_string(), owner_type()),
            (right.to_string(), owner_type()),
            (take_left.to_string(), BodyType::Scalar(ScalarType::Bool)),
        ],
        iter.clone(),
        &[
            bind(
                first,
                iter.clone(),
                E::IntoIter {
                    operand: name(left),
                },
            ),
            bind(state, owner_type(), *name(right)),
            bind(last, iter, reverse(state, BodyType::Option(byte))),
            S::If {
                condition: *name(take_left),
                then_branch: vec![S::Return(*name(first))],
                else_branch: vec![],
            },
            S::Return(*name(last)),
        ],
    )?;
    Ok((body, Operation::Choose))
}

pub(super) fn transfer(
    block: &Block,
    [source, capacity, failure, cancel]: &[Ident; 4],
) -> Result<(ScalarBody, Operation)> {
    let reject = || invalid("expected a fallible transfer of the last initialized byte");
    let [state, pending, _, Stmt::Expr(Expr::Match(reserve), None)] = block.stmts.as_slice() else {
        return Err(reject());
    };
    let state = local(state).ok_or_else(reject)?;
    let pending = local(pending).ok_or_else(reject)?;
    let output = payload(reserve, 0).ok_or_else(reject)?;
    let Expr::Match(pop) = reserve.arms[0].body.as_ref() else {
        return Err(reject());
    };
    let item = payload(pop, 0).ok_or_else(reject)?;
    let Expr::Match(push) = pop.arms[0].body.as_ref() else {
        return Err(reject());
    };
    let rejected = payload(push, 1).ok_or_else(reject)?;
    exact(
        block,
        parse_quote!({
            let mut #state: Allocation<U8> = #source;
            let #pending: Option<Allocation<U8>> = allocation::try_values(#capacity);
            if #cancel { return Err(#failure); }
            match #pending {
                Some(mut #output) => match allocation::pop(&mut #state) {
                    Some(#item) => match allocation::push(&mut #output, #item) {
                        Ok(_) => Ok(#output), Err(#rejected) => Err(#rejected)
                    }, None => Err(#failure)
                }, None => Err(#failure)
            }
        }),
        &[
            source, capacity, failure, cancel, state, pending, output, item, rejected,
        ],
    )?;
    let arm = |pattern, stmt| AuthoredMatchArm {
        pattern,
        guard: None,
        statements: vec![stmt],
    };
    let binding = |id: &Ident| Box::new(P::Binding(id.to_string()));
    let err = |id: &Ident| S::Return(E::Err { operand: name(id) });
    let push = S::Match {
        scrutinee: E::Push {
            owner: name(output),
            value: name(item),
        },
        arms: vec![
            arm(
                P::Ok(Box::new(P::Wildcard)),
                S::Return(E::Ok {
                    operand: name(output),
                }),
            ),
            arm(P::Err(binding(rejected)), err(rejected)),
        ],
    };
    let pop = S::Match {
        scrutinee: E::Pop { owner: name(state) },
        arms: vec![
            arm(P::Some(binding(item)), push),
            arm(P::None, err(failure)),
        ],
    };
    let byte = BodyType::Scalar(ScalarType::U8);
    let body = ScalarBody::normalize(
        &[
            (source.to_string(), owner_type()),
            (capacity.to_string(), BodyType::Scalar(ScalarType::Usize)),
            (failure.to_string(), byte.clone()),
            (cancel.to_string(), BodyType::Scalar(ScalarType::Bool)),
        ],
        BodyType::Result(Box::new(owner_type()), Box::new(byte)),
        &[
            bind(state, owner_type(), *name(source)),
            bind(
                pending,
                BodyType::Option(Box::new(owner_type())),
                E::TryValues {
                    capacity: name(capacity),
                },
            ),
            S::If {
                condition: *name(cancel),
                then_branch: vec![err(failure)],
                else_branch: vec![],
            },
            S::Match {
                scrutinee: *name(pending),
                arms: vec![
                    arm(P::Some(binding(output)), pop),
                    arm(P::None, err(failure)),
                ],
            },
        ],
    )?;
    Ok((body, Operation::Transfer))
}
