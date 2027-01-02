//! Experimental projection of the authored native record fragment into the
//! canonical AST.
//!
//! The fragment covers the record constructs the native frontend authors —
//! exact record literals, field access chains and dot-method calls with an
//! explicit receiver — inside braced bodies of immutable let bindings and
//! explicit returns. The projection resolves every record revision, member
//! type and receiver role through the authorized record and method catalogs;
//! it never trusts a spelling. Aggregates without an exact revision, generic
//! records, resource-record literals, unknown members, receiver revision or
//! ownership-role mismatches and borrows of nested record places fail closed.
//! Other native constructs (loops, closures, resource acquisition, floats,
//! borrows outside receiver operands) are later increments and fail closed.
//!
//! This adapter is a projection, not production authoring: it does not
//! replace the package, contract and edition admission of the historical
//! frontend, and production graph admission of the new nodes remains open.

use super::{native, validation, Package, Result};
use llmlang_spg::canonical_ast::{
    self as canonical, BodyType, ExactRecordRevision, ScalarRecordCatalog, ScalarType,
};
use llmlang_spg::structure::ReceiverMode;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{spanned::Spanned, Expr, Lit, Stmt, UnOp};

fn diagnostic(span: proc_macro2::Span, message: impl std::fmt::Display) -> super::ServerError {
    let start = span.start();
    validation(format!(
        "record body line {}, column {}: {message}",
        start.line,
        start.column + 1
    ))
}

/// The authored spelling `record::<package>::<Type>` as a qualified name.
/// Generic arguments make the reference non-exact and fail closed.
fn named_path(path: &syn::Path) -> Option<String> {
    let first = path.segments.first()?;
    if first.ident != "record"
        || path.leading_colon.is_some()
        || path.segments.len() < 3
        || path.segments.iter().any(|segment| !segment.arguments.is_empty())
    {
        return None;
    }
    Some(
        path.segments
            .iter()
            .skip(1)
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("."),
    )
}

fn unparenthesized(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(wrapped) => unparenthesized(&wrapped.expr),
        Expr::Group(wrapped) => unparenthesized(&wrapped.expr),
        expr => expr,
    }
}

/// The value shape of a fragment expression while lowering. Floats are a
/// later increment and never occur here.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ValueType {
    Scalar(ScalarType),
    Record { pin: String, type_hash: String },
}

impl ValueType {
    fn body_type(self) -> BodyType {
        match self {
            ValueType::Scalar(ty) => BodyType::Scalar(ty),
            ValueType::Record { type_hash, .. } => BodyType::Record(type_hash),
        }
    }
}

/// The authorized record and method resolution plus the lexical state of one
/// body lowering.
struct Lower<'a> {
    package: &'a Package,
    catalog: &'a native::Catalog,
    scope: native::Target<'a>,
    records: &'a ScalarRecordCatalog,
    by_type: BTreeMap<&'a str, &'a ExactRecordRevision>,
    names: BTreeMap<String, Vec<String>>,
    types: BTreeMap<String, ValueType>,
    modes: BTreeMap<String, ReceiverMode>,
    method_pins: BTreeSet<(String, String)>,
}

impl<'a> Lower<'a> {
    fn member(&self, type_hash: &str, field: &str) -> Result<ValueType> {
        let revision = self.by_type.get(type_hash).copied()
            .ok_or_else(|| validation(format!("unresolved exact record revision {type_hash}")))?;
        let member = revision.members.iter().find(|member| member.name == field)
            .ok_or_else(|| validation(format!("unknown record member {field}")))?;
        match &member.ty {
            BodyType::Scalar(ty) => Ok(ValueType::Scalar(*ty)),
            BodyType::Record(nested) => {
                let Some((pin, _)) = self.records.iter()
                    .find(|(_, revision)| revision.type_hash == *nested)
                else {
                    return Err(validation("unresolved nested exact record revision"));
                };
                Ok(ValueType::Record { pin: pin.clone(), type_hash: nested.clone() })
            }
            _ => Err(validation(format!(
                "record member {} is outside the record fragment",
                member.name
            ))),
        }
    }

    /// Resolve one authored qualified record name to its exact pin. Multiple
    /// staged revisions under one name are ambiguous and fail closed.
    fn resolve_name(&self, name: &str) -> Result<String> {
        match self.names.get(name).map(Vec::as_slice) {
            Some([pin]) => Ok(pin.clone()),
            _ => Err(validation(format!(
                "authored record {name} does not resolve to one exact revision"
            ))),
        }
    }

    /// The authored receiver operand's record revision and ownership role.
    /// The frontend roles mirror the historical dot-call inference: an owned
    /// place or value, shared and exclusive borrows of a local, and a
    /// dereferenced borrow, which reads as the owned place. Nested record
    /// places fail closed in this fragment — the library projection admits
    /// field-access receivers, and the adapter's owned and borrowed nested
    /// forms are a later increment.
    fn receiver_shape(&self, expr: &Expr) -> Result<(Value, String, ReceiverMode)> {
        match unparenthesized(expr) {
            Expr::Path(path) if path.qself.is_none() && path.path.get_ident().is_some() => {
                let name = path.path.get_ident().unwrap().to_string();
                let Some(ValueType::Record { pin, .. }) = self.types.get(&name) else {
                    return Err(diagnostic(expr.span(),
                        "operation requires a known record receiver type"));
                };
                let mode = self.modes.get(&name).copied().unwrap_or(ReceiverMode::Owned);
                Ok((json!(["var", name]), pin.clone(), mode))
            }
            Expr::Reference(reference) => {
                let (operand, pin, mode) = self.receiver_shape(&reference.expr)?;
                if mode != ReceiverMode::Owned || !operand.is_array() {
                    return Err(diagnostic(expr.span(),
                        "receiver borrows of borrows and of nested record places are outside the record fragment"));
                }
                let borrowed = if reference.mutability.is_some() {
                    ReceiverMode::Exclusive
                } else {
                    ReceiverMode::Shared
                };
                Ok((operand, pin, borrowed))
            }
            Expr::Unary(unary) if matches!(unary.op, UnOp::Deref(_)) => {
                let (_, pin, mode) = self.receiver_shape(&unary.expr)?;
                if mode == ReceiverMode::Owned {
                    return Err(diagnostic(expr.span(),
                        "a dereferenced owned receiver has no borrow to release"));
                }
                let Expr::Path(path) = unparenthesized(&unary.expr) else {
                    return Err(diagnostic(expr.span(),
                        "borrows of nested record places are outside the record fragment"));
                };
                let Some(name) = path.path.get_ident() else {
                    return Err(diagnostic(expr.span(),
                        "borrows of nested record places are outside the record fragment"));
                };
                Ok((json!(["var", name.to_string()]), pin, ReceiverMode::Owned))
            }
            Expr::Field(_) => Err(diagnostic(expr.span(),
                "nested record receiver places are outside the record fragment")),
            _ => Err(diagnostic(expr.span(),
                "operation requires a known record receiver type")),
        }
    }

    fn method_call(&mut self, method: &syn::ExprMethodCall) -> Result<(Value, ValueType)> {
        if method.turbofish.is_some() {
            return Err(diagnostic(method.span(),
                "associated operations use concrete argument types"));
        }
        let (receiver, pin, authored_mode) = self.receiver_shape(&method.receiver)?;
        let record = self.package.tables["structures"][&pin]["canonical_declaration"]["name"]
            .as_str()
            .ok_or_else(|| validation(format!("missing record declaration name {pin}")))?
            .to_owned();
        let name = format!("{}.{}", record, method.method);
        let binding = self.catalog.get(&name)
            .filter(|binding| binding.associated)
            .ok_or_else(|| validation(format!("no selected associated operation {name}")))?;
        let implementation = if !self.scope.0.is_empty() && !self.scope.1.is_empty() {
            binding.select(self.scope, &self.package.tables["functions"])?.1.to_owned()
        } else {
            binding.implementations.values().flat_map(|os| os.values())
                .next()
                .ok_or_else(|| validation(format!("no selected provider for {name}")))?
                .clone()
        };
        let required = binding.pin.required_contract_hash.clone();
        self.method_pins.insert((implementation.clone(), required.clone()));
        let arguments = method.args.iter()
            .map(|argument| self.expr(argument).map(|(ir, _)| ir))
            .collect::<Result<Vec<_>>>()?;
        Ok((
            json!({"method_call": {"receiver": receiver, "receiver_mode": authored_mode,
                "reference": {"impl_hash": implementation, "required_contract_hash": required},
                "arguments": arguments}}),
            self.method_result(&implementation)?,
        ))
    }

    /// The resolved implementation's own result kind, read from its exact
    /// signature row exactly like the historical dot-call desugaring.
    fn method_result(&self, implementation: &str) -> Result<ValueType> {
        let row = self.package.tables["functions"].get(implementation)
            .ok_or_else(|| validation("missing associated provider row"))?;
        let signature = self.package.function_signature(row).map_err(validation)?;
        signature_value(&signature.typed["result"], self.records)
    }

    /// One typed fixed-width integer literal. An explicit suffix is
    /// required; unsuffixed literals are a later increment. A signed token
    /// prefixes the minus before range validation.
    fn integer_literal(
        span: proc_macro2::Span,
        signed: bool,
        token: &syn::LitInt,
    ) -> Result<(Value, ValueType)> {
        let digits = token.to_string();
        // The suffix is the trailing alphabetic run; decimal digits and
        // separators belong to the magnitude. Non-decimal spellings leave a
        // malformed suffix and fail closed.
        let Some(split) = digits.find(|character: char|
            !(character.is_ascii_digit() || character == '_')) else {
            return Err(diagnostic(span,
                "integer literals in record bodies require an explicit suffix"));
        };
        let (magnitude, suffix) = (digits[..split].to_owned(), digits[split..].replace('_', ""));
        let ty = serde_json::from_value::<ScalarType>(json!(suffix.to_lowercase()))
            .map_err(|_| diagnostic(span, "unsupported integer literal suffix"))?;
        let normalized = if signed {
            format!("-{}", magnitude.replace('_', ""))
        } else {
            magnitude.replace('_', "")
        };
        ty.validate_integer(&normalized).map_err(validation)?;
        if ty == ScalarType::I64 {
            let number: i64 = normalized.parse().map_err(validation)?;
            Ok((json!(["i64", number]), ValueType::Scalar(ty)))
        } else {
            Ok((json!(["integer", suffix.to_lowercase(), normalized]), ValueType::Scalar(ty)))
        }
    }

    fn expr(&mut self, expr: &Expr) -> Result<(Value, ValueType)> {
        match unparenthesized(expr) {
            Expr::Struct(record) if record.qself.is_none() => {
                let Some(name) = named_path(&record.path) else {
                    return Err(diagnostic(expr.span(), "unsupported record literal path"));
                };
                if record.rest.is_some() {
                    return Err(diagnostic(expr.span(),
                        "record construction requires explicit initialization of every member"));
                }
                let pin = self.resolve_name(&name)?;
                let revision = self.records.get(&pin)
                    .ok_or_else(|| validation("unresolved exact record revision"))?;
                if !revision.constructible {
                    return Err(diagnostic(expr.span(),
                        "resource record construction requires resource acquisition"));
                }
                let mut fields = Vec::new();
                let mut initialized = BTreeSet::new();
                for field in &record.fields {
                    let syn::Member::Named(member) = &field.member else {
                        return Err(diagnostic(expr.span(),
                            "record constructors require named members"));
                    };
                    let member = member.to_string();
                    if !initialized.insert(member.clone()) {
                        return Err(diagnostic(field.span(), "duplicate record initializer"));
                    }
                    let expected = self.member(&revision.type_hash, &member)?;
                    let (value, actual) = self.expr(&field.expr)?;
                    if actual != expected {
                        return Err(diagnostic(field.span(), "record initializer type mismatch"));
                    }
                    fields.push(json!([member, value]));
                }
                for member in &revision.members {
                    if !initialized.contains(&member.name) {
                        return Err(diagnostic(expr.span(),
                            format!("missing record initializer {}", member.name)));
                    }
                }
                let type_hash = revision.type_hash.clone();
                Ok((
                    json!({"record_literal": pin, "fields": fields}),
                    ValueType::Record { pin, type_hash },
                ))
            }
            Expr::Field(field) => {
                let syn::Member::Named(member) = &field.member else {
                    return Err(diagnostic(expr.span(), "record access requires named members"));
                };
                let (base, base_type) = self.expr(&field.base)?;
                let ValueType::Record { type_hash, .. } = base_type else {
                    return Err(diagnostic(expr.span(),
                        "field access requires an exact record base"));
                };
                let name = member.to_string();
                let value = self.member(&type_hash, &name)?;
                Ok((json!({"field_access": base, "field": name}), value))
            }
            Expr::MethodCall(method) => self.method_call(method),
            Expr::Path(path) if path.qself.is_none() => {
                let Some(name) = path.path.get_ident() else {
                    return Err(diagnostic(expr.span(), "unsupported record fragment path"));
                };
                let name = name.to_string();
                let Some(value) = self.types.get(&name).cloned() else {
                    return Err(diagnostic(expr.span(), "unresolved local reference"));
                };
                Ok((json!(["var", name]), value))
            }
            Expr::Lit(syn::ExprLit { lit: Lit::Bool(value), .. }) => {
                Ok((json!(["bool", value.value()]), ValueType::Scalar(ScalarType::Bool)))
            }
            Expr::Lit(syn::ExprLit { lit: Lit::Int(value), .. }) => {
                Self::integer_literal(expr.span(), false, value)
            }
            Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_)) => {
                let Expr::Lit(syn::ExprLit { lit: Lit::Int(value), .. }) = unary.expr.as_ref()
                else {
                    return Err(diagnostic(expr.span(), "unsupported negated expression"));
                };
                Self::integer_literal(expr.span(), true, value)
            }
            _ => Err(diagnostic(expr.span(),
                "expression outside the admitted record fragment")),
        }
    }
}

/// Collect the authored qualified record names of one statement tree.
fn collect_record_names(statement: &Stmt, names: &mut BTreeSet<String>) {
    fn walk_expr(expr: &Expr, names: &mut BTreeSet<String>) {
        match unparenthesized(expr) {
            Expr::Struct(record) if record.qself.is_none() => {
                if let Some(name) = named_path(&record.path) {
                    names.insert(name);
                }
                for field in &record.fields {
                    walk_expr(&field.expr, names);
                }
            }
            Expr::Field(field) => walk_expr(&field.base, names),
            Expr::MethodCall(method) => {
                walk_expr(&method.receiver, names);
                method.args.iter().for_each(|argument| walk_expr(argument, names));
            }
            Expr::Unary(unary) => walk_expr(&unary.expr, names),
            Expr::Reference(reference) => walk_expr(&reference.expr, names),
            _ => {}
        }
    }
    match statement {
        Stmt::Local(local) => {
            if let Some(initializer) = &local.init {
                walk_expr(&initializer.expr, names);
            }
        }
        Stmt::Expr(expr, _) => walk_expr(expr, names),
        _ => {}
    }
}

fn collect_signature_pins(kind: &Value, pins: &mut BTreeSet<String>) {
    match kind {
        Value::Object(fields) => {
            if let Some(pin) = fields.get("struct_impl_hash").and_then(Value::as_str) {
                pins.insert(pin.to_owned());
            }
            fields.values().for_each(|value| collect_signature_pins(value, pins));
        }
        Value::Array(items) => items.iter().for_each(|item| collect_signature_pins(item, pins)),
        _ => {}
    }
}

/// Map one common typed-signature kind to the fragment value shape. Record
/// borrows keep their exact record type; floats fail closed as a later
/// increment.
fn signature_value(kind: &Value, records: &ScalarRecordCatalog) -> Result<ValueType> {
    if let Some(name) = kind.as_str() {
        let ty = serde_json::from_value::<ScalarType>(json!(name.to_lowercase()))
            .map_err(|_| validation("unsupported record fragment signature type"))?;
        return Ok(ValueType::Scalar(ty));
    }
    if let Some(pin) = kind.get("struct_impl_hash").and_then(Value::as_str) {
        let revision = records.get(pin)
            .ok_or_else(|| validation("unresolved exact record signature revision"))?;
        return Ok(ValueType::Record { pin: pin.to_owned(), type_hash: revision.type_hash.clone() });
    }
    if let Some(inner) = kind.get("borrow")
        .and_then(|_| kind.get("type"))
        .and_then(|kind| kind.get("struct_impl_hash"))
        .and_then(Value::as_str)
    {
        let revision = records.get(inner)
            .ok_or_else(|| validation("unresolved exact record borrow revision"))?;
        return Ok(ValueType::Record { pin: inner.to_owned(), type_hash: revision.type_hash.clone() });
    }
    Err(validation("unsupported record fragment signature type"))
}

/// Project one authored native record body. The package supplies the exact
/// structure revisions; the interface catalog resolves associated operations;
/// the callbacks authorize record revisions and the required contracts in
/// their owning graphs. The stored body and its identity remain the authored
/// source; this projection is the experimental canonical view.
pub(super) fn project_record_source(
    package: &Package,
    catalog: &native::Catalog,
    scope: native::Target<'_>,
    signature: llmlang_spg::FunctionSignature,
    source: &str,
    admitted_record: impl FnMut(&ExactRecordRevision) -> llmlang_spg::Result<()>,
    admitted_contract: impl FnMut(&str) -> llmlang_spg::Result<()>,
) -> Result<canonical::ScalarBody> {
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return Err(validation("record bodies require the callable-effects edition"));
    }
    let syntax: syn::Block = syn::parse_str(source)
        .map_err(|error| diagnostic(error.span(), error))?;
    // Authored record references resolve against the candidate's own
    // structure rows; two revisions under one name are ambiguous.
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (pin, row) in &package.tables["structures"] {
        if let Some(name) = row["canonical_declaration"]["name"].as_str() {
            names.entry(name.to_owned()).or_default().push(pin.clone());
        }
    }
    let mut authored = BTreeSet::new();
    for statement in &syntax.stmts {
        collect_record_names(statement, &mut authored);
    }
    let mut pins = BTreeSet::new();
    for name in &authored {
        match names.get(name).map(Vec::as_slice) {
            Some([pin]) => {
                pins.insert(pin.clone());
            }
            _ => {
                return Err(validation(format!(
                    "authored record {name} does not resolve to one exact revision"
                )));
            }
        }
    }
    collect_signature_pins(&signature.typed, &mut pins);
    let pins: Vec<String> = pins.into_iter().collect();
    let records = canonical::build_exact_record_catalog(
        &package.tables["structures"], &pins, admitted_record,
    ).map_err(validation)?;
    let by_type: BTreeMap<&str, &ExactRecordRevision> = records.values()
        .map(|revision| (revision.type_hash.as_str(), revision))
        .collect();
    if by_type.len() != records.len() {
        return Err(validation("ambiguous exact record revision type hash"));
    }

    let mut types = BTreeMap::new();
    let mut modes = BTreeMap::new();
    for parameter in signature.typed["parameters"].as_array()
        .ok_or_else(|| validation("missing signature parameters"))?
    {
        let name = parameter["name"].as_str()
            .ok_or_else(|| validation("missing signature parameter name"))?;
        let value = signature_value(&parameter["type"], &records)?;
        if let ValueType::Record { .. } = &value {
            let mode = match parameter["type"].get("borrow").and_then(Value::as_str) {
                Some("shared") => ReceiverMode::Shared,
                Some("exclusive") => ReceiverMode::Exclusive,
                Some(_) => return Err(validation("unsupported record borrow mode")),
                None => ReceiverMode::Owned,
            };
            modes.insert(name.to_owned(), mode);
        }
        types.insert(name.to_owned(), value);
    }
    let result = signature_value(&signature.typed["result"], &records)?;

    let mut lower = Lower {
        package,
        catalog,
        scope,
        records: &records,
        by_type,
        names,
        types,
        modes,
        method_pins: BTreeSet::new(),
    };
    let mut statements = Vec::new();
    for statement in &syntax.stmts {
        statements.push(match statement {
            Stmt::Local(local) => {
                let syn::Pat::Ident(binding) = &local.pat else {
                    return Err(diagnostic(local.span(), "record bodies bind immutable names"));
                };
                if binding.by_ref.is_some() || binding.subpat.is_some() {
                    return Err(diagnostic(local.span(),
                        "record bodies bind plain immutable names"));
                }
                let Some(initializer) = &local.init else {
                    return Err(diagnostic(local.span(), "binding requires an initializer"));
                };
                if initializer.diverge.is_some() {
                    return Err(diagnostic(local.span(), "unsupported binding form"));
                }
                let (value, ty) = lower.expr(&initializer.expr)?;
                let name = binding.ident.to_string();
                if let ValueType::Record { .. } = &ty {
                    lower.modes.insert(name.clone(), ReceiverMode::Owned);
                }
                lower.types.insert(name.clone(), ty);
                json!(["let", name, value])
            }
            Stmt::Expr(Expr::Return(returned), _) => {
                let returned = returned.expr.as_ref()
                    .ok_or_else(|| diagnostic(statement.span(), "return requires a value"))?;
                let (value, _) = lower.expr(returned)?;
                json!(["return", value])
            }
            _ => return Err(diagnostic(statement.span(),
                "statement outside the admitted record fragment")),
        });
    }
    let method_pins: Vec<(String, String)> = lower.method_pins.iter().cloned().collect();
    let methods = canonical::build_exact_method_call_catalog(
        &package.manifest,
        &package.tables["functions"],
        &package.tables["function_signatures"],
        &package.tables["structures"],
        &method_pins,
        scope,
        admitted_contract,
    ).map_err(validation)?;

    let parameters = signature.typed["parameters"].as_array()
        .expect("canonical parameters")
        .iter()
        .map(|parameter| {
            let name = parameter["name"].as_str().expect("canonical parameter name");
            let value = signature_value(&parameter["type"], &records)?;
            Ok((name.to_owned(), value.body_type()))
        })
        .collect::<Result<Vec<_>>>()?;
    canonical::project_record_ir(
        &parameters, result.body_type(), &json!(statements), &records, &methods,
    ).map_err(validation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::{InterfaceBinding, InterfacePin};
    use llmlang_spg::semantic_identity::SemanticFunction;
    use serde_json::json;
    use std::collections::BTreeMap;

    const CONTRACT: &str = "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd";

    struct Fixture {
        package: Package,
        catalog: native::Catalog,
        signature: llmlang_spg::FunctionSignature,
    }

    fn fixture() -> Fixture {
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let point = package.stage_structure(&serde_json::from_value(json!({
            "name": "example.Point", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "x", "type": "U64"}, {"name": "y", "type": "U64"}],
        })).unwrap()).unwrap();
        let typed = json!({
            "parameters": [
                {"name": "self", "type": {"borrow": "shared",
                    "type": {"struct_impl_hash": point}}},
                {"name": "delta", "type": "U64"}],
            "result": "U64",
        });
        let signature = package.stage_function_signature(&typed).unwrap();
        let ast = serde_json::to_value(llmlang_spg::canonical_ast::AstEnvelope {
            encoding_version: 1,
            body: llmlang_spg::canonical_ast::ScalarBody::normalize(
                &[("delta".into(), llmlang_spg::canonical_ast::BodyType::Scalar(
                    llmlang_spg::canonical_ast::ScalarType::U64))],
                llmlang_spg::canonical_ast::BodyType::Scalar(
                    llmlang_spg::canonical_ast::ScalarType::U64),
                &[llmlang_spg::canonical_ast::AuthoredStatement::Return(
                    llmlang_spg::canonical_ast::AuthoredExpression::Name("delta".into()))],
            ).unwrap(),
        }).unwrap();
        let function = SemanticFunction::new(&signature, ast, CONTRACT, "", "").unwrap();
        package.tables.get_mut("functions").unwrap()
            .insert(function.impl_hash.clone(), function.to_row().unwrap());
        let catalog = BTreeMap::from([("example.Point.shift".to_owned(), InterfaceBinding {
            associated: true,
            pin: InterfacePin {
                name: "example.Point.shift".into(),
                version_hash: "binding-version".into(),
                interface_hash: "interface".into(),
                required_contract_hash: CONTRACT.into(),
            },
            version: "1".into(),
            implementations: BTreeMap::from([
                ("".into(), BTreeMap::from([("".into(), function.impl_hash.clone())])),
            ]),
        })]);
        Fixture { package, catalog, signature: llmlang_spg::FunctionSignature { typed } }
    }

    fn project(fixture: &Fixture, source: &str) -> Result<canonical::ScalarBody> {
        project_record_source(
            &fixture.package, &fixture.catalog, ("", ""), fixture.signature.clone(),
            source, |_| Ok(()), |_| Ok(()),
        )
    }

    #[test]
    fn record_source_projects_literals_access_and_receiver_calls() {
        use llmlang_spg::canonical_ast::{Expression, Statement};
        let fixture = fixture();
        let source = "{ let p = record::example::Point { x: 1u64, y: 2u64 }; \
            let w = p.x; return p.shift(w); }";
        let body = project(&fixture, source).unwrap();
        let [Statement::Let { initializer: Expression::RecordLiteral { fields, .. }, .. },
            Statement::Let { initializer: Expression::FieldAccess { field, .. }, .. },
            Statement::Return { value: Expression::MethodCall { receiver_mode, .. } }] =
            body.statements.as_slice() else {
            panic!("expected the record fragment nodes");
        };
        assert_eq!(fields.len(), 2);
        assert_eq!([fields[0].name.as_str(), fields[1].name.as_str()], ["x", "y"]);
        assert_eq!(field, "x");
        assert_eq!(*receiver_mode, ReceiverMode::Owned);

        // Renaming the receiver local preserves BodyHash; the authored member
        // order and the receiver role are identity.
        let renamed = project(&fixture, "{ let q = record::example::Point { x: 1u64, y: 2u64 }; \
            let w = q.x; return q.shift(w); }").unwrap();
        assert_eq!(body.body_hash().unwrap(), renamed.body_hash().unwrap());
        let permuted = project(&fixture, "{ let p = record::example::Point { y: 2u64, x: 1u64 }; \
            let w = p.x; return p.shift(w); }").unwrap();
        assert_ne!(body.body_hash().unwrap(), permuted.body_hash().unwrap());
        let borrowed = project(&fixture, "{ let p = record::example::Point { x: 1u64, y: 2u64 }; \
            let w = p.x; return (&p).shift(w); }").unwrap();
        assert_ne!(body.body_hash().unwrap(), borrowed.body_hash().unwrap());
        let Statement::Return { value: Expression::MethodCall { receiver_mode, .. } } =
            &borrowed.statements[2] else {
            panic!("expected the borrowed receiver call");
        };
        assert_eq!(*receiver_mode, ReceiverMode::Shared);
    }

    #[test]
    fn record_source_fails_closed_on_unauthorized_or_mismatched_forms() {
        let fixture = fixture();
        let literal = "record::example::Point { x: 1u64, y: 2u64 }";
        // A literal member set that does not match the declaration fails
        // closed: missing, extra and duplicate members.
        assert!(project(&fixture, "{ let p = record::example::Point { x: 1u64 }; \
            return p.x; }").is_err());
        assert!(project(&fixture, "{ let p = record::example::Point \
            { x: 1u64, y: 2u64, z: 3u64 }; return p.x; }").is_err());
        assert!(project(&fixture, "{ let p = record::example::Point \
            { x: 1u64, x: 2u64 }; return p.x; }").is_err());
        // Unknown members and unresolved pins fail closed.
        assert!(project(&fixture, "{ let p = record::example::Point { x: 1u64, y: 2u64 }; \
            return p.z; }").is_err());
        assert!(project(&fixture, "{ let p = record::example::Missing { x: 1u64 }; \
            return p.x; }").is_err());
        // Mutated member values and borrowed nested places fail closed.
        assert!(project(&fixture, "{ let p = record::example::Point { x: 1u64, y: 2u64 }; \
            return (&mut p.x).shift(1u64); }").is_err());
        // Statements and expressions outside the fragment fail closed.
        assert!(project(&fixture, "{ let p = record::example::Point { x: 1u64, y: 2u64 }; \
            if true { return p.x; } return p.y; }").is_err());
        assert!(project(&fixture, "{ let p = record::example::Point { x: 1u64, y: 2u64 }; \
            return p.x + 1u64; }").is_err());
        assert!(project(&fixture, "{ let p = record::example::Point { x: 1u64, y: 2u64 }; \
            let w = p.x; return p.shift(w + 1u64); }").is_err());
        // An unadmitted record revision fails closed through the callback.
        let unadmitted = project_record_source(
            &fixture.package, &fixture.catalog, ("", ""), fixture.signature.clone(),
            &format!("{{ let p = {literal}; return p.x; }}"),
            |_| Err(llmlang_spg::Error::Invalid("unadmitted record revision".into())),
            |_| Ok(()),
        );
        assert!(unadmitted.is_err());
    }
}
