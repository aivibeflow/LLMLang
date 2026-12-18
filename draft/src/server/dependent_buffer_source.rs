//! Call-site checks for direct forwarding of dependent byte-buffer loans.

use super::{changes::pinned_package_requirement, validation, Package, Result};
use llmlang_spg::{
    check_forwarded_byte_buffers, resolve_function_signature,
    unified_imports::{from_rows, resolve_qualified_interface, slot_prefixes_interface, ImportType},
    DependentByteBuffer, FunctionSignature,
};
use serde_json::Value;
use syn::{Block, Expr, Stmt};

/// Check a returning call or both branches of a returning Boolean choice.
/// This subset has no local bindings, assignments, or other uses that could
/// change the identity of the incoming buffer or its extent. Passing this
/// check supplies operand correspondence only. Publication requires proof
/// of the extent and the callee's outcome and memory effects.
pub(super) fn check_forwarding(package: &Package, signature: &FunctionSignature, source: &str) -> Result<()> {
    if signature.typed.get("safety").is_some()
        || signature.typed.get("callable_kind").is_some()
        || signature.typed.get("type_parameters").is_some()
    {
        return Err(validation("dependent forwarding requires a synchronous, safe, monomorphic signature"));
    }
    let caller = signature.dependent_byte_buffers().map_err(validation)?;
    let block: Block = syn::parse_str(source).map_err(validation)?;
    Forwarding {
        package,
        parameters: signature.typed["parameters"].as_array()
            .ok_or_else(|| validation("missing caller parameter list"))?,
        result: &signature.typed["result"],
        caller: &caller,
    }.check_expression(tail(&block)?)
}

fn tail(block: &Block) -> Result<&Expr> {
    match block.stmts.as_slice() {
        [Stmt::Expr(expression, None)] => Ok(expression),
        _ => Err(validation("dependent forwarding requires one tail expression per block")),
    }
}

struct Forwarding<'a> {
    package: &'a Package,
    parameters: &'a [Value],
    result: &'a Value,
    caller: &'a [DependentByteBuffer],
}

impl Forwarding<'_> {
    fn parameter(&self, expression: &Expr) -> Option<usize> {
        let Expr::Path(path) = expression else { return None };
        if !path.attrs.is_empty() || path.qself.is_some() {
            return None;
        }
        let name = path.path.get_ident()?.to_string();
        self.parameters.iter().position(|parameter| parameter["name"].as_str() == Some(name.as_str()))
    }

    fn check_expression(&self, expression: &Expr) -> Result<()> {
        match expression {
            Expr::Call(call) if call.attrs.is_empty() => self.check_call(call),
            Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() =>
                self.check_expression(tail(&block.block)?),
            Expr::If(branch) if branch.attrs.is_empty() => {
                let boolean = matches!(branch.cond.as_ref(), Expr::Lit(literal)
                    if literal.attrs.is_empty() && matches!(literal.lit, syn::Lit::Bool(_)))
                    || self.parameter(&branch.cond).is_some_and(|slot| self.parameters[slot]["type"] == "Bool");
                if !boolean {
                    return Err(validation("dependent forwarding requires a Boolean literal or parameter condition"));
                }
                let Some((_, otherwise)) = &branch.else_branch else {
                    return Err(validation("dependent forwarding requires a returning else branch"));
                };
                self.check_expression(tail(&branch.then_branch)?)?;
                self.check_expression(otherwise)
            }
            _ => Err(validation("unsupported dependent byte-buffer forwarding expression")),
        }
    }

    fn check_call(&self, call: &syn::ExprCall) -> Result<()> {
        let Expr::Path(function) = call.func.as_ref() else {
            return Err(validation("dependent forwarding requires a qualified package call"));
        };
        if !function.attrs.is_empty() || function.qself.is_some() || function.path.leading_colon.is_some()
            || function.path.segments.len() < 2
            || function.path.segments.iter().any(|segment| !segment.arguments.is_empty())
        {
            return Err(validation("dependent forwarding requires a qualified package call"));
        }
        let name = function.path.segments.iter().map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>().join("::");
        let callee = self.resolve(&name)?;
        let loans = callee.dependent_byte_buffers().map_err(validation)?;
        let parameters = callee.typed["parameters"].as_array()
            .ok_or_else(|| validation("missing callee parameter list"))?;
        if loans.is_empty() || &callee.typed["result"] != self.result
            || callee.typed.get("safety").is_some()
            || callee.typed.get("callable_kind").is_some()
            || callee.typed.get("type_parameters").is_some()
            || call.args.len() != parameters.len()
        {
            return Err(validation("incompatible dependent byte-buffer call prototype"));
        }
        let slots: Vec<_> = call.args.iter().map(|argument| self.parameter(argument)).collect();
        check_forwarded_byte_buffers(self.caller, &loans, &slots).map_err(validation)?;
        for (slot, (parameter, argument)) in parameters.iter().zip(slots).enumerate() {
            if loans.iter().any(|loan| loan.parameter == slot) {
                continue;
            }
            if !argument.is_some_and(|actual| self.parameters[actual]["type"] == parameter["type"]) {
                return Err(validation("dependent forwarding requires matching direct argument types"));
            }
        }
        Ok(())
    }

    fn resolve(&self, authored: &str) -> Result<FunctionSignature> {
        let imports = from_rows(&self.package.tables["imports"], false).map_err(validation)?;
        let mut candidates = Vec::new();
        for import in imports.iter().filter(|import| import.kind == ImportType::NativePackage) {
            for interface in self.package.tables["interfaces"].values() {
                let name = interface["name"].as_str().ok_or_else(|| validation("missing interface name"))?;
                if slot_prefixes_interface(&import.library, name).map_err(validation)? {
                    candidates.push((import.library.clone(), name.into()));
                }
            }
        }
        let (slot, name) = resolve_qualified_interface(authored, &imports, &candidates).map_err(validation)?;
        let reference = pinned_package_requirement(self.package, slot, name)?;
        let row = &self.package.tables["function_signatures"][&reference.function_signature_hash];
        let text = row["function_signature_content"].as_str()
            .ok_or_else(|| validation("missing signature content"))?;
        resolve_function_signature(&self.package.manifest, &reference.function_signature_hash, text)
            .map_err(validation)
    }
}
