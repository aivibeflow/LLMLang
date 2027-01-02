//! Named bootstrap projection for cloning one of two static byte views.
use crate::{
    canonical_ast::{
        BodyType, BorrowRole, Expression, OwnerBorrow, OwnerKind, PackageCall,
        PackageCallSignature, ScalarBody, ScalarType, Statement, TEMPORARY_ID_BASE,
    },
    invalid, Result,
};

/// Resolve a shared literal selection feeding a qualified unary operation.
/// Evaluate the condition before introducing the local, including shadowing.
pub(super) fn operands(tokens: &proc_macro2::TokenStream)
    -> Option<(std::collections::BTreeMap<String, String>, proc_macro2::TokenStream)>
{
    use quote::ToTokens;
    use syn::{Expr, Pat, Stmt};
    // Avoid parsing large unrelated blocks on every replay.
    let proc_macro2::TokenTree::Group(group) = tokens.clone().into_iter().next()? else { return None };
    let mut head = group.stream().into_iter();
    if !matches!(head.next(), Some(proc_macro2::TokenTree::Ident(id)) if id == "let")
        || !matches!(head.nth(2), Some(proc_macro2::TokenTree::Ident(id)) if id == "if")
    {
        return None;
    }
    let mut block = syn::parse2::<syn::Block>(tokens.clone()).ok()?;
    let [Stmt::Local(local), Stmt::Expr(Expr::Call(call), None)] = block.stmts.as_mut_slice()
        else { return None };
    let Pat::Ident(binding) = &local.pat else { return None };
    let init = local.init.as_mut()?;
    let Expr::If(branch) = init.expr.as_mut() else { return None };
    let Expr::Path(condition) = branch.cond.as_ref() else { return None };
    let Expr::Path(callee) = call.func.as_ref() else { return None };
    let Expr::Path(argument) = call.args.first()? else { return None };
    if !local.attrs.is_empty() || !binding.attrs.is_empty() || binding.mutability.is_some()
        || binding.by_ref.is_some() || binding.subpat.is_some() || init.diverge.is_some()
        || !call.attrs.is_empty() || call.args.len() != 1 || call.args.trailing_punct()
        || !condition.attrs.is_empty() || condition.qself.is_some()
        || !argument.attrs.is_empty() || argument.qself.is_some()
        || !argument.path.is_ident(&binding.ident)
    {
        return None;
    }
    let name = condition.path.get_ident()?.to_string();
    let target = super::compound::plain_qualified_call(callee)?.replace(".", "::");
    let (yes, no) = super::scalar_choice(branch)?;
    let view = |expr: &Expr| {
        let mut values = super::source_rewrite::table(expr.to_token_stream()).ok()?;
        (values.len() == 1).then(|| values.remove(0))
    };
    let values = [view(yes)?, view(no)?];
    let mut names = std::collections::BTreeMap::from([
        ("__condition".into(), name),
        ("__selected".into(), binding.ident.to_string()),
        ("__vector_clone_path".into(), target),
    ]);
    // Normalize only the two literal spellings, retaining both branch order
    // and the exact source path. The provider is checked by the caller.
    let Expr::Block(other) = branch.else_branch.as_mut()?.1.as_mut() else { return None };
    for ((arm, bytes), key) in [&mut branch.then_branch, &mut other.block].into_iter()
        .zip(values).zip(["__true_bytes", "__false_bytes"])
    {
        let [Stmt::Expr(Expr::Reference(reference), None)] = arm.stmts.as_mut_slice()
            else { return None };
        let Expr::Index(index) = reference.expr.as_mut() else { return None };
        let Expr::Lit(literal) = index.expr.as_mut() else { return None };
        let normalized = proc_macro2::Literal::byte_string(&bytes);
        names.insert(key.into(), normalized.to_string());
        literal.lit = syn::Lit::ByteStr(syn::LitByteStr::new(&bytes, normalized.span()));
    }
    Some((names, block.into_token_stream()))
}

pub(super) fn project(clone: &PackageCall, [when_true, when_false]: [Vec<u8>; 2]) -> Result<ScalarBody> {
    if crate::canonical_ast::ByteVectorOperation::resolve(clone).ok() != Some(crate::canonical_ast::ByteVectorOperation::Clone) {
        return Err(invalid("literal choice requires the exact vector clone requirement"));
    }
    let byte = Box::new(BodyType::Scalar(ScalarType::U8));
    let shared = BodyType::Sequence { element: byte.clone(), role: BorrowRole::Shared };
    let branch = |bytes: Vec<u8>| vec![Statement::TempLet {
        id: TEMPORARY_ID_BASE,
        ty: shared.clone(),
        initializer: Expression::ByteString { length: bytes.len() as u64, bytes },
    }];
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![BodyType::Scalar(ScalarType::Bool)],
        result: BodyType::Owner { element: byte, kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned },
        statements: vec![
            Statement::If {
                condition: Expression::Binding { id: 0 },
                then_branch: branch(when_true),
                else_branch: branch(when_false),
            },
            Statement::Let {
                id: 1,
                ty: shared,
                initializer: Expression::Binding { id: TEMPORARY_ID_BASE },
            },
            Statement::Return {
                value: Expression::PackageCall {
                    reference: clone.clone(),
                    signature: PackageCallSignature::byte_vector(clone)?,
                    arguments: vec![Expression::Binding { id: 1 }],
                },
            },
        ],
    })
}
