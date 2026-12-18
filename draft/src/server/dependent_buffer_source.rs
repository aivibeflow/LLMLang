//! Call-site checks for direct forwarding of dependent byte-buffer loans.

use super::{changes::pinned_package_requirement, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::PackageCall,
    check_forwarded_byte_buffers, resolve_function_signature,
    unified_imports::{from_rows, resolve_qualified_interface, slot_prefixes_interface, ImportType},
    ByteBufferAccess, DependentByteBuffer, FunctionSignature,
};
use serde::Serialize;
use serde_json::Value;
use syn::{Block, Expr, Stmt};

/// Project a returning call or both branches of a returning Boolean choice.
/// This subset has no local bindings, assignments, or other uses that could
/// change the identity of the incoming buffer or its extent. Passing this
/// check supplies operand correspondence only. Publication requires proof
/// of the extent and the callee's outcome and memory effects.
pub(super) fn project_forwarding(
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
) -> Result<ReturningTransfer> {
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
    }.project_expression(tail(&block)?)
}

/// Typed source projection for diagnostics. Positions refer to the caller
/// unless a field explicitly names the callee. Publication requires an
/// equivalent projection from the resolved SPG and checks of every premise.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum ReturningTransfer {
    Call {
        requirement: PackageCall,
        pinned_version_hash: String,
        argument_parameters: Vec<usize>,
        extent_obligations: Vec<ExtentObligation>,
    },
    If {
        condition: BooleanOperand,
        then_transfer: Box<ReturningTransfer>,
        else_transfer: Box<ReturningTransfer>,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum BooleanOperand {
    Literal(bool),
    Parameter(usize),
}

#[derive(Serialize)]
pub(super) struct ExtentObligation {
    callee_parameter: usize,
    callee_extent_parameter: usize,
    buffer_parameter: usize,
    extent_parameter: usize,
    requires: ExtentAccess,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum ExtentAccess {
    InitializedReadableRange,
    ExclusiveWritableRange,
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

    fn project_expression(&self, expression: &Expr) -> Result<ReturningTransfer> {
        match expression {
            Expr::Call(call) if call.attrs.is_empty() => self.project_call(call),
            Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() =>
                self.project_expression(tail(&block.block)?),
            Expr::If(branch) if branch.attrs.is_empty() => {
                let condition = self.boolean_operand(&branch.cond)?;
                let Some((_, otherwise)) = &branch.else_branch else {
                    return Err(validation("dependent forwarding requires a returning else branch"));
                };
                Ok(ReturningTransfer::If {
                    condition,
                    then_transfer: Box::new(self.project_expression(tail(&branch.then_branch)?)?),
                    else_transfer: Box::new(self.project_expression(otherwise)?),
                })
            }
            _ => Err(validation("unsupported dependent byte-buffer forwarding expression")),
        }
    }

    fn boolean_operand(&self, expression: &Expr) -> Result<BooleanOperand> {
        if let Expr::Lit(syn::ExprLit { attrs, lit: syn::Lit::Bool(literal) }) = expression {
            if attrs.is_empty() {
                return Ok(BooleanOperand::Literal(literal.value));
            }
        }
        self.parameter(expression)
            .filter(|&slot| self.parameters[slot]["type"] == "Bool")
            .map(BooleanOperand::Parameter)
            .ok_or_else(|| validation("dependent forwarding requires a Boolean literal or parameter condition"))
    }

    fn project_call(&self, call: &syn::ExprCall) -> Result<ReturningTransfer> {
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
        let (reference, version, callee) = self.resolve(&name)?;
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
        let argument_parameters = slots.into_iter().collect::<Option<Vec<_>>>()
            .ok_or_else(|| validation("dependent forwarding requires matching direct argument types"))?;
        for (slot, (parameter, &actual)) in parameters.iter().zip(&argument_parameters).enumerate() {
            if loans.iter().any(|loan| loan.parameter == slot) {
                continue;
            }
            if self.parameters[actual]["type"] != parameter["type"] {
                return Err(validation("dependent forwarding requires matching direct argument types"));
            }
        }
        let extent_obligations = loans.into_iter().map(|loan| ExtentObligation {
            callee_parameter: loan.parameter,
            callee_extent_parameter: loan.length_parameter,
            buffer_parameter: argument_parameters[loan.parameter],
            extent_parameter: argument_parameters[loan.length_parameter],
            requires: match loan.access {
                ByteBufferAccess::Read => ExtentAccess::InitializedReadableRange,
                ByteBufferAccess::Write => ExtentAccess::ExclusiveWritableRange,
            },
        }).collect();
        Ok(ReturningTransfer::Call {
            requirement: reference,
            pinned_version_hash: version,
            argument_parameters,
            extent_obligations,
        })
    }

    fn resolve(&self, authored: &str) -> Result<(PackageCall, String, FunctionSignature)> {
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
        let version = imports.iter().find(|import| import.library == slot && import.kind == ImportType::NativePackage)
            .and_then(|import| import.version.clone())
            .ok_or_else(|| validation(format!("operation requires an exact {slot} version pin")))?;
        let row = &self.package.tables["function_signatures"][&reference.function_signature_hash];
        let text = row["function_signature_content"].as_str()
            .ok_or_else(|| validation("missing signature content"))?;
        let signature = resolve_function_signature(&self.package.manifest, &reference.function_signature_hash, text)
            .map_err(validation)?;
        Ok((reference, version, signature))
    }
}
