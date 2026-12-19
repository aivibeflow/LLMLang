//! Reversible named text for the dependent tail-call comparison fragment.

use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::canonical_ast::{
    dependent_call, AstEnvelope, BodyType, Expression, PackageCall, PackageCallSignature, ScalarBody,
    Statement, AST_ENCODING_VERSION,
};
use crate::{function_signature_text, invalid, FunctionSignature, Result};
use std::collections::{BTreeMap, BTreeSet};
use syn::{Block, Expr, Lit, Stmt};

impl NamedFunctionText {
    /// Render a validated comparison body with the caller's parameter names
    /// and collect the exact interface requirements carried by the text.
    pub fn from_dependent_comparison(body: &AstEnvelope, signature: &FunctionSignature) -> Result<Self> {
        body.validate()?;
        let names = parameter_names(signature)?;
        let mut references = BTreeMap::new();
        let source = render_block(&body.body.statements, &names, &mut references)?;
        Ok(Self {
            version: TEXT_VERSION,
            text: compound::render(&compound::parse(&source)?)?,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: references.into_values().collect(),
            scalar_signature: Some(function_signature_text(&signature.typed)?),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        })
    }

    /// Restore a comparison AST from canonical text and authenticated
    /// signatures for the carried requirements. Publication is separate.
    pub fn dependent_comparison_body(
        &self, signature: &FunctionSignature,
        mut resolve: impl FnMut(&PackageCall) -> Result<FunctionSignature>,
    ) -> Result<AstEnvelope> {
        if self.version != TEXT_VERSION || self.text.len() > crate::MAX_RECORD
            || self.scalar_signature.as_deref() != Some(function_signature_text(&signature.typed)?.as_str())
            || self.primitive_reference.is_some() || self.adapter_reference.is_some()
            || self.vector_clone_trap.is_some() || !self.scalar_references.is_empty()
            || self.record_field_type.is_some() || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid("invalid dependent comparison named text metadata"));
        }
        if self.package_references.windows(2).any(|pair| pair[0].qualified_interface >= pair[1].qualified_interface) {
            return Err(invalid("dependent named requirements must have unique ordered names"));
        }
        let prototype = dependent_call::prototype(signature)?
            .ok_or_else(|| invalid("unsupported dependent named caller prototype"))?;
        let syntax = compound::parse(&self.text)?;
        compound::check_canonical(&syntax, &self.text)?;
        let mut used = BTreeSet::new();
        let mut resolve_name = |name: &str| {
            let index = self.package_references.binary_search_by(|reference| reference.qualified_interface.as_str().cmp(name))
                .map_err(|_| invalid("missing carried dependent named requirement"))?;
            let reference = &self.package_references[index];
            reference.validate()?;
            let callee = dependent_call::prototype(&resolve(reference)?)?
                .ok_or_else(|| invalid("unsupported dependent named callee prototype"))?;
            used.insert(index);
            Ok((reference.clone(), PackageCallSignature::Dependent {
                dependent_parameters: callee.parameters, result: callee.result,
            }))
        };
        let statement = read_block(&syntax, &parameter_names(signature)?, &mut resolve_name)?;
        if used.len() != self.package_references.len() {
            return Err(invalid("unused carried dependent named requirement"));
        }
        let body = AstEnvelope {
            encoding_version: AST_ENCODING_VERSION,
            body: ScalarBody {
                callable_form: Default::default(), callable_kind: Default::default(),
                parameters: prototype.parameters, result: BodyType::Scalar(prototype.result),
                statements: vec![statement],
            },
        };
        body.validate()?;
        Ok(body)
    }
}

/// Keep the exact parameter names of the resolved caller signature.
fn parameter_names(signature: &FunctionSignature) -> Result<Vec<&str>> {
    signature.typed["parameters"].as_array()
        .ok_or_else(|| invalid("missing dependent named parameter list"))?
        .iter().map(|parameter| parameter["name"].as_str().ok_or_else(|| invalid("missing dependent parameter name")))
        .collect()
}

/// Render the canonical tail-call tree before applying the common printer.
fn render_block(
    statements: &[Statement], names: &[&str], references: &mut BTreeMap<String, PackageCall>,
) -> Result<String> {
    let binding = |expression: &Expression| match expression {
        Expression::Binding { id } => names.get(*id as usize).copied()
            .ok_or_else(|| invalid("dependent named operand out of scope")),
        _ => Err(invalid("expected a dependent named parameter operand")),
    };
    match statements {
        [Statement::If { condition, then_branch, else_branch }] => {
            let condition = match condition {
                Expression::Bool { value } => value.to_string(),
                _ => binding(condition)?.to_owned(),
            };
            let then_branch = render_block(then_branch, names, references)?;
            let else_branch = render_block(else_branch, names, references)?;
            Ok(format!("{{ if {condition} {then_branch} else {else_branch} }}"))
        }
        [Statement::Return { value: Expression::PackageCall {
            reference, signature: PackageCallSignature::Dependent { .. }, arguments,
        } }] => {
            let name = &reference.qualified_interface;
            if let Some(previous) = references.insert(name.clone(), reference.clone()) {
                if &previous != reference {
                    return Err(invalid("ambiguous carried dependent named requirement"));
                }
            }
            let operands = arguments.iter().map(binding).collect::<Result<Vec<_>>>()?.join(", ");
            Ok(format!("{{ {}({operands}) }}", name.replace('.', "::")))
        }
        _ => Err(invalid("unsupported dependent named body")),
    }
}

/// Parse exactly one returning call or a Boolean choice with two arms.
fn read_block(
    block: &Block, names: &[&str],
    resolve: &mut impl FnMut(&str) -> Result<(PackageCall, PackageCallSignature)>,
) -> Result<Statement> {
    let binding = |expr: &Expr| {
        let Expr::Path(path) = expr else { return Err(invalid("expected a dependent named parameter operand")); };
        let ident = path.path.get_ident().filter(|_| path.attrs.is_empty() && path.qself.is_none())
            .ok_or_else(|| invalid("expected a dependent named parameter operand"))?;
        let slot = names.iter().position(|name| ident == *name)
            .and_then(|index| u32::try_from(index).ok()).ok_or_else(|| invalid("dependent named operand out of scope"))?;
        Ok(Expression::Binding { id: slot })
    };
    match block.stmts.as_slice() {
        [Stmt::Expr(Expr::If(choice), None)] if choice.attrs.is_empty() => {
            let condition = match choice.cond.as_ref() {
                Expr::Lit(syn::ExprLit { attrs, lit: Lit::Bool(value) }) if attrs.is_empty() =>
                    Expression::Bool { value: value.value },
                value => binding(value)?,
            };
            let Some((_, other)) = &choice.else_branch else { return Err(invalid("missing dependent named else arm")); };
            let Expr::Block(other) = other.as_ref() else { return Err(invalid("expected a dependent named else block")); };
            if !other.attrs.is_empty() || other.label.is_some() {
                return Err(invalid("expected a plain dependent named else block"));
            }
            let then_branch = vec![read_block(&choice.then_branch, names, resolve)?];
            let else_branch = vec![read_block(&other.block, names, resolve)?];
            Ok(Statement::If { condition, then_branch, else_branch })
        }
        [Stmt::Expr(Expr::Call(call), None)] if call.attrs.is_empty() => {
            let Expr::Path(path) = call.func.as_ref() else { return Err(invalid("expected a named package callee")); };
            if !path.attrs.is_empty() || path.qself.is_some() || path.path.leading_colon.is_some()
                || path.path.segments.len() < 2 || path.path.segments.iter().any(|part| !part.arguments.is_empty())
            {
                return Err(invalid("expected a plain qualified named package callee"));
            }
            let name = path.path.segments.iter().map(|part| part.ident.to_string()).collect::<Vec<_>>().join(".");
            let (reference, signature) = resolve(&name)?;
            let arguments = call.args.iter().map(binding).collect::<Result<Vec<_>>>()?;
            Ok(Statement::Return { value: Expression::PackageCall { reference, signature, arguments } })
        }
        _ => Err(invalid("unsupported dependent named tail syntax")),
    }
}
