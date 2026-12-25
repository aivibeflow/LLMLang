//! Reversible source for a single direct unsafe package tail.
use super::{NamedFunctionText, TEXT_VERSION};
use crate::{canonical_ast::{foreign_tail::{candidate, Tail}, PackageCall}, invalid, FunctionSignature, Result};
use quote::ToTokens;
use syn::{Block, Expr, Stmt};

fn parse(source: &str) -> Result<(String, String, Vec<String>)> {
    let reject = || invalid("expected return unsafe { package::function(parameters) };");
    let block: Block = syn::parse_str(source).map_err(|_| reject())?;
    let [Stmt::Expr(Expr::Return(ret), Some(_))] = block.stmts.as_slice() else { return Err(reject()) };
    let Some(Expr::Unsafe(inner)) = ret.expr.as_deref() else { return Err(reject()) };
    let [Stmt::Expr(Expr::Call(call), None)] = inner.block.stmts.as_slice() else { return Err(reject()) };
    let Expr::Path(path) = call.func.as_ref() else { return Err(reject()) };
    let names = path.path.segments.iter().map(|p| p.ident.to_string()).collect::<Vec<_>>();
    if names.len() < 2 { return Err(reject()); }
    let args = call.args.iter().map(|arg| {
        let Expr::Path(path) = arg else { return Err(reject()) };
        path.path.get_ident().map(ToString::to_string).ok_or_else(reject)
    }).collect::<Result<Vec<_>>>()?;
    let text = format!("{{ return unsafe {{ {}({}) }}; }}", names.join("::"), args.join(", "));
    // Reject attributes, qualified projections, generics and extra syntax.
    let rebuilt: Block = syn::parse_str(&text).map_err(|_| reject())?;
    if rebuilt.to_token_stream().to_string() != block.to_token_stream().to_string() {
        return Err(reject());
    }
    Ok((text, names.join("."), args))
}

pub fn qualified_name(source: &str) -> Result<String> {
    Ok(parse(source)?.1)
}

impl NamedFunctionText {
    pub fn from_foreign_tail(source: &str, caller: &FunctionSignature, reference: PackageCall) -> Result<(Self, Tail)> {
        let (text, name, args) = parse(source)?;
        if name != reference.qualified_interface || !candidate(caller) {
            return Err(invalid("foreign call differs from the retained requirement"));
        }
        let params = caller.typed["parameters"].as_array().ok_or_else(|| invalid("missing foreign tail parameters"))?;
        let tail = Tail {
            reference: reference.clone(),
            parameters: params.iter().map(|p| p["type"].clone()).collect(),
            result: caller.typed["result"].clone(),
            arguments: args.iter().map(|arg| params.iter().position(|p| p["name"] == arg.as_str())
                .ok_or_else(|| invalid("foreign operand must name a caller parameter"))).collect::<Result<_>>()?,
        };
        Ok((Self {
            version: TEXT_VERSION, text, primitive_reference: None, adapter_reference: None, vector_clone_trap: None,
            scalar_signature: Some(crate::function_signature_text(&caller.typed)?),
            package_references: vec![reference], scalar_references: vec![], record_field_type: None,
            record_constructor_type_hash: None,
        }, tail))
    }

    pub(super) fn foreign_tail_body(&self) -> Result<Option<serde_json::Value>> {
        let [reference] = self.package_references.as_slice() else { return Ok(None) };
        let Some(text) = self.scalar_signature.as_deref().filter(|s| s.starts_with("unsafe ")) else { return Ok(None) };
        if !self.text.starts_with("{ return unsafe {") { return Ok(None); }
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let caller = crate::parse_function_signature(&manifest, text)?;
        if !candidate(&caller) { return Ok(None); }
        let (named, tail) = Self::from_foreign_tail(&self.text, &caller, reference.clone())?;
        if *self != named { return Err(invalid("noncanonical named foreign tail")); }
        Ok(Some(tail.body()?))
    }
}
