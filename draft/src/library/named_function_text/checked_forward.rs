//! Version-one text for checked scalar and pointer forwarding. The closure
//! parameter lives only in the authored syntax. The callee identities and
//! the exact package requirement come from the admitted call, never lookup.
use super::{NamedFunctionText, TEXT_VERSION};
use crate::canonical_ast::{DirectCall, PackageCall};
use crate::checked_callback::{self as checked, Application, Target};
use crate::{invalid, FunctionSignature, Result};
use quote::ToTokens;
use serde_json::Value;
use syn::visit_mut::VisitMut;
use syn::{Block, Expr, ExprCall, Pat, Stmt};

struct NormalizeCalls;

impl VisitMut for NormalizeCalls {
    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        while let Expr::Paren(group) = expr {
            if !group.attrs.is_empty() {
                return;
            }
            *expr = std::mem::replace(&mut *group.expr, Expr::PLACEHOLDER);
        }
        syn::visit_mut::visit_expr_mut(self, expr);
    }

    fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
        call.args.pop_punct();
        syn::visit_mut::visit_expr_call_mut(self, call);
    }
}

fn expression(block: &Block) -> Result<&Expr> {
    match block.stmts.as_slice() {
        [Stmt::Expr(Expr::Return(ret), Some(_))] if ret.attrs.is_empty() =>
            ret.expr.as_deref().ok_or_else(|| invalid("missing checked forwarding value")),
        [Stmt::Expr(expr, None)] => Ok(expr),
        _ => Err(invalid("expected a single checked forwarding expression")),
    }
}

fn call(pin: &DirectCall, operand: &str) -> String {
    format!(r#"call("{}", "{}", {operand})"#, pin.impl_hash, pin.required_contract_hash)
}

fn project(source: &str, signature: &FunctionSignature, packages: &[PackageCall]) -> Result<(NamedFunctionText, Value)> {
    let block = NamedFunctionText::checked_forward_syntax(source).map_err(|e| invalid(format!("invalid checked call: {e}")))?;
    let typed = &signature.typed;
    let name = |i: usize| typed["parameters"][i]["name"].as_str()
        .ok_or_else(|| invalid("missing checked forwarding parameter"));
    let input = name(0)?;
    let expr = expression(&block)?;
    let (expr, scoped) = match expr {
        Expr::Unsafe(scope) => (expression(&scope.block)?, true),
        _ => (expr, false),
    };
    let forwarding = checked::identity_shape(typed);
    let identity = forwarding && !scoped && typed["parameters"].as_array().map(Vec::len) == Some(1);
    if !identity && scoped != forwarding {
        return Err(invalid("checked call scope disagrees with signature"));
    }
    let (rendered, body) = if identity {
        if !packages.is_empty() { return Err(invalid("unexpected identity reference")); }
        crate::checked_record_transform::project(typed,expr)?.unwrap_or_else(||
            (input.to_owned(), checked::identity_body(checked::record_operand(typed).is_some(), false)))
    } else if checked::requirement(&typed["parameters"][1]["type"])?.is_some() {
        if !packages.is_empty() { return Err(invalid("unexpected consumer package reference")); }
        (format!("{}({input})",name(1)?), checked::consumer_body(typed)?)
    } else {
        let Expr::Call(outer) = expr else { return Err(invalid("expected checked call")); };
        let Some(Expr::Closure(closure)) = outer.args.get(3) else {
            return Err(invalid("missing checked forwarding closure"));
        };
        let Some(Pat::Ident(parameter)) = closure.inputs.first() else {
            return Err(invalid("missing forwarding parameter"));
        };
        let variable = parameter.ident.to_string();
        let Expr::Call(inner) = closure.body.as_ref() else { return Err(invalid("missing forwarded call")); };
        let consumer = DirectCall::from_literal_args(outer)?;
        let (target, forwarded) = match packages {
            [] => {
                let pin = DirectCall::from_literal_args(inner)?;
                let text = call(&pin, &variable);
                (Target::DirectCall(pin), text)
            }
            [pin] => {
                pin.validate()?;
                let path = pin.qualified_interface.replace('.', "::");
                (Target::PackageCall(pin.clone()), format!("{path}({variable})"))
            }
            _ => return Err(invalid("unexpected forwarding references")),
        };
        let text = call(&consumer, &format!("{input}, |{variable}| {forwarded}"));
        (text, Application { consumer, target }.canonical_body()?)
    };
    // Compare the actual syntax, including every argument and path, before
    // emitting it. The stored text still has to be canonical on replay.
    let canonical: Expr = syn::parse_str(&rendered).map_err(|e| invalid(format!("invalid forwarding expression: {e}")))?;
    if expr.to_token_stream().to_string() != canonical.to_token_stream().to_string() {
        return Err(invalid("unexpected checked forwarding operands"));
    }
    let text = if identity {
        format!("{{ return {rendered}; }}")
    } else if scoped {
        format!("{{ unsafe {{ {rendered} }} }}")
    } else {
        format!("{{ {rendered} }}")
    };
    Ok((NamedFunctionText {
        version:TEXT_VERSION, text, primitive_reference:None, adapter_reference:None,
        vector_clone_trap:None, package_references:packages.to_vec(),
        scalar_signature:Some(crate::function_signature_text(typed)?), scalar_references:vec![],
        record_field_type:None, record_constructor_type_hash:None,
    },body))
}

impl NamedFunctionText {
    /// Source admission and named replay share the closed forwarding grammar.
    /// Remove only plain expression grouping and trailing call commas.
    pub fn checked_forward_syntax(source: &str) -> syn::Result<Block> {
        let mut block = syn::parse_str(source)?;
        NormalizeCalls.visit_block_mut(&mut block);
        Ok(block)
    }

    /// Called after source admission. Preserve the original bound name and
    /// check the projection against the independently resolved semantic body.
    pub fn from_checked_forward(source: &str, signature: &FunctionSignature, body: &Value) -> Result<Self> {
        let packages = match Application::from_body(body)?.map(|app| app.target) {
            Some(Target::PackageCall(pin)) => vec![pin],
            _ => vec![],
        };
        let (named, replay) = project(source, signature, &packages)?;
        if replay != *body { return Err(invalid("checked forwarding changes the admitted call")); }
        Ok(named)
    }

    pub(super) fn checked_forward(&self) -> bool {
        self.scalar_signature.as_deref().is_some_and(|s| s.contains("\"callable\":{"))
            || (self.scalar_signature.as_deref().is_some_and(|s| s.starts_with("unsafe ("))
                && self.text.strip_prefix("{ return ").and_then(|t| t.strip_suffix("; }"))
                    .is_some_and(|name| syn::parse_str::<syn::Ident>(name).is_ok() || name.starts_with("Record_") && name.contains(" { "))
                && self.signature_for_forwarding().is_ok_and(|s| checked::identity_shape(&s.typed)))
            || ((self.text.starts_with("{ call(\"") || self.text.starts_with("{ unsafe { call(\""))
                && self.text.contains(", |"))
    }

    fn signature_for_forwarding(&self) -> Result<FunctionSignature> {
        let manifest = crate::Manifest {
            language_version:crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest:crate::language_component_registry_digest(),
            dependencies:Default::default(),
        };
        crate::parse_function_signature(&manifest, self.scalar_signature.as_deref()
            .ok_or_else(|| invalid("missing checked call signature"))?)
    }

    pub(super) fn checked_forward_body(&self, contract: &str) -> Result<Value> {
        let signature = self.signature_for_forwarding()?;
        let (expected, body) = project(&self.text, &signature, &self.package_references)?;
        if !crate::checked_record_transform::covers(&body) && checked::identity_shape(&signature.typed)
            && contract != crate::canonical_ast::bootstrap_stdio_forward::stdio_contract()
        {
            return Err(invalid("identity forwarding requires the empty contract"));
        }
        if *self != expected { return Err(invalid("noncanonical checked forwarding text or references")); }
        Ok(body)
    }
}
