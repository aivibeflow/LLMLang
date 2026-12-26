//! Replay the checked local byte-copy body with its original owner and loop names.
use super::compound;
use crate::canonical_ast::{
    AuthoredExpression as E, AuthoredPattern, AuthoredStatement as S, BodyType,
    BorrowRole, OwnerBorrow, OwnerKind, ScalarBody, ScalarType,
};
use crate::{invalid, Result};
use serde_json::Value;
use syn::{Block, Expr, Ident, Pat, Stmt};

pub fn input(typed: &Value) -> Option<&str> {
    let [parameter] = typed["parameters"].as_array()?.as_slice() else { return None };
    (parameter["type"] == "ByteSlice" && typed["result"] == "ByteVec"
        && typed.get("type_parameters").is_none() && typed.get("callable_kind").is_none()
        && typed.get("safety").is_none()).then_some(parameter["name"].as_str()?)
}

pub(super) struct ByteCopy<'a> {
    input: &'a Ident,
    owner: &'a Ident,
    byte: &'a Ident,
}

impl<'a> ByteCopy<'a> {
    /// Format an admitted copy using its signature and authored local names.
    /// Authoring must compare the reconstructed body with the checked AST.
    pub(super) fn render_checked(block: &Block, signature: &Value) -> Result<Option<String>> {
        let Some(input) = input(signature) else { return Ok(None) };
        let input: Ident = syn::parse_str(input).map_err(|error| invalid(error.to_string()))?;
        let [Stmt::Local(storage), Stmt::Expr(Expr::ForLoop(loop_), None), _] = block.stmts.as_slice()
        else { return Ok(None) };
        let owner = match &storage.pat {
            Pat::Type(typed) => typed.pat.as_ref(),
            pattern => pattern,
        };
        let (Pat::Ident(owner), Pat::Ident(byte)) = (owner, loop_.pat.as_ref())
        else { return Ok(None) };
        let (owner, byte) = (&owner.ident, &byte.ident);
        let canonical: Block = syn::parse_quote!({
            let mut #owner: Allocation<U8> = allocation::values(slice::len(#input));
            for #byte in #input {
                allocation::push(&mut #owner, *#byte);
            }
            return allocation::into_values(#owner);
        });
        if ByteCopy::parse(&canonical).is_err() {
            return Ok(None);
        }
        Ok(Some(compound::render(&canonical)?))
    }

    pub(super) fn parse(block: &'a Block) -> Result<Self> {
        let unsupported = || invalid("expected the named local ByteVec copy");
        let [Stmt::Local(storage), Stmt::Expr(Expr::ForLoop(loop_), None), tail] = block.stmts.as_slice()
        else { return Err(unsupported()) };
        let pat = match &storage.pat { Pat::Type(typed) => typed.pat.as_ref(), pat => pat };
        let (Pat::Ident(owner), Pat::Ident(byte), Expr::Path(input)) =
            (pat, loop_.pat.as_ref(), loop_.expr.as_ref())
        else { return Err(unsupported()) };
        let (owner, byte, input) = (&owner.ident, &byte.ident, input.path.get_ident().ok_or_else(unsupported)?);
        if owner == input || owner == byte || byte == input
            || [owner, byte, input].into_iter().any(|name| name.to_string().starts_with("r#"))
        {
            return Err(unsupported());
        }
        let annotation: proc_macro2::TokenStream = if matches!(storage.pat, Pat::Type(_)) {
            syn::parse_quote!(: Allocation<U8>)
        } else {
            proc_macro2::TokenStream::new()
        };
        let [Stmt::Expr(Expr::Call(push), Some(_))] = loop_.body.stmts.as_slice() else {
            return Err(unsupported());
        };
        let operand = push.args.iter().nth(1).ok_or_else(unsupported)?;
        if super::owned::plain_name(operand) != Some(byte)
            && !matches!(operand, Expr::Unary(unary)
                if matches!(unary.op, syn::UnOp::Deref(_)) && super::owned::plain_name(&unary.expr) == Some(byte))
        {
            return Err(unsupported());
        }
        let mut expected: Block = syn::parse_quote!({
            let mut #owner #annotation = allocation::values(slice::len(#input));
            for #byte in #input { allocation::push(&mut #owner, #operand); }
        });
        let result = syn::parse_quote!(allocation::into_values(#owner));
        expected.stmts.push(match tail {
            Stmt::Expr(Expr::Return(_), Some(_)) => syn::parse_quote!(return #result;),
            _ => Stmt::Expr(result, None),
        });
        if compound::render(block)? != compound::render(&expected)? {
            return Err(unsupported());
        }
        Ok(Self { input, owner, byte })
    }

    pub(super) fn check(&self, signature: &Value) -> Result<()> {
        if input(signature).is_some_and(|name| self.input == name) {
            Ok(())
        } else {
            Err(invalid("named ByteVec copy disagrees with its exact shared signature"))
        }
    }

    pub(super) fn body(&self) -> Result<ScalarBody> {
        let byte = || Box::new(BodyType::Scalar(ScalarType::U8));
        let owner = |kind| BodyType::Owner { element: byte(), kind, borrow: OwnerBorrow::Owned };
        let input = || E::Name(self.input.to_string());
        let storage = || Box::new(E::Name(self.owner.to_string()));
        ScalarBody::normalize(
            &[(self.input.to_string(), BodyType::Sequence { element: byte(), role: BorrowRole::Shared })],
            owner(OwnerKind::Vector),
            &[
                S::Let {
                    name: self.owner.to_string(), ty: owner(OwnerKind::Allocation),
                    initializer: E::Values { capacity: Box::new(E::SliceLen { operand: Box::new(input()) }) },
                },
                S::For {
                    iterator: input(), pattern: AuthoredPattern::Binding(self.byte.to_string()),
                    body: vec![S::Discard(E::Push {
                        owner: storage(), value: Box::new(E::Name(self.byte.to_string())),
                    })],
                },
                S::Return(E::IntoValues { owner: storage() }),
            ],
        )
    }
}
