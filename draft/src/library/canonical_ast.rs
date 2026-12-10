//! Initial closed scalar subset for ADR-074. Not yet a production wire profile.
//! The existing frontend must establish types, effects and exact references
//! before projection. Unsupported operations must not be encoded as opaque JSON.
use crate::{invalid, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub(crate) const AST_ENCODING_VERSION: u32 = 1;

pub(crate) fn check_encoding_version(version: u32) -> Result<()> {
    if version != AST_ENCODING_VERSION {
        return Err(invalid("unsupported canonical AST encoding version"));
    }
    Ok(())
}

/// Validate the supported body shape and generate its identity bytes.
pub fn encode_body(ast: &Value) -> Result<Vec<u8>> {
    crate::record::validate_logical_value(ast, 0)?;
    let canonical = if ast.get("foreign").is_some() {
        crate::unified_imports::ForeignDeclaration::from_body(ast)?.canonical_body()?
    } else {
        let envelope: AstEnvelope = serde_json::from_value(ast.clone())?;
        envelope.validate()?;
        serde_json::to_value(envelope)?
    };
    if canonical != *ast {
        return Err(invalid("noncanonical semantic AST"));
    }
    let mut bytes = Vec::new();
    crate::record::canonical_json(&canonical, &mut bytes)?;
    Ok(bytes)
}

/// Admit canonical wire bytes. Alternate JSON spellings are rejected.
pub fn decode_body(bytes: &[u8]) -> Result<Value> {
    let ast = serde_json::from_slice(bytes)?;
    if encode_body(&ast)? != bytes {
        return Err(invalid("noncanonical semantic AST bytes"));
    }
    Ok(ast)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScalarType { Bool, I8, I16, I32, I64, U8, U16, U32, U64 }

impl ScalarType {
    fn integer_bounds(self) -> Option<(i128, i128)> {
        let (signed, width) = match self {
            Self::Bool => return None,
            Self::I8 => (true, 8), Self::I16 => (true, 16),
            Self::I32 => (true, 32), Self::I64 => (true, 64),
            Self::U8 => (false, 8), Self::U16 => (false, 16),
            Self::U32 => (false, 32), Self::U64 => (false, 64),
        };
        let limit = 1_i128 << (if signed { width - 1 } else { width });
        Some((if signed { -limit } else { 0 }, limit - 1))
    }

    fn from_integer_tag(tag: &Value) -> Option<Self> {
        match tag.as_str()? {
            "i8" => Some(Self::I8), "i16" => Some(Self::I16),
            "i32" => Some(Self::I32), "i64" => Some(Self::I64),
            "u8" => Some(Self::U8), "u16" => Some(Self::U16),
            "u32" => Some(Self::U32), "u64" => Some(Self::U64),
            _ => None,
        }
    }

    fn validate_integer(self, value: &str) -> Result<()> {
        // I64 retains its existing unique literal node and encoding.
        if self == Self::I64 {
            return Err(invalid("i64 requires the dedicated literal node"));
        }
        let (low, high) = self.integer_bounds().ok_or_else(|| invalid("expected integer type"))?;
        let number = value.parse::<i128>().map_err(|_| invalid("invalid integer literal"))?;
        if number.to_string() != value || !(low..=high).contains(&number) {
            return Err(invalid("noncanonical or out-of-range integer literal"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

impl Comparison {
    fn from_ir(operator: &Value) -> Result<Self> {
        match operator.as_str() {
            Some("==") => Ok(Self::Equal),
            Some("!=") => Ok(Self::NotEqual),
            Some("<") => Ok(Self::Less),
            Some("<=") => Ok(Self::LessOrEqual),
            Some(">") => Ok(Self::Greater),
            Some(">=") => Ok(Self::GreaterOrEqual),
            _ => Err(invalid("unsupported scalar comparison operator")),
        }
    }

    fn result_type(self, left: ScalarType, right: ScalarType) -> Result<ScalarType> {
        if left != right || (left == ScalarType::Bool && !matches!(self, Self::Equal | Self::NotEqual)) {
            return Err(invalid("invalid scalar comparison operand types"));
        }
        Ok(ScalarType::Bool)
    }
}

/// Ordinary checked fixed-width integer arithmetic. Other callable forms require separate admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckedArithmetic { Add, Subtract, Multiply, Divide }

impl CheckedArithmetic {
    fn from_ir(operator: &Value) -> Option<Self> {
        match operator.as_str()? {
            "+" => Some(Self::Add),
            "-" => Some(Self::Subtract),
            "*" => Some(Self::Multiply),
            "/" => Some(Self::Divide),
            _ => None,
        }
    }

    fn result_type(self, left: ScalarType, right: ScalarType) -> Result<ScalarType> {
        if left != right || left.integer_bounds().is_none() {
            return Err(invalid("checked arithmetic requires matching integer operands"));
        }
        Ok(left)
    }
}

/// Conversion policy is semantic; source coordinates are diagnostic only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversionMode { Proof, Runtime, Disable }

impl ConversionMode {
    fn from_ir(mode: &Value) -> Result<Self> {
        match mode.as_str() {
            Some("proof") => Ok(Self::Proof),
            Some("runtime") => Ok(Self::Runtime),
            Some("disable") => Ok(Self::Disable),
            _ => Err(invalid("unsupported integer conversion mode")),
        }
    }
}

fn conversion_type(source: ScalarType, target: ScalarType) -> Result<ScalarType> {
    if source.integer_bounds().is_none() || target.integer_bounds().is_none() {
        return Err(invalid("conversion requires fixed-width integer types"));
    }
    Ok(target)
}

/// Query kind over an exact record layout. The spelling of the admitted
/// frontend objects fixes the kind; additional kinds require separate admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutQueryKind { Size }

/// Exact reference to one record revision's layout. Only the semantic
/// reference and the query kind are identity: the numeric result is derived
/// from the admitted target layout during lowering and never enters BodyHash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExactLayoutQuery {
    pub kind: LayoutQueryKind,
    pub type_hash: String,
}
impl ExactLayoutQuery {
    pub fn validate(&self) -> Result<()> {
        crate::check_hash(&self.type_hash)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Expression {
    Bool { value: bool },
    I64 { value: i64 },
    Integer { ty: ScalarType, value: String },
    Binding { id: u32 },
    DirectCall { reference: DirectCall, signature: ScalarCallSignature, arguments: Vec<Expression> },
    PackageCall { reference: PackageCall, signature: ScalarCallSignature, arguments: Vec<Expression> },
    LayoutQuery { reference: ExactLayoutQuery },
    IntegerConversion { source: ScalarType, target: ScalarType, mode: ConversionMode, operand: Box<Expression> },
    Compare { operator: Comparison, left: Box<Expression>, right: Box<Expression> },
    CheckedArithmetic { operator: CheckedArithmetic, left: Box<Expression>, right: Box<Expression> },
}

/// Closed set of explicit errors admitted by the existing scalar frontend.
/// Package ownership and contract permission are separate graph obligations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScalarError {
    ArithmeticOverflow,
    DivisionByZero,
    InvalidInput,
}

impl ScalarError {
    fn from_ir(value: &Value) -> Result<Self> {
        match value.as_str() {
            Some("ArithmeticOverflow") => Ok(Self::ArithmeticOverflow),
            Some("DivisionByZero") => Ok(Self::DivisionByZero),
            Some("InvalidInput") => Ok(Self::InvalidInput),
            _ => Err(invalid("unsupported scalar error label")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Statement {
    Let { id: u32, ty: ScalarType, initializer: Expression },
    Block { statements: Vec<Statement> },
    If {
        condition: Expression,
        then_branch: Vec<Statement>,
        else_branch: Vec<Statement>,
    },
    Return { value: Expression },
    Fail { error: ScalarError },
}

/// The callable boundary must survive projection to scalar proof IR.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScalarCallableForm {
    #[default]
    Ordinary,
    Total,
    OverflowOption,
}

impl ScalarCallableForm {
    fn is_ordinary(&self) -> bool { *self == Self::Ordinary }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScalarBody {
    #[serde(default, skip_serializing_if = "ScalarCallableForm::is_ordinary")]
    pub callable_form: ScalarCallableForm,
    pub parameters: Vec<ScalarType>,
    pub result: ScalarType,
    pub statements: Vec<Statement>,
}

/// The authored scalar subset is a projection input, not a second source parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthoredExpression {
    Bool(bool),
    I64(i64),
    Integer { ty: ScalarType, value: String },
    Name(String),
    DirectCall { reference: DirectCall, signature: ScalarCallSignature, arguments: Vec<AuthoredExpression> },
    PackageCall { reference: PackageCall, signature: ScalarCallSignature, arguments: Vec<AuthoredExpression> },
    LayoutQuery { reference: ExactLayoutQuery },
    IntegerConversion { source: ScalarType, target: ScalarType, mode: ConversionMode, operand: Box<AuthoredExpression> },
    CheckedArithmetic { operator: CheckedArithmetic, left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    Compare {
        operator: Comparison,
        left: Box<AuthoredExpression>,
        right: Box<AuthoredExpression>,
    },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthoredStatement {
    Let { name: String, ty: ScalarType, initializer: AuthoredExpression },
    Block(Vec<AuthoredStatement>),
    If {
        condition: AuthoredExpression,
        then_branch: Vec<AuthoredStatement>,
        else_branch: Vec<AuthoredStatement>,
    },
    Return(AuthoredExpression),
    Fail(ScalarError),
}

fn next_id(next: &mut u32) -> Result<u32> {
    let id = *next;
    *next = next.checked_add(1).ok_or_else(|| invalid("too many AST bindings"))?;
    Ok(id)
}

fn normalize_expr(expr: &AuthoredExpression, scopes: &[BTreeMap<String, u32>]) -> Result<Expression> {
    Ok(match expr {
        AuthoredExpression::Bool(value) => Expression::Bool { value: *value },
        AuthoredExpression::I64(value) => Expression::I64 { value: *value },
        AuthoredExpression::Integer { ty, value } => Expression::Integer { ty: *ty, value: value.clone() },
        AuthoredExpression::Name(name) => Expression::Binding {
            id: scopes.iter().rev().find_map(|scope| scope.get(name)).copied()
                .ok_or_else(|| invalid("unresolved lexical binding"))?,
        },
        AuthoredExpression::PackageCall { reference, signature, arguments } => Expression::PackageCall {
            reference: reference.clone(),
            signature: signature.clone(),
            arguments: arguments.iter().map(|arg| normalize_expr(arg, scopes)).collect::<Result<Vec<_>>>()?,
        },
        AuthoredExpression::DirectCall { reference, signature, arguments } => Expression::DirectCall {
            reference: reference.clone(),
            signature: signature.clone(),
            arguments: arguments.iter().map(|arg| normalize_expr(arg, scopes)).collect::<Result<Vec<_>>>()?,
        },
        AuthoredExpression::LayoutQuery { reference } => Expression::LayoutQuery { reference: reference.clone() },
        AuthoredExpression::IntegerConversion { source, target, mode, operand } => Expression::IntegerConversion {
            source: *source, target: *target, mode: *mode,
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::CheckedArithmetic { operator, left, right } => Expression::CheckedArithmetic {
            operator: *operator,
            left: Box::new(normalize_expr(left, scopes)?),
            right: Box::new(normalize_expr(right, scopes)?),
        },
        AuthoredExpression::Compare { operator, left, right } => Expression::Compare {
            operator: *operator,
            left: Box::new(normalize_expr(left, scopes)?),
            right: Box::new(normalize_expr(right, scopes)?),
        },
    })
}

fn normalize_block(input: &[AuthoredStatement], scopes: &mut Vec<BTreeMap<String, u32>>, next: &mut u32)
    -> Result<Vec<Statement>>
{
    scopes.push(BTreeMap::new());
    let mut statements = Vec::new();
    for item in input {
        statements.push(match item {
            AuthoredStatement::Let { name, ty, initializer } => {
                if name.is_empty() { return Err(invalid("empty local name")); }
                let initializer = normalize_expr(initializer, scopes)?;
                let id = next_id(next)?;
                scopes.last_mut().unwrap().insert(name.clone(), id);
                Statement::Let { id, ty: *ty, initializer }
            }
            AuthoredStatement::Block(items) => Statement::Block { statements: normalize_block(items, scopes, next)? },
            AuthoredStatement::If { condition, then_branch, else_branch } => Statement::If {
                condition: normalize_expr(condition, scopes)?,
                then_branch: normalize_block(then_branch, scopes, next)?,
                else_branch: normalize_block(else_branch, scopes, next)?,
            },
            AuthoredStatement::Return(value) => Statement::Return { value: normalize_expr(value, scopes)? },
            AuthoredStatement::Fail(error) => Statement::Fail { error: *error },
        });
    }
    scopes.pop();
    Ok(statements)
}

fn expr_type(expr: &Expression, active: &BTreeMap<u32, ScalarType>) -> Result<ScalarType> {
    match expr {
        Expression::Bool { .. } => Ok(ScalarType::Bool),
        Expression::I64 { .. } => Ok(ScalarType::I64),
        Expression::Integer { ty, value } => { ty.validate_integer(value)?; Ok(*ty) }
        Expression::Binding { id } => active.get(id).copied().ok_or_else(|| invalid("binding outside lexical scope")),
        Expression::PackageCall { reference, signature, arguments } => {
            reference.validate()?;
            if arguments.len() != signature.parameters.len() {
                return Err(invalid("package call argument count mismatch"));
            }
            for (argument, expected) in arguments.iter().zip(&signature.parameters) {
                if expr_type(argument, active)? != *expected {
                    return Err(invalid("package call argument type mismatch"));
                }
            }
            Ok(signature.result)
        }
        Expression::DirectCall { reference, signature, arguments } => {
            reference.validate()?;
            if arguments.len() != signature.parameters.len() {
                return Err(invalid("direct call argument count mismatch"));
            }
            for (argument, expected) in arguments.iter().zip(&signature.parameters) {
                if expr_type(argument, active)? != *expected {
                    return Err(invalid("direct call argument type mismatch"));
                }
            }
            Ok(signature.result)
        }
        Expression::LayoutQuery { reference } => {
            reference.validate()?;
            // The admitted target layout is a lowering premise; the query
            // result is an exact unsigned size today.
            Ok(ScalarType::U64)
        }
        Expression::IntegerConversion { source, target, operand, .. } => {
            if expr_type(operand, active)? != *source {
                return Err(invalid("integer conversion source type mismatch"));
            }
            conversion_type(*source, *target)
        }
        Expression::CheckedArithmetic { operator, left, right } => {
            operator.result_type(expr_type(left, active)?, expr_type(right, active)?)
        }
        Expression::Compare { operator, left, right } => {
            operator.result_type(expr_type(left, active)?, expr_type(right, active)?)
        }
    }
}

fn validate_block(items: &[Statement], active: &mut BTreeMap<u32, ScalarType>, next: &mut u32, result: ScalarType) -> Result<bool> {
    let mut local = Vec::new();
    let mut returned = false;
    for item in items {
        if returned { return Err(invalid("statement after unconditional exit in scalar subset")); }
        match item {
            Statement::Let { id, ty, initializer } => {
                if expr_type(initializer, active)? != *ty || *id != next_id(next)? {
                    return Err(invalid("noncanonical or mistyped local binding"));
                }
                active.insert(*id, *ty);
                local.push(*id);
            }
            Statement::Block { statements } => returned = validate_block(statements, active, next, result)?,
            Statement::If { condition, then_branch, else_branch } => {
                if expr_type(condition, active)? != ScalarType::Bool {
                    return Err(invalid("if condition must be boolean"));
                }
                let then_returns = validate_block(then_branch, active, next, result)?;
                let else_returns = validate_block(else_branch, active, next, result)?;
                returned = then_returns && else_returns;
            }
            Statement::Fail { .. } => returned = true,
            Statement::Return { value } => {
                if expr_type(value, active)? != result { return Err(invalid("return type mismatch")); }
                returned = true;
            }
        }
    }
    for id in local { active.remove(&id); }
    Ok(returned)
}

impl ScalarBody {
    pub fn normalize(parameters: &[(String, ScalarType)], result: ScalarType, statements: &[AuthoredStatement]) -> Result<Self> {
        let mut next = 0;
        let mut names = BTreeMap::new();
        for (name, _) in parameters {
            if name.is_empty() || names.insert(name.clone(), next_id(&mut next)?).is_some() {
                return Err(invalid("empty or duplicate parameter name"));
            }
        }
        let statements = normalize_block(statements, &mut vec![names], &mut next)?;
        let body = Self { callable_form: ScalarCallableForm::Ordinary, parameters: parameters.iter().map(|(_, ty)| *ty).collect(), result, statements };
        body.validate()?;
        Ok(body)
    }

    /// Set the form supplied by the resolved source boundary, not by proof IR.
    pub fn with_callable_form(mut self, form: ScalarCallableForm) -> Result<Self> {
        self.callable_form = form;
        self.validate()?;
        Ok(self)
    }

    pub fn validate(&self) -> Result<()> {
        if self.callable_form == ScalarCallableForm::OverflowOption {
            fn arithmetic_operand(expr: &Expression) -> bool {
                match expr {
                    Expression::I64 { .. } | Expression::Integer { .. } | Expression::Binding { .. } => true,
                    Expression::CheckedArithmetic { operator, left, right } =>
                        *operator != CheckedArithmetic::Divide && arithmetic_operand(left) && arithmetic_operand(right),
                    _ => false,
                }
            }
            if self.result.integer_bounds().is_none()
                || !matches!(self.statements.as_slice(), [Statement::Return { value }] if arithmetic_operand(value))
            {
                return Err(invalid("overflow-option requires one fixed-width integer arithmetic return"));
            }
        }
        let mut next = 0;
        let mut active = BTreeMap::new();
        for ty in &self.parameters { active.insert(next_id(&mut next)?, *ty); }
        if !validate_block(&self.statements, &mut active, &mut next, self.result)? {
            return Err(invalid("scalar body must exit on every path"));
        }
        Ok(())
    }

    /// Hash through the shared, strictly validated versioned identity path.
    pub fn body_hash(&self) -> Result<String> {
        let ast = AstEnvelope { encoding_version: AST_ENCODING_VERSION, body: self.clone() };
        crate::semantic_identity::body_hash(&serde_json::to_value(ast)?)
    }
}

/// Exact semantic reference, independent of selected provider version.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageCall {
    pub package_slot: String,
    pub qualified_interface: String,
    pub required_interface_hash: String,
    pub required_contract_hash: String,
    pub function_signature_hash: String,
}
impl PackageCall {
    pub fn validate(&self) -> Result<()> {
        for hash in [&self.required_interface_hash, &self.required_contract_hash, &self.function_signature_hash] {
            crate::check_hash(hash)?;
        }
        let imports = [crate::unified_imports::Import {
            library: self.package_slot.clone(),
            kind: crate::unified_imports::ImportType::NativePackage,
            version: None,
        }];
        let candidates = [(self.package_slot.clone(), self.qualified_interface.clone())];
        crate::unified_imports::resolve_qualified_interface(&self.qualified_interface, &imports, &candidates)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn body(parameter: &str, local: &str) -> ScalarBody {
        ScalarBody::normalize(&[(parameter.into(), ScalarType::I64)], ScalarType::I64, &[
            AuthoredStatement::Block(vec![AuthoredStatement::Let {
                name: local.into(), ty: ScalarType::I64, initializer: AuthoredExpression::Name(parameter.into()),
            }]),
            AuthoredStatement::Return(AuthoredExpression::Name(parameter.into())),
        ]).unwrap()
    }
    #[test]
    fn renames_and_shadowing_preserve_binding_identity() {
        assert_eq!(body("a", "a").body_hash().unwrap(), body("x", "y").body_hash().unwrap());
        let mut changed = body("a", "b");
        changed.statements[1] = Statement::Return { value: Expression::Binding { id: 1 } };
        assert!(changed.body_hash().is_err());
    }
    #[test]
    fn strict_nodes_and_types() {
        let mut value = serde_json::to_value(body("a", "b")).unwrap();
        value["statements"][1]["extra"] = serde_json::json!(true);
        assert!(serde_json::from_value::<ScalarBody>(value).is_err());
        let mut wrong = body("a", "b");
        wrong.result = ScalarType::Bool;
        assert!(wrong.validate().is_err());
    }
    #[test]
    fn distinct_bindings_are_not_collapsed() {
        let make = |name: &str| ScalarBody::normalize(
            &[("a".into(), ScalarType::I64), ("b".into(), ScalarType::I64)],
            ScalarType::I64, &[AuthoredStatement::Return(AuthoredExpression::Name(name.into()))],
        ).unwrap().body_hash().unwrap();
        assert_ne!(make("a"), make("b"));
    }
}


/// Project the already-lowered scalar IR (server/scalar_source.rs) into the
/// experimental subset. The caller supplies resolved parameter/result types.
/// Calls without an explicitly resolved catalog are rejected.
pub fn project_scalar_ir(
    parameters: &[(String, ScalarType)],
    result: ScalarType,
    ir: &Value,
) -> Result<ScalarBody> {
    project_scalar_ir_with_calls(parameters, result, ir, &BTreeMap::new())
}

/// A resolved ordinary scalar call signature. This is a typed projection,
/// not a substitute for validating the actual immutable callee signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScalarCallSignature {
    pub parameters: Vec<ScalarType>,
    pub result: ScalarType,
}

/// Catalog entries must be supplied by an authorized resolver. Key by the
/// exact implementation AND required contract, never a spelling or alias.
pub type ScalarCallCatalog = BTreeMap<(String, String), ScalarCallSignature>;

/// Resolve an exact signature row using its owning manifest and recompute its
/// identity before projecting it. Do not accept caller-supplied scalar types.
pub fn scalar_signature_from_row(
    manifest: &crate::Manifest, hash: &str, signatures: &crate::Rows,
) -> Result<ScalarCallSignature> {
    crate::check_hash(hash)?;
    let row = signatures.get(hash).ok_or_else(|| invalid("missing exact signature row"))?;
    if row.as_object().map(|fields| fields.len()) != Some(2)
        || row["function_signature_hash"].as_str() != Some(hash)
    {
        return Err(invalid("signature row key or shape mismatch"));
    }
    let text = row["function_signature_content"].as_str()
        .ok_or_else(|| invalid("missing signature content"))?;
    let signature = crate::resolve_function_signature(manifest, hash, text)?.into_scalar()?;
    let params = signature.typed["params"].as_array()
        .ok_or_else(|| invalid("missing scalar parameters"))?;
    let parameters = params.iter().map(|param| {
        Ok(serde_json::from_value::<ScalarType>(param[1].clone())?)
    }).collect::<Result<Vec<_>>>()?;
    let result = serde_json::from_value::<ScalarType>(signature.typed["result"].clone())?;
    Ok(ScalarCallSignature { parameters, result })
}

/// Build a conservative direct-call catalog from immutable semantic FUNCTIONS
/// rows and their exact signature rows. Only an identical required/provided
/// contract is admitted here; other compatible contracts need a verified
/// compatibility receipt in the production graph. The input rows must be
/// caller-authorized, and the callback must check exact function-contract
/// admission in the owning graph, not merely hash syntax.
pub fn build_exact_scalar_call_catalog(
    manifest: &crate::Manifest,
    functions: &crate::Rows,
    signatures: &crate::Rows,
    pins: &[(String, String)],
    caller_scope: (&str, &str),
    mut admitted_contract: impl FnMut(&str) -> Result<()>,
) -> Result<ScalarCallCatalog> {
    if !crate::valid_binding_target(caller_scope.0, caller_scope.1) {
        return Err(invalid("invalid caller target scope"));
    }
    let mut catalog = BTreeMap::new();
    for (implementation, required) in pins {
        crate::check_hash(required)?;
        let row = functions.get(implementation).ok_or_else(|| invalid("missing exact implementation row"))?;
        let function = crate::semantic_identity::SemanticFunction::from_row(implementation, row)?;
        if function.provided_contract_hash != *required {
            return Err(invalid("nonidentical required contract needs verified compatibility"));
        }
        admitted_contract(required)?;
        if !crate::BUILD_TARGETS.iter().copied().filter(|target| crate::target_matches(caller_scope, *target))
            .all(|target| crate::target_matches((&function.arch, &function.os), target))
        {
            return Err(invalid("callee does not cover caller target scope"));
        }
        let signature = scalar_signature_from_row(manifest, &function.function_signature_hash, signatures)?;
        let envelope: AstEnvelope = serde_json::from_value(function.canonical_body.clone())?;
        envelope.validate()?;
        if envelope.body.callable_form != ScalarCallableForm::Ordinary
            || envelope.body.parameters != signature.parameters || envelope.body.result != signature.result
        {
            return Err(invalid("callee body does not match ordinary scalar signature"));
        }
        catalog.insert((implementation.clone(), required.clone()), signature);
    }
    Ok(catalog)
}

/// Exact required interface references, independent of provider selections.
/// All keys and signatures must originate in the authorized semantic resolver.
pub type ScalarPackageCallCatalog = BTreeMap<PackageCall, ScalarCallSignature>;

/// Build the caller's exact requirement catalog from retained, authorized
/// interface and signature rows. The interface identity uses the existing
/// server formula; no selected provider row or version enters the projection.
/// The callback must check ownership, visibility, and the semantic association
/// of the required signature and contract with this interface revision. The
/// historical interface row itself commits only to name and public contract.
/// This conservative path accepts only the interface's exact public contract.
pub fn build_exact_scalar_package_catalog(
    manifest: &crate::Manifest,
    imports: &[crate::unified_imports::Import],
    interfaces: &crate::Rows,
    signatures: &crate::Rows,
    requirements: &[PackageCall],
    mut admitted_requirement: impl FnMut(&PackageCall) -> Result<()>,
) -> Result<ScalarPackageCallCatalog> {
    crate::unified_imports::validate_imports(imports, false)?;
    let mut catalog = BTreeMap::new();
    for reference in requirements {
        reference.validate()?;
        if !imports.iter().any(|row| row.library == reference.package_slot
            && row.kind == crate::unified_imports::ImportType::NativePackage)
        {
            return Err(invalid("missing declared native package slot"));
        }
        let row = interfaces.get(&reference.required_interface_hash)
            .ok_or_else(|| invalid("missing exact required interface row"))?;
        if row.as_object().map(|fields| fields.len()) != Some(3)
            || row["interface_hash"].as_str() != Some(reference.required_interface_hash.as_str())
            || row["name"].as_str() != Some(reference.qualified_interface.as_str())
            || row["public_contract_hash"].as_str() != Some(reference.required_contract_hash.as_str())
        {
            return Err(invalid("required interface row does not match exact requirement"));
        }
        let computed = crate::content_hash("llmlang-server-interface-v1",
            &serde_json::json!({"name": reference.qualified_interface,
                "public_contract_hash": reference.required_contract_hash}))?;
        if computed != reference.required_interface_hash {
            return Err(invalid("required interface identity mismatch"));
        }
        let signature = scalar_signature_from_row(manifest, &reference.function_signature_hash, signatures)?;
        admitted_requirement(reference)?;
        catalog.insert(reference.clone(), signature);
    }
    // A qualified source spelling must identify exactly one retained requirement.
    // Reject ambiguity instead of selecting the newest revision or longest slot.
    for reference in catalog.keys() {
        resolve_scalar_package_call(&reference.qualified_interface, imports, &catalog)?;
    }
    Ok(catalog)
}

/// Resolve the authored spelling against declared native imports and authorized
/// interface requirements. Never select a provider or guess a requirement revision.
pub fn resolve_scalar_package_call<'a>(
    authored: &str,
    imports: &[crate::unified_imports::Import],
    packages: &'a ScalarPackageCallCatalog,
) -> Result<&'a PackageCall> {
    let candidates: Vec<_> = packages.keys().map(|reference| {
        reference.validate()?;
        Ok((reference.package_slot.clone(), reference.qualified_interface.clone()))
    }).collect::<Result<Vec<_>>>()?;
    let (slot, interface) = crate::unified_imports::resolve_qualified_interface(authored, imports, &candidates)?;
    let mut matches = packages.keys().filter(|reference|
        reference.package_slot == slot && reference.qualified_interface == interface);
    let reference = matches.next().ok_or_else(|| invalid("missing exact interface requirement"))?;
    if matches.next().is_some() {
        return Err(invalid("ambiguous exact interface requirement"));
    }
    Ok(reference)
}

/// Exact record revisions authorized for layout queries, keyed by the authored
/// record pin. Values originate in the authorized structure rows, never in
/// caller spellings.
pub type ScalarLayoutQueryCatalog = BTreeMap<String, ExactLayoutQuery>;

/// Build the exact layout-query catalog from authorized structure rows,
/// mirroring the historical `size_type_hash` resolution: every queried record
/// pin must resolve to a C record declaration whose row commits to an exact
/// record-revision type hash. A missing row, a variant (non-C) declaration or
/// a missing or malformed type hash fails closed. The callback must establish
/// record-revision admission in its owning graph (identity re-derivation or
/// membership); hash syntax alone is not authorization.
pub fn build_exact_layout_query_catalog(
    structures: &crate::Rows,
    records: &[String],
    mut admitted_record: impl FnMut(&ExactLayoutQuery) -> Result<()>,
) -> Result<ScalarLayoutQueryCatalog> {
    let mut catalog = BTreeMap::new();
    for record in records {
        if !crate::structure::exact_digest(record) {
            return Err(invalid("invalid exact layout query record pin"));
        }
        let row = structures.get(record)
            .ok_or_else(|| invalid("missing exact structure row for layout query"))?;
        let declaration: crate::structure::Declaration =
            serde_json::from_value(row["canonical_declaration"].clone())?;
        if declaration.variants.is_some() {
            return Err(invalid("layout query requires a C record layout"));
        }
        let type_hash = row["type_hash"].as_str()
            .ok_or_else(|| invalid("missing exact record revision type hash"))?;
        crate::check_hash(type_hash)?;
        let reference = ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash: type_hash.into() };
        admitted_record(&reference)?;
        catalog.insert(record.clone(), reference);
    }
    Ok(catalog)
}

/// Project direct calls before proof lowering introduces temporary aliases.
/// Graph admission must independently verify each catalog entry against its
/// implementation, signature, required contract, target and visibility.
pub fn project_scalar_ir_with_calls(
    parameters: &[(String, ScalarType)],
    result: ScalarType,
    ir: &Value,
    calls: &ScalarCallCatalog,
) -> Result<ScalarBody> {
    project_scalar_ir_with_references(parameters, result, ir, calls, &BTreeMap::new(), &BTreeMap::new())
}

/// Project already-resolved package call objects, never provider-pinned proof IR.
/// The intermediate object has exactly package_call and arguments fields.
/// A source adapter must resolve qualified paths against the caller's imports
/// and authorized interface catalog before constructing these objects.
pub fn project_scalar_ir_with_references(
    parameters: &[(String, ScalarType)],
    result: ScalarType,
    ir: &Value,
    calls: &ScalarCallCatalog,
    packages: &ScalarPackageCallCatalog,
    layouts: &ScalarLayoutQueryCatalog,
) -> Result<ScalarBody> {
    let mut types = BTreeMap::new();
    for (name, ty) in parameters {
        if types.insert(name.clone(), *ty).is_some() {
            return Err(invalid("duplicate parameter"));
        }
    }
    fn expr(value: &Value, types: &BTreeMap<String, ScalarType>, calls: &ScalarCallCatalog, packages: &ScalarPackageCallCatalog, layouts: &ScalarLayoutQueryCatalog) -> Result<(AuthoredExpression, ScalarType)> {
        if let Some(fields) = value.as_object() {
            if let Some(record) = fields.get("exact_layout_size") {
                // The frontend object carries only the authored record pin;
                // the exact revision reference comes from the authorized
                // resolver, never from the spelling.
                if fields.len() != 1 {
                    return Err(invalid("unexpected layout query fields"));
                }
                let pin = record.as_str()
                    .ok_or_else(|| invalid("invalid exact layout query record pin"))?;
                let reference = layouts.get(pin)
                    .ok_or_else(|| invalid("unresolved exact layout query record"))?;
                return Ok((AuthoredExpression::LayoutQuery { reference: reference.clone() }, ScalarType::U64));
            }
            if let Some(required) = fields.get("package_call") {
                if fields.len() != 2 || !fields.contains_key("arguments") {
                    return Err(invalid("unexpected package call fields"));
                }
                let reference: PackageCall = serde_json::from_value(required.clone())?;
                reference.validate()?;
                let signature = packages.get(&reference)
                    .ok_or_else(|| invalid("unresolved exact package interface requirement"))?;
                let args = value["arguments"].as_array().ok_or_else(|| invalid("missing package call arguments"))?;
                if args.len() != signature.parameters.len() {
                    return Err(invalid("package call argument count mismatch"));
                }
                let mut arguments = Vec::new();
                for (arg, expected) in args.iter().zip(&signature.parameters) {
                    let (arg, actual) = expr(arg, types, calls, packages, layouts)?;
                    if actual != *expected { return Err(invalid("package call argument type mismatch")); }
                    arguments.push(arg);
                }
                return Ok((AuthoredExpression::PackageCall {
                    reference, signature: signature.clone(), arguments,
                }, signature.result));
            }
            if fields.len() != 3 {
                return Err(invalid("unexpected direct call fields"));
            }
            let reference = DirectCall {
                impl_hash: value["callee_impl_hash"].as_str().ok_or_else(|| invalid("missing exact implementation"))?.into(),
                required_contract_hash: value["required_contract_hash"].as_str().ok_or_else(|| invalid("missing required contract"))?.into(),
            };
            reference.validate()?;
            let signature = calls.get(&(reference.impl_hash.clone(), reference.required_contract_hash.clone()))
                .ok_or_else(|| invalid("unresolved exact scalar call"))?;
            let args = value["arguments"].as_array().ok_or_else(|| invalid("missing call arguments"))?;
            if args.len() != signature.parameters.len() {
                return Err(invalid("direct call argument count mismatch"));
            }
            let mut arguments = Vec::new();
            for (arg, expected) in args.iter().zip(&signature.parameters) {
                let (arg, actual) = expr(arg, types, calls, packages, layouts)?;
                if actual != *expected { return Err(invalid("direct call argument type mismatch")); }
                arguments.push(arg);
            }
            return Ok((AuthoredExpression::DirectCall {
                reference, signature: signature.clone(), arguments,
            }, signature.result));
        }
        match value.as_array().map(Vec::as_slice) {
            Some([tag, value]) if tag == "bool" => Ok((
                AuthoredExpression::Bool(value.as_bool().ok_or_else(|| invalid("invalid boolean"))?),
                ScalarType::Bool,
            )),
            Some([tag, value]) if tag == "i64" => Ok((
                AuthoredExpression::I64(value.as_i64().ok_or_else(|| invalid("invalid i64"))?),
                ScalarType::I64,
            )),
            Some([tag, value]) if ScalarType::from_integer_tag(tag).is_some() => {
                let ty = ScalarType::from_integer_tag(tag).unwrap();
                let value = if let Some(number) = value.as_i64() {
                    number.to_string()
                } else if let Some(number) = value.as_u64() {
                    number.to_string()
                } else {
                    return Err(invalid("expected exact integer IR literal"));
                };
                ty.validate_integer(&value)?;
                Ok((AuthoredExpression::Integer { ty, value }, ty))
            }
            Some([tag, value]) if tag == "var" => {
                let name = value.as_str().ok_or_else(|| invalid("invalid local reference"))?;
                Ok((AuthoredExpression::Name(name.into()), *types.get(name)
                    .ok_or_else(|| invalid("unresolved local reference"))?))
            }
            Some([tag, target, mode, line, column, operand]) if tag == "integer_conversion" => {
                if !line.as_u64().is_some_and(|n| n > 0) || !column.as_u64().is_some_and(|n| n > 0) {
                    return Err(invalid("invalid integer conversion diagnostic coordinates"));
                }
                let target = ScalarType::from_integer_tag(target)
                    .ok_or_else(|| invalid("invalid integer conversion target"))?;
                let mode = ConversionMode::from_ir(mode)?;
                let (operand, source) = expr(operand, types, calls, packages, layouts)?;
                conversion_type(source, target)?;
                Ok((AuthoredExpression::IntegerConversion {
                    source, target, mode, operand: Box::new(operand),
                }, target))
            }
            Some([tag, operator, left, right]) if tag == "bin" => {
                let (left, left_type) = expr(left, types, calls, packages, layouts)?;
                let (right, right_type) = expr(right, types, calls, packages, layouts)?;
                if let Some(operator) = CheckedArithmetic::from_ir(operator) {
                    let result = operator.result_type(left_type, right_type)?;
                    return Ok((AuthoredExpression::CheckedArithmetic {
                        operator, left: Box::new(left), right: Box::new(right),
                    }, result));
                }
                let operator = Comparison::from_ir(operator)?;
                let result = operator.result_type(left_type, right_type)?;
                Ok((AuthoredExpression::Compare {
                    operator,
                    left: Box::new(left),
                    right: Box::new(right),
                }, result))
            }
            _ => Err(invalid("unsupported scalar IR expression for experimental AST")),
        }
    }
    fn block(
        ir: &Value,
        mut types: BTreeMap<String, ScalarType>,
        calls: &ScalarCallCatalog,
        packages: &ScalarPackageCallCatalog,
        layouts: &ScalarLayoutQueryCatalog,
    ) -> Result<Vec<AuthoredStatement>> {
        let items = ir.as_array().ok_or_else(|| invalid("expected scalar IR statements"))?;
        let mut authored = Vec::with_capacity(items.len());
        for item in items {
            authored.push(match item.as_array().map(Vec::as_slice) {
                Some([tag, name, value]) if tag == "let" => {
                    let name = name.as_str().ok_or_else(|| invalid("invalid local name"))?;
                    let (initializer, ty) = expr(value, &types, calls, packages, layouts)?;
                    types.insert(name.into(), ty);
                    AuthoredStatement::Let { name: name.into(), ty, initializer }
                }
                Some([tag, value]) if tag == "return" => {
                    AuthoredStatement::Return(expr(value, &types, calls, packages, layouts)?.0)
                }
                Some([tag, error]) if tag == "fail" => AuthoredStatement::Fail(ScalarError::from_ir(error)?),
                Some([tag, condition, then_branch, else_branch]) if tag == "if" => {
                    AuthoredStatement::If {
                        condition: expr(condition, &types, calls, packages, layouts)?.0,
                        then_branch: block(then_branch, types.clone(), calls, packages, layouts)?,
                        else_branch: block(else_branch, types.clone(), calls, packages, layouts)?,
                    }
                }
                _ => return Err(invalid("unsupported scalar IR statement for experimental AST")),
            });
        }
        Ok(authored)
    }
    let authored = block(ir, types, calls, packages, layouts)?;
    ScalarBody::normalize(parameters, result, &authored)
}

#[cfg(test)]
mod scalar_projection_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn scalar_ir_projection_rejects_unknown_semantics() {
        let a = project_scalar_ir(&[("a".into(), ScalarType::I64)], ScalarType::I64,
            &json!([["let","b",["var","a"]],["return",["var","b"]]])).unwrap();
        let b = project_scalar_ir(&[("x".into(), ScalarType::I64)], ScalarType::I64,
            &json!([["let","y",["var","x"]],["return",["var","y"]]])).unwrap();
        assert_eq!(a.body_hash().unwrap(), b.body_hash().unwrap());
        assert!(project_scalar_ir(&[], ScalarType::I64,
            &json!([["return",["bin","%",["i64",1],["i64",2]]]])).is_err());
    }

    #[test]
    fn exact_package_catalog_checks_retained_identity_and_ignores_provider_version() {
        use crate::unified_imports::{Import, ImportType};
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = crate::Package::empty(manifest.clone());
        let signature_hash = package.stage_function_signature(&json!({
            "parameters":[{"name":"a","type":"I64"}],"result":"I64"
        })).unwrap();
        let name = "org.pkg.io.read";
        let contract = "cd".repeat(32);
        let interface_hash = crate::content_hash("llmlang-server-interface-v1",
            &json!({"name":name,"public_contract_hash":contract})).unwrap();
        let reference = PackageCall {
            package_slot: "org.pkg".into(), qualified_interface: name.into(),
            required_interface_hash: interface_hash.clone(), required_contract_hash: contract.clone(),
            function_signature_hash: signature_hash.clone(),
        };
        let interfaces = BTreeMap::from([(interface_hash.clone(), json!({
            "interface_hash":interface_hash,"name":name,"public_contract_hash":contract
        }))]);
        let imports = |version: &str| vec![Import {
            library: "org.pkg".into(), kind: ImportType::NativePackage, version: Some(version.into()),
        }];
        let signatures = &package.tables["function_signatures"];
        let requirements = [reference.clone()];
        let build = |version: &str| build_exact_scalar_package_catalog(
            &manifest, &imports(version), &interfaces, signatures, &requirements,
            |actual| if actual == &reference { Ok(()) } else { Err(invalid("unadmitted requirement")) });
        let a = build(&"01".repeat(32)).unwrap();
        let b = build(&"02".repeat(32)).unwrap();
        assert_eq!(a, b);
        assert_eq!(a[&reference], ScalarCallSignature { parameters: vec![ScalarType::I64], result: ScalarType::I64 });
        let valid_imports = imports(&"01".repeat(32));
        assert!(build_exact_scalar_package_catalog(&manifest, &[], &interfaces, signatures,
            &requirements, |_| Ok(())).is_err());
        assert!(build_exact_scalar_package_catalog(&manifest, &valid_imports, &interfaces, signatures,
            &requirements, |_| Err(invalid("unadmitted requirement"))).is_err());
        let mut bad = interfaces.clone();
        bad.get_mut(&interface_hash).unwrap()["name"] = json!("org.pkg.io.other");
        assert!(build_exact_scalar_package_catalog(&manifest, &valid_imports, &bad, signatures,
            &requirements, |_| Ok(())).is_err());
        let mut forged = reference.clone();
        forged.required_interface_hash = "ef".repeat(32);
        let mut row = interfaces[&interface_hash].clone();
        row["interface_hash"] = json!(forged.required_interface_hash);
        let forged_rows = BTreeMap::from([(forged.required_interface_hash.clone(), row)]);
        assert!(build_exact_scalar_package_catalog(&manifest, &valid_imports, &forged_rows, signatures,
            &[forged], |_| Ok(())).is_err());
        let mut bad_signatures = signatures.clone();
        bad_signatures.get_mut(&signature_hash).unwrap()["function_signature_content"] = json!("() -> Bool");
        assert!(build_exact_scalar_package_catalog(&manifest, &valid_imports, &interfaces, &bad_signatures,
            &requirements, |_| Ok(())).is_err());
    }

    #[test]
    fn exact_direct_catalog_rechecks_rows_signatures_contracts_and_scope() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = crate::Package::empty(manifest.clone());
        let hash = package.stage_function_signature(&json!({
            "parameters":[{"name":"a","type":"I64"}],"result":"I64"
        })).unwrap();
        let body = project_scalar_ir(&[("a".into(), ScalarType::I64)], ScalarType::I64,
            &json!([["return",["var","a"]]])).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        let contract = "cd".repeat(32);
        let function = crate::semantic_identity::SemanticFunction::new(&hash, ast, &contract, "x86_64", "linux").unwrap();
        let pins = vec![(function.impl_hash.clone(), contract.clone())];
        let rows = BTreeMap::from([(function.impl_hash.clone(), function.to_row().unwrap())]);
        let signatures = &package.tables["function_signatures"];
        let catalog = build_exact_scalar_call_catalog(&manifest, &rows, signatures, &pins,
            ("x86_64","linux"), |key| if key == contract { Ok(()) } else { Err(invalid("missing contract")) }).unwrap();
        assert_eq!(catalog[&pins[0]], ScalarCallSignature { parameters: vec![ScalarType::I64], result: ScalarType::I64 });
        assert!(build_exact_scalar_call_catalog(&manifest, &rows, signatures, &pins,
            ("",""), |_| Ok(())).is_err());
        assert!(build_exact_scalar_call_catalog(&manifest, &rows, signatures, &pins,
            ("x86_64","linux"), |_| Err(invalid("missing contract"))).is_err());
        let other = vec![(function.impl_hash.clone(), "ab".repeat(32))];
        assert!(build_exact_scalar_call_catalog(&manifest, &rows, signatures, &other,
            ("x86_64","linux"), |_| Ok(())).is_err());
        let mut bad = signatures.clone();
        bad.get_mut(&hash).unwrap()["function_signature_content"] = json!("() -> Bool");
        assert!(build_exact_scalar_call_catalog(&manifest, &rows, &bad, &pins,
            ("x86_64","linux"), |_| Ok(())).is_err());
        let mut bad = rows.clone();
        bad.get_mut(&function.impl_hash).unwrap()["body_hash"] = json!("ef".repeat(32));
        assert!(build_exact_scalar_call_catalog(&manifest, &bad, signatures, &pins,
            ("x86_64","linux"), |_| Ok(())).is_err());
    }

    #[test]
    fn package_requirement_resolution_rejects_ambiguous_revisions_and_slots() {
        use crate::unified_imports::{Import, ImportType};
        let reference = PackageCall {
            package_slot: "org.pkg".into(), qualified_interface: "org.pkg.io.read".into(),
            required_interface_hash: "ab".repeat(32), required_contract_hash: "cd".repeat(32),
            function_signature_hash: "ef".repeat(32),
        };
        let sig = ScalarCallSignature { parameters: vec![], result: ScalarType::I64 };
        let imports = |version: &str| vec![Import {
            library: "org.pkg".into(), kind: ImportType::NativePackage, version: Some(version.into()),
        }];
        let mut catalog = BTreeMap::from([(reference.clone(), sig.clone())]);
        for version in ["01".repeat(32), "02".repeat(32)] {
            for path in ["org.pkg::io::read", "org::pkg::io::read"] {
                assert_eq!(resolve_scalar_package_call(path, &imports(&version), &catalog).unwrap(), &reference);
            }
        }
        assert!(resolve_scalar_package_call("read", &imports(&"01".repeat(32)), &catalog).is_err());
        assert!(resolve_scalar_package_call("org.pkg.io.read", &[], &catalog).is_err());
        let mut revision = reference.clone();
        revision.required_interface_hash = "12".repeat(32);
        catalog.insert(revision.clone(), sig.clone());
        assert!(resolve_scalar_package_call("org.pkg.io.read", &imports(&"01".repeat(32)), &catalog).is_err());
        catalog.remove(&revision);
        let mut other = reference.clone();
        other.package_slot = "org".into();
        catalog.insert(other, sig);
        let mut both = imports(&"01".repeat(32));
        both.push(Import { library: "org".into(), kind: ImportType::NativePackage, version: None });
        assert!(resolve_scalar_package_call("org.pkg.io.read", &both, &catalog).is_err());
    }

    #[test]
    fn package_calls_preserve_exact_requirements_without_provider_identity() {
        let reference = PackageCall {
            package_slot: "org.pkg".into(),
            qualified_interface: "org.pkg.io.read".into(),
            required_interface_hash: "ab".repeat(32),
            required_contract_hash: "cd".repeat(32),
            function_signature_hash: "ef".repeat(32),
        };
        let signature = ScalarCallSignature {
            parameters: vec![ScalarType::I64, ScalarType::I64], result: ScalarType::I64,
        };
        let params = [("a".into(), ScalarType::I64), ("b".into(), ScalarType::I64)];
        let args = json!([["var","a"],["var","b"]]);
        let ir = |reference: &PackageCall, arguments: Value| json!([["return", {
            "package_call":reference, "arguments":arguments
        }]]);
        let original = ir(&reference, args.clone());
        let direct = BTreeMap::new();
        let packages = BTreeMap::from([(reference.clone(), signature.clone())]);
        let project = |value: &Value| project_scalar_ir_with_references(&params, ScalarType::I64, value, &direct, &packages, &BTreeMap::new());
        assert!(project_scalar_ir(&params, ScalarType::I64, &original).is_err());
        let body = project(&original).unwrap();
        assert_ne!(body.body_hash().unwrap(), project(&ir(&reference, json!([["var","b"],["var","a"]]))).unwrap().body_hash().unwrap());
        assert!(project(&ir(&reference, json!([["bool",true],["var","b"]]))).is_err());
        assert!(project(&ir(&reference, json!([["var","a"]]))).is_err());
        for field in ["required_interface_hash", "required_contract_hash", "function_signature_hash"] {
            let mut changed = serde_json::to_value(&reference).unwrap();
            changed[field] = json!("12".repeat(32));
            let changed: PackageCall = serde_json::from_value(changed).unwrap();
            let changed_ir = ir(&changed, args.clone());
            assert!(project(&changed_ir).is_err());
            let catalog = BTreeMap::from([(changed, signature.clone())]);
            let resolved = project_scalar_ir_with_references(&params, ScalarType::I64, &changed_ir, &direct, &catalog, &BTreeMap::new()).unwrap();
            assert_ne!(body.body_hash().unwrap(), resolved.body_hash().unwrap());
        }
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        for field in ["version", "snapshot_id", "selected_impl_hash"] {
            let mut bad = original.clone();
            bad[0][1]["package_call"][field] = json!("34".repeat(32));
            assert!(project(&bad).is_err());
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["value"]["reference"][field] = json!("34".repeat(32));
            assert!(encode_body(&bad).is_err());
        }
    }

    #[test]
    fn direct_calls_require_exact_resolution_and_preserve_order() {
        let implementation = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let other_contract = "ef".repeat(32);
        let signature = ScalarCallSignature { parameters: vec![ScalarType::I64, ScalarType::I64], result: ScalarType::I64 };
        let calls = BTreeMap::from([
            ((implementation.clone(), contract.clone()), signature.clone()),
            ((implementation.clone(), other_contract.clone()), signature),
        ]);
        let params = [("a".into(), ScalarType::I64), ("b".into(), ScalarType::I64)];
        let ir = |required: &str, args: Value| json!([["return", {
            "callee_impl_hash":implementation, "required_contract_hash":required, "arguments":args
        }]]);
        let args = json!([["var","a"],["var","b"]]);
        let original = ir(&contract, args.clone());
        assert!(project_scalar_ir(&params, ScalarType::I64, &original).is_err());
        let project = |value: &Value| project_scalar_ir_with_calls(&params, ScalarType::I64, value, &calls);
        let body = project(&original).unwrap();
        assert_ne!(body.body_hash().unwrap(), project(&ir(&contract, json!([["var","b"],["var","a"]]))).unwrap().body_hash().unwrap());
        assert_ne!(body.body_hash().unwrap(), project(&ir(&other_contract, args.clone())).unwrap().body_hash().unwrap());
        assert!(project(&ir(&"12".repeat(32), args)).is_err());
        assert!(project(&ir(&contract, json!([["bool",true],["var","b"]]))).is_err());
        assert!(project(&ir(&contract, json!([["var","a"]]))).is_err());
        let mut bad = original;
        bad[0][1]["alias"] = json!("replacement");
        assert!(project(&bad).is_err());
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["value"]["signature"]["parameters"][0] = json!("bool");
        assert!(encode_body(&bad).is_err());
    }

    #[test]
    fn explicit_failures_preserve_error_identity_and_complete_control_flow() {
        let project = |ir: Value| project_scalar_ir(&[("flag".into(), ScalarType::Bool)], ScalarType::I64, &ir);
        let hashes: std::collections::BTreeSet<_> = ["ArithmeticOverflow", "DivisionByZero", "InvalidInput"].iter()
            .map(|error| project(json!([["fail", error]])).unwrap().body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 3);
        let body = project(json!([["if", ["var","flag"], [["fail","InvalidInput"]], [["return",["i64",1]]]]])).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["then_branch"][0]["error"] = json!("Unknown");
        assert!(encode_body(&bad).is_err());
        assert!(project(json!([["fail","Unknown"]])).is_err());
        assert!(project(json!([["fail","InvalidInput"],["return",["i64",1]]])).is_err());
        assert!(project(json!([["if",["var","flag"],[["fail","InvalidInput"]],[]]])).is_err());
        assert!(project(json!([["if",["var","flag"],[["fail","InvalidInput"]],[["fail","DivisionByZero"]]]])).is_ok());
        assert!(project(json!([["fail","ArithmeticOverflow"]])).unwrap()
            .with_callable_form(ScalarCallableForm::OverflowOption).is_err());
    }

    #[test]
    fn callable_form_preserves_boundary_and_rejects_unsupported_option_bodies() {
        let parameters = [("a".into(), ScalarType::I64)];
        let ordinary = project_scalar_ir(&parameters, ScalarType::I64,
            &json!([["return", ["bin", "+", ["var", "a"], ["i64", 1]]]])).unwrap();
        let total = ordinary.clone().with_callable_form(ScalarCallableForm::Total).unwrap();
        let option = ordinary.clone().with_callable_form(ScalarCallableForm::OverflowOption).unwrap();
        let hashes: std::collections::BTreeSet<_> = [&ordinary, &total, &option].iter()
            .map(|body| body.body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 3);
        for body in [ordinary.clone(), total, option] {
            let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
            assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        }
        let mut ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: ordinary }).unwrap();
        assert!(ast["body"].get("callable_form").is_none());
        ast["body"]["callable_form"] = json!("ordinary");
        assert!(encode_body(&ast).is_err());
        ast["body"]["callable_form"] = json!("unsupported");
        assert!(encode_body(&ast).is_err());
        for ir in [
            json!([["return", ["bin", "/", ["var", "a"], ["i64", 1]]]]),
            json!([["let", "x", ["var", "a"]], ["return", ["var", "x"]]]),
            json!([["return", ["integer_conversion", "i64", "proof", 1, 1, ["var", "a"]]]]),
        ] {
            assert!(project_scalar_ir(&parameters, ScalarType::I64, &ir).unwrap()
                .with_callable_form(ScalarCallableForm::OverflowOption).is_err());
        }
        assert!(project_scalar_ir(&[], ScalarType::Bool, &json!([["return", ["bool", true]]])).unwrap()
            .with_callable_form(ScalarCallableForm::OverflowOption).is_err());
    }

    #[test]
    fn integer_conversion_hash_preserves_policy_and_types_not_coordinates() {
        let project = |mode: &str, line: u64, column: u64, source: Value| {
            project_scalar_ir(&[], ScalarType::U8, &json!([
                ["return", ["integer_conversion", "u8", mode, line, column, source]]
            ]))
        };
        let hashes: std::collections::BTreeSet<_> = ["proof", "runtime", "disable"].iter()
            .map(|mode| project(mode, 1, 1, json!(["i64", 256])).unwrap().body_hash().unwrap())
            .collect();
        assert_eq!(hashes.len(), 3);
        let body = project("proof", 1, 1, json!(["i64", 256])).unwrap();
        assert_eq!(body.body_hash().unwrap(),
            project("proof", 100, 25, json!(["i64", 256])).unwrap().body_hash().unwrap());
        assert_ne!(body.body_hash().unwrap(),
            project("proof", 1, 1, json!(["u64", 256])).unwrap().body_hash().unwrap());
        assert!(project("unknown", 1, 1, json!(["i64", 1])).is_err());
        assert!(project("proof", 0, 1, json!(["i64", 1])).is_err());
        assert!(project("proof", 1, 1, json!(["bool", true])).is_err());
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        let bytes = encode_body(&ast).unwrap();
        assert_eq!(decode_body(&bytes).unwrap(), ast);
        for (field, value) in [("source", json!("u64")), ("target", json!("bool")),
            ("mode", json!("unknown")), ("line", json!(1))] {
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["value"][field] = value;
            assert!(encode_body(&bad).is_err());
        }
    }

    #[test]
    fn fixed_width_integer_literals_are_exact_and_unique() {
        let cases = [
            ("i8", ScalarType::I8, json!(-128), json!(127), json!(128)),
            ("i16", ScalarType::I16, json!(-32768), json!(32767), json!(32768)),
            ("i32", ScalarType::I32, json!(i32::MIN), json!(i32::MAX), json!(2147483648_u64)),
            ("u8", ScalarType::U8, json!(0), json!(255), json!(256)),
            ("u16", ScalarType::U16, json!(0), json!(65535), json!(65536)),
            ("u32", ScalarType::U32, json!(0), json!(u32::MAX), json!(4294967296_u64)),
            ("u64", ScalarType::U64, json!(0), json!(u64::MAX), json!(-1)),
        ];
        for (tag, ty, low, high, invalid_value) in cases {
            let project = |value: Value| project_scalar_ir(&[], ty, &json!([["return", [tag, value]]]));
            let low_body = project(low.clone()).unwrap();
            let high_body = project(high.clone()).unwrap();
            assert_ne!(low_body.body_hash().unwrap(), high_body.body_hash().unwrap());
            assert!(project(invalid_value).is_err());
            assert!(project(json!(1.5)).is_err());
            assert!(project(json!("1")).is_err());
            let mut ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: high_body }).unwrap();
            let bytes = encode_body(&ast).unwrap();
            assert_eq!(decode_body(&bytes).unwrap(), ast);
            assert_eq!(ast["body"]["statements"][0]["value"]["value"], json!(high.to_string()));
            ast["body"]["statements"][0]["value"]["value"] = json!("01");
            assert!(encode_body(&ast).is_err());
        }
        for ty in [ScalarType::Bool, ScalarType::I64] {
            assert!(ty.validate_integer("1").is_err());
        }
        let max = project_scalar_ir(&[], ScalarType::U64,
            &json!([["return", ["u64", u64::MAX]]])).unwrap();
        let adjacent = project_scalar_ir(&[], ScalarType::U64,
            &json!([["return", ["u64", u64::MAX - 1]]])).unwrap();
        assert_ne!(max.body_hash().unwrap(), adjacent.body_hash().unwrap());
        assert!(project_scalar_ir(&[], ScalarType::U8,
            &json!([["return", ["bin", "+", ["u8", 1], ["u16", 1]]]])).is_err());
        assert!(project_scalar_ir(&[], ScalarType::U8,
            &json!([["return", ["bin", "+", ["u8", 1], ["u8", 2]]]])).is_ok());
    }

    #[test]
    fn checked_arithmetic_preserves_operator_order_and_nesting() {
        let project = |value: Value| project_scalar_ir(&[], ScalarType::I64,
            &json!([["return", value]]));
        let hash = |value| project(value).unwrap().body_hash().unwrap();
        let hashes: std::collections::BTreeSet<_> = ["+", "-", "*", "/"].iter()
            .map(|op| hash(json!(["bin", op, ["i64", 7], ["i64", 2]]))).collect();
        assert_eq!(hashes.len(), 4);
        assert_ne!(hash(json!(["bin", "-", ["i64", 7], ["i64", 2]])),
                   hash(json!(["bin", "-", ["i64", 2], ["i64", 7]])));
        assert_ne!(hash(json!(["bin", "+", ["bin", "+", ["i64", 1], ["i64", 2]], ["i64", 3]])),
                   hash(json!(["bin", "+", ["i64", 1], ["bin", "+", ["i64", 2], ["i64", 3]]])));
        assert!(project(json!(["bin", "+", ["bool", true], ["i64", 2]])).is_err());
        let body = project(json!(["bin", "/", ["i64", i64::MIN], ["i64", -1]])).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        let bytes = encode_body(&ast).unwrap();
        assert_eq!(decode_body(&bytes).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["value"]["left"] = json!({"kind":"bool","value":true});
        assert!(encode_body(&bad).is_err());
    }

    #[test]
    fn scalar_branches_preserve_order_scope_and_return_paths() {
        let parameters = [("flag".into(), ScalarType::Bool), ("value".into(), ScalarType::I64)];
        let project = |ir: &serde_json::Value| project_scalar_ir(&parameters, ScalarType::I64, ir);
        let mut ir = json!([
            ["if", ["var", "flag"],
                [["let", "value", ["bool", false]], ["let", "only_then", ["i64", 1]],
                    ["return", ["var", "only_then"]]],
                [["return", ["var", "value"]]]]
        ]);
        let body = project(&ir).unwrap();
        let Statement::If { then_branch, else_branch, .. } = &body.statements[0] else {
            panic!("expected an if statement");
        };
        assert_eq!(
            then_branch[2],
            Statement::Return { value: Expression::Binding { id: 3 } },
        );
        assert_eq!(
            else_branch[0],
            Statement::Return { value: Expression::Binding { id: 1 } },
        );

        ir[0].as_array_mut().unwrap().swap(2, 3);
        assert_ne!(body.body_hash().unwrap(), project(&ir).unwrap().body_hash().unwrap());

        ir[0][2] = json!([["return", ["var", "only_then"]]]);
        assert!(project(&ir).is_err());

        ir[0][2] = json!([]);
        assert!(project(&ir).is_err());
        ir.as_array_mut().unwrap().push(json!(["return", ["var", "value"]]));
        assert!(project(&ir).is_ok());

        ir[0][1] = json!(["var", "value"]);
        assert!(project(&ir).is_err());
    }

    #[test]
    fn comparisons_check_operand_types_and_preserve_order() {
        let project = |operator, left: Value, right: Value| {
            project_scalar_ir(&[], ScalarType::Bool, &json!([
                ["return", ["bin", operator, left, right]],
            ]))
        };
        let smaller = json!(["i64", -1]);
        let larger = json!(["i64", 0]);
        let forward = project("<", smaller.clone(), larger.clone()).unwrap();
        let reversed = project("<", larger, smaller.clone()).unwrap();
        assert_ne!(forward.body_hash().unwrap(), reversed.body_hash().unwrap());
        assert!(project("<", json!(["bool", false]), json!(["bool", true])).is_err());
        assert!(project("==", smaller, json!(["bool", false])).is_err());
        assert!(project("==", json!(["bool", false]), json!(["bool", true])).is_ok());
    }

    #[test]
    fn exact_layout_queries_keep_revision_identity_without_numeric_size() {
        let pin = "ab".repeat(32);
        let query = |type_hash: String| ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash };
        let layouts = |reference: &ExactLayoutQuery| BTreeMap::from([(pin.clone(), reference.clone())]);
        let project = |result: ScalarType, reference: &ExactLayoutQuery| project_scalar_ir_with_references(
            &[], result, &json!([["return", {"exact_layout_size": &pin}]]),
            &BTreeMap::new(), &BTreeMap::new(), &layouts(reference),
        );
        // Different record revisions hash differently even at an equal numeric
        // size: the query result number never enters the canonical node.
        let first = project(ScalarType::U64, &query("11".repeat(32))).unwrap();
        let second = project(ScalarType::U64, &query("22".repeat(32))).unwrap();
        assert_ne!(first.body_hash().unwrap(), second.body_hash().unwrap());
        // Renaming bindings around the query does not change identity.
        let around = |parameter: &str, local: &str| project_scalar_ir_with_references(
            &[(parameter.into(), ScalarType::I64)], ScalarType::U64,
            &json!([["let", local, ["var", parameter]], ["return", {"exact_layout_size": &pin}]]),
            &BTreeMap::new(), &BTreeMap::new(), &layouts(&query("11".repeat(32))),
        ).unwrap();
        assert_eq!(around("value", "copy").body_hash().unwrap(), around("seed", "kept").body_hash().unwrap());
        // The query result is an exact unsigned size.
        assert!(project(ScalarType::U64, &query("11".repeat(32))).is_ok());
        assert!(project(ScalarType::I64, &query("11".repeat(32))).is_err());
        // An unresolvable record pin fails closed at projection.
        assert!(project_scalar_ir_with_references(
            &[], ScalarType::U64, &json!([["return", {"exact_layout_size": &pin}]]),
            &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new(),
        ).is_err());
        assert!(project_scalar_ir_with_references(
            &[], ScalarType::U64, &json!([["return", {"exact_layout_size": "short"}]]),
            &BTreeMap::new(), &BTreeMap::new(), &layouts(&query("11".repeat(32))),
        ).is_err());
        // Codec round-trip and strict validation of the exact reference.
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: first }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind":"layout_query","reference":{"kind":"size","type_hash":"11".repeat(32)}}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        for (field, value) in [("type_hash", json!("zz")), ("kind", json!("alignment")), ("extra", json!(1))] {
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["value"]["reference"][field] = value;
            assert!(encode_body(&bad).is_err());
        }
    }

    #[test]
    fn exact_layout_query_catalog_resolves_authorized_rows_fail_closed() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = crate::Package::empty(manifest.clone());
        let wide = package.stage_structure(&serde_json::from_value(json!({
            "name": "records.Wide", "parents": [], "copy_policy": "forbidden",
            "fields": [{"name": "value", "type": "I64"}],
        })).unwrap()).unwrap();
        let split = package.stage_structure(&serde_json::from_value(json!({
            "name": "records.Split", "parents": [], "copy_policy": "forbidden",
            "fields": [{"name": "low", "type": "I32"}, {"name": "high", "type": "I32"}],
        })).unwrap()).unwrap();
        // Both revisions carry the same numeric size under distinct identities.
        let graph = crate::Graph::from_package(&package).unwrap();
        let structures = &package.tables["structures"];
        let wide_hash = structures[&wide]["type_hash"].as_str().unwrap().to_owned();
        let split_hash = structures[&split]["type_hash"].as_str().unwrap().to_owned();
        assert_ne!(wide_hash, split_hash);
        assert_eq!(graph.c_structure_layout(&wide_hash).unwrap().size, 8);
        assert_eq!(graph.c_structure_layout(&split_hash).unwrap().size, 8);
        let catalog = build_exact_layout_query_catalog(structures, &[wide.clone(), split.clone()],
            |_| Ok(())).unwrap();
        assert_eq!(catalog[&wide], ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash: wide_hash });
        assert_eq!(catalog[&split], ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash: split_hash });
        let mut enum_records = structures.clone();
        enum_records.insert("ff".repeat(32), json!({"type_hash": "aa".repeat(32),
            "canonical_declaration": {"name": "records.Choice", "parents": [], "copy_policy": "forbidden",
                "fields": [], "variants": [{"name": "Some", "payload": ["I64"]}]}}));
        for (rows, records) in [
            (structures.clone(), vec!["ee".repeat(32)]),
            (enum_records, vec!["ff".repeat(32)]),
            (structures.clone(), vec!["short".to_owned()]),
            (structures.clone(), vec!["12".repeat(32)]),
        ] {
            assert!(build_exact_layout_query_catalog(&rows, &records, |_| Ok(())).is_err(),
                "{records:?}");
        }
        let mut tampered = structures.clone();
        tampered.get_mut(&wide).unwrap()["type_hash"] = json!("zz".repeat(32));
        assert!(build_exact_layout_query_catalog(&tampered, &[wide.clone()], |_| Ok(())).is_err());
        assert!(build_exact_layout_query_catalog(structures, &[wide.clone()],
            |_| Err(invalid("unadmitted record revision"))).is_err());
    }
}


/// Strict version envelope for the currently supported subset. This is not
/// the production wire profile; unsupported versions and bodies fail closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstEnvelope {
    pub encoding_version: u32,
    pub body: ScalarBody,
}

impl AstEnvelope {
    pub fn validate(&self) -> Result<()> {
        check_encoding_version(self.encoding_version)?;
        self.body.validate()
    }

    /// Parse and validate a scalar envelope prior to canonical encoding.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let value: Self = serde_json::from_slice(bytes)?;
        value.validate()?;
        Ok(value)
    }
}

/// A direct implementation reference is never substituted by a name lookup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectCall {
    pub impl_hash: String,
    pub required_contract_hash: String,
}
impl DirectCall {
    pub fn validate(&self) -> Result<()> {
        crate::check_hash(&self.impl_hash)?;
        crate::check_hash(&self.required_contract_hash)
    }
}

#[cfg(test)]
mod reference_and_encoding_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exact_reference_excludes_provider_selection() {
        let reference = PackageCall {
            package_slot: "org.pkg".into(),
            qualified_interface: "org.pkg.io.read".into(),
            required_interface_hash: "ab".repeat(32),
            required_contract_hash: "cd".repeat(32),
            function_signature_hash: "ef".repeat(32),
        };
        reference.validate().unwrap();
        let mut row = serde_json::to_value(&reference).unwrap();
        row["version"] = json!("01".repeat(32));
        assert!(serde_json::from_value::<PackageCall>(row).is_err());
        let mut bad = reference.clone();
        bad.qualified_interface = "other.io.read".into();
        assert!(bad.validate().is_err());
        let direct = DirectCall { impl_hash: "ab".repeat(32), required_contract_hash: "cd".repeat(32) };
        direct.validate().unwrap();
        let mut row = serde_json::to_value(&direct).unwrap();
        row["name"] = json!("replacement");
        assert!(serde_json::from_value::<DirectCall>(row).is_err());
    }

    #[test]
    fn envelope_rejects_unknown_versions_and_fields() {
        let body = ScalarBody::normalize(&[], ScalarType::Bool,
            &[AuthoredStatement::Return(AuthoredExpression::Bool(true))]).unwrap();
        let envelope = AstEnvelope { encoding_version: 1, body };
        let mut value = serde_json::to_value(&envelope).unwrap();
        assert_eq!(AstEnvelope::decode(&serde_json::to_vec(&value).unwrap()).unwrap(), envelope);
        value["encoding_version"] = json!(2);
        assert!(AstEnvelope::decode(&serde_json::to_vec(&value).unwrap()).is_err());
        value["encoding_version"] = json!(1);
        value["unknown"] = json!(true);
        assert!(AstEnvelope::decode(&serde_json::to_vec(&value).unwrap()).is_err());
    }

    #[test]
    fn body_codec_rejects_alternate_bytes_and_duplicate_keys() {
        let canonical = br#"{"body":{"parameters":[],"result":"bool","statements":[{"kind":"return","value":{"kind":"bool","value":true}}]},"encoding_version":1}"#;
        let ast = decode_body(canonical).unwrap();
        assert_eq!(encode_body(&ast).unwrap(), canonical);
        assert!(decode_body(&serde_json::to_vec_pretty(&ast).unwrap()).is_err());

        let mut duplicate = b"{\"encoding_version\":1,".to_vec();
        duplicate.extend_from_slice(&canonical[1..]);
        assert!(decode_body(&duplicate).is_err());
    }
}
