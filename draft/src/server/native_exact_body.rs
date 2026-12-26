//! Lower logical fields of admitted exact-layout records.

use super::{native, native_record, obligations::{ResolvedBinding, ResolvedCall}, state_verification::ExactConstruction,
            validation, Package, Result};
use llmlang_spg::{
    structure::{CopyPolicy, Declaration, MemberType},
    structure_layout::{ByteOrder, ExactLayout},
    Graph, Row, EXACT_LAYOUTS_LANGUAGE_VERSION,
};
use quote::{format_ident, quote};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use syn::ext::IdentExt;
use syn::{parse_quote, Block, Expr, ExprField, ExprStruct, Ident, Member, Pat, Stmt, UnOp};
#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
#[path = "native_exact_body/hosted_byte_view.rs"]
mod hosted_byte_view;
#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
#[path = "native_exact_body/hosted_decimal.rs"]
mod hosted_decimal;
#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
#[path = "native_exact_body/hosted_transfer.rs"]
mod hosted_transfer;
#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
#[path = "native_exact_body/hosted_report.rs"]
pub(super) mod hosted_report;
#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
pub(super) use hosted_transfer::HostedTransfer;

#[derive(Clone)]
struct Record<'a> {
    declaration: Declaration,
    layout: &'a ExactLayout,
}

#[derive(Clone)]
struct Place<'a> {
    record: Record<'a>,
    writable: bool,
    origin: RecordOrigin,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RecordOrigin {
    Owned,
    Borrowed,
    ParentSubobject,
    LocalParentBorrow,
}

#[derive(Clone)]
enum Kind<'a> {
    Scalar(String),
    ScalarReference { kind: String, exclusive: bool },
    Record(Place<'a>),
}

impl Kind<'_> {
    fn reject_parent_value(&self) -> Result<()> {
        if matches!(self, Self::Record(place)
            if matches!(place.origin, RecordOrigin::ParentSubobject | RecordOrigin::LocalParentBorrow))
        {
            return Err(validation("a parent subobject cannot be used as an independent record value"));
        }
        Ok(())
    }

    fn check(&self, expected: &Self) -> Result<()> {
        self.reject_parent_value()?;
        let matches = match (self, expected) {
            (Self::Scalar(actual), Self::Scalar(expected)) => actual == expected,
            (Self::Record(actual), Self::Record(expected)) => {
                actual.origin == expected.origin
                    && actual.record.layout.layout_hash() == expected.record.layout.layout_hash()
            }
            _ => false,
        };
        if matches { Ok(()) } else { Err(validation("exact field value has a different type from its use")) }
    }
}

struct Lower<'a> {
    graph: &'a Graph,
    package: &'a Package,
    catalog: &'a native::Catalog,
    locals: BTreeMap<String, Kind<'a>>,
    calls: BTreeSet<ResolvedCall>,
    has_local_field_borrow: bool,
}

impl<'a> Lower<'a> {
    fn kind(&self, value: &Value) -> Result<Kind<'a>> {
        let borrowed = value.get("borrow");
        let base = if borrowed.is_some() { &value["type"] } else { value };
        if let Some(pin) = base.get("type_hash").and_then(Value::as_str) {
            return Ok(Kind::Record(Place {
                record: self.record(pin)?,
                writable: borrowed.is_some_and(|mode| mode == "exclusive"),
                origin: if borrowed.is_some() { RecordOrigin::Borrowed } else { RecordOrigin::Owned },
            }));
        }
        let scalar = value.as_str().unwrap_or_default();
        if matches!(scalar, "I8" | "I16" | "I32" | "I64" | "U8" | "U16" | "U32" | "U64" | "Bool" | "Unit") {
            Ok(Kind::Scalar(scalar.into()))
        } else {
            Err(validation("unsupported exact-layout function type"))
        }
    }

    fn record(&self, pin: &str) -> Result<Record<'a>> {
        let (structure, layout) = self.graph.exact_structure_type(pin)
            .ok_or_else(|| validation(format!("missing exact record type {pin}")))?;
        let declaration = leaf_declaration(&structure.canonical_declaration)?;
        let record = Record { declaration, layout };
        let mut pending = vec![record.clone()];
        let mut visited = BTreeSet::new();
        while let Some(record) = pending.pop() {
            if !visited.insert(record.layout.layout_hash()) {
                continue;
            }
            for parent in &record.declaration.parents {
                native_record::field_ident(&parent.name)?;
                pending.push(self.nested_record(record.layout, &parent.name)?);
            }
            for field in &record.declaration.fields {
                native_record::field_ident(&field.name)?;
                match &field.kind {
                    MemberType::Scalar(kind) => {
                        native::library_type(EXACT_LAYOUTS_LANGUAGE_VERSION, &Value::String(kind.clone()), true)?;
                    }
                    MemberType::Structure { .. } => pending.push(self.nested_record(record.layout, &field.name)?),
                    MemberType::Constant { .. } | MemberType::FixedArray { .. } => {
                        return Err(validation("unsupported exact-layout field type"));
                    }
                }
            }
        }
        Ok(record)
    }

    fn nested_record(&self, containing: &ExactLayout, name: &str) -> Result<Record<'a>> {
        let layout = containing.nested_layout_hash(name)
            .and_then(|pin| self.graph.exact_structure_layout(pin))
            .ok_or_else(|| validation(format!("missing exact nested layout for field {name}")))?;
        let declaration = self.graph.get("structures", &[layout.declaration_hash()])
            .ok_or_else(|| validation(format!("missing exact nested declaration for field {name}")))?;
        let Row::ExactStructure(declaration) = &declaration.object().row else {
            return Err(validation(format!("invalid exact nested declaration for field {name}")));
        };
        let declaration = leaf_declaration(&declaration.canonical_declaration)?;
        Ok(Record { declaration, layout })
    }

    fn field(
        &mut self, field: &ExprField,
    ) -> Result<(Expr, Place<'a>, String, MemberType)> {
        let Member::Named(name) = &field.member else {
            return Err(validation("exact records require named fields"));
        };
        let (mut base, place) = self.value(&field.base)?;
        let Kind::Record(mut place) = place else {
            return Err(validation("field receiver requires an exact record type"));
        };
        let name = name.unraw().to_string();
        if let Some(kind) = native_record::member_type(&place.record.declaration, &name) {
            return Ok((base, place, name, kind));
        }
        let (path, owner, kind) = self.inherited_field(&place.record, &name)?;
        if !matches!(kind, MemberType::Scalar(_)) {
            return Err(validation(format!("inherited field {name} requires an explicit parent path")));
        }
        for alias in path {
            let member = native_record::field_ident(&alias)?;
            base = parse_quote!(#base.#member);
        }
        place.record = owner;
        place.origin = RecordOrigin::ParentSubobject;
        Ok((base, place, name, kind))
    }

    fn inherited_field(&self, root: &Record<'a>, name: &str) -> Result<(Vec<String>, Record<'a>, MemberType)> {
        let mut pending = vec![(Vec::new(), root.clone())];
        let mut visits = BTreeMap::<&str, usize>::new();
        let mut selected = None::<(Vec<String>, Record<'a>, MemberType)>;
        while let Some((path, record)) = pending.pop() {
            // Two occurrences of one layout suffice to distinguish a diamond.
            // Further occurrences cannot introduce a different field declaration.
            let seen = visits.entry(record.layout.layout_hash()).or_default();
            if *seen == 2 {
                continue;
            }
            *seen += 1;
            if let Some(field) = record.declaration.fields.iter().find(|field| field.name == name) {
                if let Some((previous, _, _)) = &selected {
                    return Err(validation(format!(
                        "ambiguous inherited field {name}: qualify {}.{name} or {}.{name}",
                        previous.join("."), path.join("."),
                    )));
                }
                let kind = field.kind.clone();
                selected = Some((path, record, kind));
                continue;
            }
            for parent in record.declaration.parents.iter().rev() {
                let mut nested_path = path.clone();
                nested_path.push(parent.name.clone());
                pending.push((nested_path, self.nested_record(record.layout, &parent.name)?));
            }
        }
        selected.ok_or_else(|| validation(format!("unknown exact record field {name}")))
    }

    fn constructor(&mut self, record: &ExprStruct) -> Result<(Expr, Kind<'a>)> {
        if record.qself.is_some() || record.rest.is_some() || !record.attrs.is_empty() {
            return Err(validation("exact record construction requires all named members"));
        }
        let pin = native_record::exact_path(&record.path)
            .ok_or_else(|| validation("constructor requires an exact record type"))?;
        let selected = self.record(&pin)?;
        let place = Place { record: selected, writable: true, origin: RecordOrigin::Owned };
        let declaration = &place.record.declaration;
        let mut fields = BTreeMap::new();
        for field in &record.fields {
            let Member::Named(name) = &field.member else {
                return Err(validation("exact records require named fields"));
            };
            if !field.attrs.is_empty() || fields.insert(name.unraw().to_string(), &field.expr).is_some() {
                return Err(validation("duplicate or annotated exact constructor field"));
            }
        }
        let mut values = Vec::new();
        for name in declaration.parents.iter().map(|parent| &parent.name)
            .chain(declaration.fields.iter().map(|field| &field.name))
        {
            let value = fields.remove(name)
                .ok_or_else(|| validation(format!("missing exact constructor field {name}")))?;
            let (value, actual) = self.value(value)?;
            let expected = self.member_kind(&place, name)?;
            actual.check(&expected)?;
            values.push(value);
        }
        if let Some((name, _)) = fields.first_key_value() {
            return Err(validation(format!("unknown exact constructor field {name}")));
        }
        let symbol = native_record::symbol(&pin);
        Ok((parse_quote!(#symbol::__llmlang_new(#(#values),*)), Kind::Record(place)))
    }

    fn member_kind(&self, place: &Place<'a>, name: &str) -> Result<Kind<'a>> {
        match native_record::member_type(&place.record.declaration, name)
            .ok_or_else(|| validation(format!("unknown exact record field {name}")))? {
            MemberType::Scalar(kind) => Ok(Kind::Scalar(kind)),
            MemberType::Structure { .. } => Ok(Kind::Record(Place {
                record: self.nested_record(place.record.layout, name)?,
                writable: place.writable,
                origin: if place.origin == RecordOrigin::LocalParentBorrow {
                    RecordOrigin::LocalParentBorrow
                } else {
                    RecordOrigin::Owned
                },
            })),
            MemberType::Constant { .. } | MemberType::FixedArray { .. } => {
                Err(validation("unsupported exact-layout field type"))
            }
        }
    }

    fn value(&mut self, expression: &Expr) -> Result<(Expr, Kind<'a>)> {
        match expression {
            Expr::Path(path) if path.qself.is_none() && path.attrs.is_empty() => {
                let name = path.path.get_ident().ok_or_else(|| validation("expected a local value"))?;
                let place = self.locals.get(&name.unraw().to_string())
                    .ok_or_else(|| validation(format!("unknown local value {name}")))?;
                Ok((expression.clone(), place.clone()))
            }
            Expr::Lit(literal) if literal.attrs.is_empty() =>
                Ok((expression.clone(), Kind::Scalar(literal_kind(&literal.lit)?.into()))),
            Expr::Struct(record) => self.constructor(record),
            Expr::Call(call) if call.attrs.is_empty() => self.call(call),
            Expr::Field(field) if field.attrs.is_empty() => {
                let (base, place, name, kind) = self.field(field)?;
                let member = &field.member;
                let value = if matches!(kind, MemberType::Scalar(_))
                    && place.record.layout.field_byte_order(&name) != ByteOrder::Host
                {
                    let get = format_ident!("__llmlang_get_{name}");
                    parse_quote!(#base.#get())
                } else {
                    parse_quote!(#base.#member)
                };
                let mut kind = self.member_kind(&place, &name)?;
                if let Kind::Record(projected) = &mut kind {
                    if projected.origin != RecordOrigin::LocalParentBorrow
                        && place.record.declaration.parents.iter().any(|parent| parent.name == name)
                    {
                        projected.origin = RecordOrigin::ParentSubobject;
                    }
                }
                Ok((value, kind))
            }
            Expr::Paren(group) if group.attrs.is_empty() => {
                let (value, place) = self.value(&group.expr)?;
                Ok((parse_quote!((#value)), place))
            }
            Expr::Reference(reference) if reference.attrs.is_empty() => self.borrow_field(reference, false),
            Expr::Unary(unary) if unary.attrs.is_empty() && matches!(unary.op, UnOp::Deref(_)) => {
                let (reference, kind, _) = self.dereference(&unary.expr)?;
                Ok((parse_quote!(*#reference), Kind::Scalar(kind)))
            }
            _ => Err(validation("unsupported exact-layout expression")),
        }
    }

    fn borrow_field(&mut self, reference: &syn::ExprReference, local_binding: bool) -> Result<(Expr, Kind<'a>)> {
        let Expr::Field(field) = reference.expr.as_ref() else {
            return Err(validation("exact field references require a scalar field of a local record"));
        };
        let mut projection = reference.expr.as_ref();
        while let Expr::Field(field) = projection {
            if !field.attrs.is_empty() {
                return Err(validation("exact field references require a scalar field of a local record"));
            }
            projection = &field.base;
        }
        if !matches!(projection, Expr::Path(path) if path.path.get_ident().is_some() && path.qself.is_none()) {
            return Err(validation("exact field references require a scalar field of a local record"));
        }
        let (base, place, name, kind) = self.field(field)?;
        let mutability = reference.mutability;
        let exclusive = mutability.is_some();
        let kind = match kind {
            MemberType::Scalar(kind) => {
                if place.record.layout.field_byte_order(&name) != ByteOrder::Host {
                    return Err(validation("ordinary references to exact fields require host byte order"));
                }
                Kind::ScalarReference { kind, exclusive }
            }
            MemberType::Structure { .. } if local_binding
                && place.record.declaration.parents.iter().any(|parent| parent.name == name) =>
            {
                Kind::Record(Place {
                    record: self.nested_record(place.record.layout, &name)?,
                    writable: exclusive,
                    origin: RecordOrigin::LocalParentBorrow,
                })
            }
            _ => return Err(validation("exact field references require a scalar field")),
        };
        if exclusive && !place.writable {
            return Err(validation("exclusive field reference requires writable exact record storage"));
        }
        let member = &field.member;
        self.has_local_field_borrow = true;
        Ok((parse_quote!(& #mutability #base.#member), kind))
    }

    fn dereference(&mut self, expression: &Expr) -> Result<(Expr, String, bool)> {
        let (reference, kind) = self.value(expression)?;
        let Kind::ScalarReference { kind, exclusive } = kind else {
            return Err(validation("exact dereference requires a host scalar field reference"));
        };
        Ok((reference, kind, exclusive))
    }

    fn call(&mut self, call: &syn::ExprCall) -> Result<(Expr, Kind<'a>)> {
        let Expr::Path(path) = call.func.as_ref() else {
            return Err(validation("exact field operations require a pinned direct call"));
        };
        if path.qself.is_some() || !path.attrs.is_empty() || !path.path.is_ident("call") {
            return Err(validation("exact field operations require call(implementation, contract, ...)"));
        }
        let mut selected = native::direct_pin(call)?;
        let functions = &self.package.tables["functions"];
        let callee = functions.get(&selected.callee_impl_hash)
            .ok_or_else(|| validation("unknown exact call implementation"))?;
        let required = &selected.required_contract_hash;
        if self.package.tables["contracts"].get(required).is_none_or(|row| row["contract_kind"] != "function")
            || callee["provided_contract_hash"].as_str() != Some(required.as_str())
            || self.package.tables["contract_rules"].values().any(|rule| rule["contract_hash"] == *required)
        {
            return Err(validation("exact calls require identical empty provided and required contracts"));
        }
        let binding = self.catalog.values().find_map(|binding| {
            if binding.pin.required_contract_hash != *required {
                return None;
            }
            let Ok(((arch, os), implementation)) = binding.select(native::LINUX_X86_64, functions) else {
                return None;
            };
            (implementation == selected.callee_impl_hash).then(|| ResolvedBinding {
                target_arch: "x86_64".into(), target_os: "linux".into(),
                binding_arch: arch.into(), binding_os: os.into(), interface: binding.pin.clone(),
                provider_inputs_hash: None,
            })
        }).ok_or_else(|| validation("exact call does not name a selected public implementation of a pinned package"))?;
        selected.binding = Some(binding);
        let signature = self.package.function_signature(callee).map_err(validation)?;
        if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
            || signature.typed["safety"] == "unsafe" || signature.typed.get("type_parameters").is_some()
            || llmlang_spg::is_c_import(callee)
        {
            return Err(validation("exact calls require an ordinary synchronous source provider"));
        }
        let parameters = signature.typed["parameters"].as_array().expect("canonical parameters");
        if call.args.len().saturating_sub(2) != parameters.len() {
            return Err(validation("wrong number of exact call arguments"));
        }
        let mut arguments = Vec::new();
        for (argument, formal) in call.args.iter().skip(2).zip(parameters) {
            let (expression, actual) = self.value(argument)?;
            let expected = self.kind(&formal["type"])?;
            if let Kind::Record(Place { origin: RecordOrigin::Borrowed, writable, .. }) = &expected {
                // An existing shared parameter may be forwarded unchanged. Parent places
                // and local loans still require their own checked call-boundary model.
                if *writable || !matches!(&actual, Kind::Record(Place {
                    origin: RecordOrigin::Borrowed, writable: false, ..
                })) {
                    return Err(validation("exact borrowed record calls require an existing shared parameter"));
                }
            }
            actual.check(&expected)?;
            arguments.push(expression);
        }
        let result = self.kind(&signature.typed["result"])?;
        if matches!(result, Kind::Record(Place { origin: RecordOrigin::Borrowed, .. })) {
            return Err(validation("exact calls cannot return borrowed records"));
        }
        let symbol = native::source_symbol(&selected.callee_impl_hash);
        self.calls.insert(selected);
        Ok((parse_quote!(#symbol(#(#arguments),*)), result))
    }

    fn assignment(&mut self, write: &syn::ExprAssign) -> Result<Expr> {
        if let Expr::Unary(target) = write.left.as_ref() {
            if target.attrs.is_empty() && matches!(target.op, UnOp::Deref(_)) {
                let (reference, kind, exclusive) = self.dereference(&target.expr)?;
                if !exclusive {
                    return Err(validation("exact dereference assignment requires an exclusive field reference"));
                }
                let (value, actual) = self.value(&write.right)?;
                actual.check(&Kind::Scalar(kind))?;
                return Ok(parse_quote!(*#reference = #value));
            }
        }
        let Expr::Field(field) = write.left.as_ref() else {
            return Err(validation("exact-layout assignment requires a scalar field"));
        };
        let (base, place, name, kind) = self.field(field)?;
        if !place.writable || !matches!(kind, MemberType::Scalar(_)) {
            return Err(validation("exact field assignment requires an exclusive record and scalar field"));
        }
        let (value, actual) = self.value(&write.right)?;
        actual.check(&self.member_kind(&place, &name)?)?;
        if place.record.layout.field_byte_order(&name) == ByteOrder::Host {
            let member = &field.member;
            Ok(parse_quote!(#base.#member = #value))
        } else {
            let set = format_ident!("__llmlang_set_{name}");
            Ok(parse_quote!(#base.#set(#value)))
        }
    }
}

fn leaf_declaration(value: &Value) -> Result<Declaration> {
    let declaration: Declaration = serde_json::from_value(value.clone())?;
    if declaration.contract_hash.is_some() || declaration.cleanup.is_some() || declaration.resource.is_some() {
        return Err(validation("exact field operations require an admitted state and cleanup model"));
    }
    if declaration.copy_policy != CopyPolicy::Copyable {
        return Err(validation("exact field operations require copyable records in this native profile"));
    }
    Ok(declaration)
}

fn literal_kind(literal: &syn::Lit) -> Result<&'static str> {
    let value = match literal {
        syn::Lit::Bool(_) => return Ok("Bool"),
        syn::Lit::Int(value) => value,
        _ => return Err(validation("unsupported exact-layout literal")),
    };
    let (kind, maximum) = match value.suffix() {
        "i8" => ("I8", i8::MAX as u64),
        "i16" => ("I16", i16::MAX as u64),
        "i32" => ("I32", i32::MAX as u64),
        "i64" => ("I64", i64::MAX as u64),
        "u8" => ("U8", u8::MAX as u64),
        "u16" => ("U16", u16::MAX as u64),
        "u32" => ("U32", u32::MAX as u64),
        "u64" => ("U64", u64::MAX),
        _ => return Err(validation("exact-layout integer literals require a width suffix")),
    };
    if value.base10_parse::<u64>().map_err(validation)? > maximum {
        return Err(validation("exact-layout integer literal is out of range"));
    }
    Ok(kind)
}

/// Lower the private Linux startup fixture after exact public binding resolution.
#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
pub(super) fn lower_hosted_entry(
    package: &Package, catalog: &native::Catalog, signature: &Value, source: &str,
) -> Result<Block> {
    lower_hosted_entry_with_transfer(package, catalog, signature, source, None)
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
pub(super) fn lower_hosted_entry_with_transfer(
    package: &Package, catalog: &native::Catalog, signature: &Value, source: &str,
    transfer: Option<&HostedTransfer>,
) -> Result<Block> {
    let Some([parameter]) = signature["parameters"].as_array().map(Vec::as_slice) else {
        return Err(validation("private hosted main requires (LaunchArgs) -> ExitStatus"));
    };
    if parameter["type"] != "LaunchArgs" || signature["result"] != "ExitStatus"
        || signature["safety"] == "unsafe"
        || signature.get("callable_kind").is_some() || signature.get("type_parameters").is_some()
    {
        return Err(validation("private hosted main requires (LaunchArgs) -> ExitStatus"));
    }
    let block: Block = syn::parse_str(source).map_err(validation)?;
    if let [Stmt::Expr(Expr::If(choice), None)] = block.stmts.as_slice() {
        let arg = native_record::field_ident(parameter["name"].as_str().expect("canonical parameter"))?;
        if !package.manifest.dependencies.is_empty() || catalog.contains_key("slice.len") {
            return Err(validation("private argument count requires unshadowed slice::len in a dependency-free package"));
        }
        let Some((_, otherwise)) = &choice.else_branch else {
            return Err(validation("private argument count requires two literal exit statuses"));
        };
        let Expr::Block(otherwise) = otherwise.as_ref() else {
            return Err(validation("private argument count requires two literal exit statuses"));
        };
        if !choice.attrs.is_empty() || !otherwise.attrs.is_empty() || otherwise.label.is_some() {
            return Err(validation("unsupported private argument count branch"));
        }
        if let [Stmt::Expr(Expr::Match(parse), None)] = choice.then_branch.stmts.as_slice() {
            return hosted_decimal::lower_inputs(package, &arg, &choice.cond, parse, &otherwise.block, transfer);
        }
        if transfer.is_some() {
            return Err(validation("private hosted transfer requires the checked decimal call"));
        }
        let condition = hosted_argument_condition(package, &choice.cond, &arg)?;
        let different = hosted_exit_literal(&choice.then_branch)?;
        let same = hosted_exit_literal(&otherwise.block)?;
        return Ok(parse_quote!({ if #condition { #different } else { #same } }));
    }
    if transfer.is_some() {
        return Err(validation("private hosted transfer requires the checked decimal call"));
    }
    let status = hosted_exit_literal(&block)?;
    Ok(parse_quote!({ #status }))
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
fn hosted_usize(source: &Expr) -> Option<usize> {
    let Expr::Lit(lit) = source else { return None };
    let syn::Lit::Int(value) = &lit.lit else { return None };
    if !lit.attrs.is_empty() || !value.suffix().is_empty() {
        return None;
    }
    value.base10_parse().ok()
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
fn hosted_slice_operand(source: &Expr) -> Option<&Expr> {
    let Expr::Call(call) = source else { return None };
    let Expr::Path(function) = call.func.as_ref() else { return None };
    if !call.attrs.is_empty() || function.qself.is_some() || !function.attrs.is_empty()
        || function.path.leading_colon.is_some()
        || !function.path.segments.iter().all(|segment| segment.arguments.is_empty())
        || native::call_spelling(&function.path) != native::SLICE_LEN || call.args.len() != 1
    {
        return None;
    }
    call.args.first()
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
fn hosted_argument_condition(package: &Package, condition: &Expr, arg: &Ident) -> Result<Expr> {
    let unsupported = || validation("private argument count requires slice::len on the LaunchArgs parameter compared to an unsuffixed Usize literal");
    let Expr::Binary(compare) = condition else { return Err(unsupported()) };
    if compare.attrs.is_empty() && matches!(compare.op, syn::BinOp::And(_)) {
        return hosted_guarded_argument(package, compare, arg);
    }
    let Some(sequence) = hosted_slice_operand(&compare.left) else { return Err(unsupported()) };
    let Some(count) = hosted_usize(&compare.right) else { return Err(unsupported()) };
    if !compare.attrs.is_empty() || !matches!(compare.op, syn::BinOp::Ne(_)) || !hosted_argument_is(sequence, arg) {
        return Err(unsupported());
    }
    // ADR-045: borrow the whole sequence once and count elements without decoding bytes.
    Ok(parse_quote!(<[_]>::len(&(#arg)[..]) != #count))
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
fn hosted_argument_is(source: &Expr, arg: &Ident) -> bool {
    matches!(source, Expr::Path(value) if value.qself.is_none() && value.attrs.is_empty()
             && value.path.is_ident(arg))
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
fn hosted_guarded_argument(package: &Package, compare: &syn::ExprBinary, arg: &Ident) -> Result<Expr> {
    let unsupported = || validation("private indexed argument requires a leading exact argument-count guard");
    let (Expr::Binary(guard), Expr::Binary(check)) = (&*compare.left, &*compare.right)
    else { return Err(unsupported()) };
    if !guard.attrs.is_empty() || !check.attrs.is_empty()
        || !matches!(guard.op, syn::BinOp::Eq(_)) || !matches!(check.op, syn::BinOp::Eq(_))
        || !hosted_slice_operand(&guard.left).is_some_and(|sequence| hosted_argument_is(sequence, arg))
    {
        return Err(unsupported());
    }
    let Some(count) = hosted_usize(&guard.right) else { return Err(unsupported()) };
    let operand = hosted_slice_operand(&check.left);
    if let (None, Expr::Call(call)) = (operand, check.left.as_ref()) {
        let checked = hosted_byte_view::lower_call(package, call, arg, count, &check.right)?;
        return Ok(parse_quote!(<[_]>::len(&(#arg)[..]) == #count && #checked));
    }
    let indexed = operand.unwrap_or(&check.left);
    let Expr::Index(indexed) = indexed else { return Err(unsupported()) };
    let Some(index) = hosted_usize(&indexed.index) else { return Err(unsupported()) };
    if !indexed.attrs.is_empty() || !hosted_argument_is(&indexed.expr, arg) || index >= count {
        return Err(validation("private argument index must be within the guarded count"));
    }
    let right = &check.right;
    let checked: Expr = if operand.is_some() {
        let Some(length) = hosted_usize(right) else { return Err(unsupported()) };
        parse_quote!(<[_]>::len(&(#arg[#index])[..]) == #length)
    } else if matches!(&**right, Expr::Lit(lit) if lit.attrs.is_empty() && matches!(lit.lit, syn::Lit::ByteStr(_))) {
        parse_quote!(#arg[#index] == #right)
    } else {
        return Err(validation("private argument comparison requires literal bytes"));
    };
    // Rust's short circuit keeps the checked index behind this exact per-entry guard.
    Ok(parse_quote!(<[_]>::len(&(#arg)[..]) == #count && #checked))
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
fn hosted_exit_literal(block: &Block) -> Result<&syn::LitInt> {
    let [Stmt::Expr(Expr::Lit(literal), None)] = block.stmts.as_slice() else {
        return Err(validation("private hosted main requires a literal exit status"));
    };
    let syn::Lit::Int(value) = &literal.lit else {
        return Err(validation("private hosted main requires an I32 exit status literal"));
    };
    if !literal.attrs.is_empty() || (!value.suffix().is_empty() && literal_kind(&literal.lit)? != "I32") {
        return Err(validation("private hosted main requires an I32 exit status literal"));
    }
    // This fixture only covers statuses preserved directly by the existing Linux adapter.
    value.base10_parse::<u8>().map_err(|_| validation("private hosted main status must be in 0..=255"))?;
    Ok(value)
}

pub(super) struct PrivateObserver {
    input: String,
    read: Vec<String>,
    expression: Expr,
    forwarded: Vec<ResolvedCall>,
}

fn observer_signature<'a, 'g>(graph: &'g Graph, signature: &'a Value)
    -> Option<(&'a str, &'a str, &'a str, &'g ExactLayout)>
{
    let [parameter] = signature["parameters"].as_array()?.as_slice() else { return None };
    let input = parameter["type"]["type_hash"].as_str()?;
    let (root, layout) = graph.exact_structure_type(input)?;
    if root.contract_hash.is_none() || signature["safety"] == "unsafe"
        || signature.get("callable_kind").is_some() || signature.get("type_parameters").is_some()
    {
        return None;
    }
    Some((input, parameter["name"].as_str()?, signature["result"].as_str()?, layout))
}

fn pinned_private_observer(
    package: &Package, call: &syn::ExprCall, argument: &Ident,
) -> Result<Option<(ResolvedCall, Value, Block)>> {
    let Expr::Path(function) = call.func.as_ref() else { return Ok(None) };
    if !call.attrs.is_empty() || function.qself.is_some() || !function.attrs.is_empty()
        || !function.path.is_ident("call") || call.args.len() != 3
        || !matches!(&call.args[2], Expr::Path(value) if value.qself.is_none() && value.attrs.is_empty()
                     && value.path.is_ident(argument))
    {
        return Ok(None);
    }
    let pin = native::direct_pin(call)?;
    let Some(callee) = package.tables["functions"].get(&pin.callee_impl_hash) else { return Ok(None) };
    if callee["provided_contract_hash"] != pin.required_contract_hash || llmlang_spg::is_c_import(callee)
        || llmlang_spg::target_scope(callee).map_err(validation)? != native::LINUX_X86_64
        || !package.tables["contracts"].get(&pin.required_contract_hash)
            .is_some_and(|row| row["contract_kind"] == "function")
        || package.tables["contract_rules"].values().any(|rule| rule["contract_hash"] == pin.required_contract_hash)
        || package.tables["bindings"].values().any(|row| row["impl_hash"] == pin.callee_impl_hash)
    {
        return Ok(None);
    }
    let signature = package.function_signature(callee).map_err(validation)?.typed;
    let Some(body) = callee["canonical_body"].as_str().and_then(|source| syn::parse_str(source).ok())
    else { return Ok(None) };
    Ok(Some((pin, signature, body)))
}

// Count the closed caller's edge as well as the private tail forwards. The
// entire chain discharges the same invariant jobs as a direct observation.
const MAX_OBSERVATION_CALL_EDGES: usize = 8;

#[cfg(test)]
#[path = "native_exact_body/observation_chain_tests.rs"]
mod observation_chain_tests;

/// Resolve a bounded chain of private tail forwards of the same owned record.
pub(super) fn private_observer(graph: &Graph, package: &Package, signature: &Value, block: &Block)
    -> Result<Option<PrivateObserver>>
{
    let Some((input, name, kind, layout)) = observer_signature(graph, signature) else { return Ok(None) };
    let mut forwarded = Vec::<ResolvedCall>::new();
    let mut seen = BTreeSet::new();
    let mut next_body = None;
    let mut next_name = name.to_owned();
    loop {
        let current = next_body.as_ref().unwrap_or(block);
        match current.stmts.as_slice() {
            [Stmt::Expr(source @ Expr::Field(_), None)] => {
                let Some(projection) = exact_scalar_projection(graph, package, layout, &next_name, kind, source)?
                else { return Ok(None) };
                let expression = if let Some(first) = forwarded.first() {
                    let symbol = native::source_symbol(&first.callee_impl_hash);
                    let arg = native_record::field_ident(name)?;
                    parse_quote!(#symbol(#arg))
                } else {
                    projection.expression
                };
                return Ok(Some(PrivateObserver { input: input.into(), read: projection.path, expression, forwarded }));
            }
            [Stmt::Expr(Expr::Call(call), None)] => {
                let arg = native_record::field_ident(&next_name)?;
                let Some((pin, callee, body)) = pinned_private_observer(package, call, &arg)?
                else { return Ok(None) };
                let Some((_, parameter, result, _)) = observer_signature(graph, &callee) else { return Ok(None) };
                if callee["parameters"][0]["type"] != signature["parameters"][0]["type"] || result != kind {
                    return Ok(None);
                }
                if !seen.insert(pin.callee_impl_hash.clone()) {
                    return Err(validation("cycle in exact private observation call chain"));
                }
                if forwarded.len() == MAX_OBSERVATION_CALL_EDGES - 1 {
                    return Err(validation("exact private observation call chain exceeds eight edges"));
                }
                forwarded.push(pin);
                next_name = parameter.into();
                next_body = Some(body);
            }
            _ => return Ok(None),
        }
    }
}

struct ExactScalarProjection {
    path: Vec<String>,
    expression: Expr,
    order: ByteOrder,
}

fn named_projection<'a>(source: &'a Expr, local: &str) -> Option<(Vec<String>, &'a Expr)> {
    let mut fields = Vec::new();
    let mut base = source;
    while let Expr::Field(field) = base {
        let Member::Named(name) = &field.member else { return None };
        if !field.attrs.is_empty() {
            return None;
        }
        fields.push(name.unraw().to_string());
        base = &field.base;
    }
    if !matches!(base, Expr::Path(path) if path.qself.is_none() && path.attrs.is_empty() && path.path.is_ident(local)) {
        return None;
    }
    fields.reverse();
    Some((fields, base))
}

fn exact_scalar_projection<'a>(graph: &'a Graph, package: &Package, mut layout: &'a ExactLayout,
                           local: &str, expected: &str, source: &Expr) -> Result<Option<ExactScalarProjection>> {
    let Some((fields, base)) = named_projection(source, local) else { return Ok(None) };
    let mut expression = base.clone();
    for (index, field) in fields.iter().enumerate() {
        let declaration = native_record::declaration(package, layout.declaration_hash())?;
        let member = native_record::field_ident(field)?;
        match native_record::member_type(&declaration, field) {
            Some(MemberType::Scalar(kind)) if index + 1 == fields.len() && kind == expected => {
                let order = layout.field_byte_order(field);
                expression = if order == ByteOrder::Host {
                    parse_quote!(#expression.#member)
                } else {
                    let getter = format_ident!("__llmlang_get_{field}");
                    parse_quote!(#expression.#getter())
                };
                return Ok(Some(ExactScalarProjection { path: fields, expression, order }));
            }
            Some(MemberType::Structure { .. }) if index + 1 < fields.len() => {
                let Some(nested) = layout.nested_layout_hash(field).and_then(|pin| graph.exact_structure_layout(pin))
                else { return Ok(None) };
                layout = nested;
                expression = parse_quote!(#expression.#member);
            }
            _ => return Ok(None),
        }
    }
    Ok(None)
}

fn staged_alias<'a>(graph: &Graph, package: &Package, input: &str, owner: &syn::Ident,
                    alias: &'a syn::Local, write: &'a syn::ExprAssign)
    -> Result<Option<(&'a syn::Ident, ExactScalarProjection, &'a Expr)>>
{
    let (Pat::Type(typed), Some(init)) = (&alias.pat, &alias.init) else { return Ok(None) };
    let (Pat::Ident(binding), syn::Type::Reference(kind), Expr::Reference(reference), Expr::Unary(deref)) =
        (&*typed.pat, &*typed.ty, &*init.expr, &*write.left)
    else { return Ok(None) };
    if !alias.attrs.is_empty() || !typed.attrs.is_empty() || !binding.attrs.is_empty()
        || binding.ident == *owner || binding.by_ref.is_some() || binding.mutability.is_some()
        || binding.subpat.is_some() || init.diverge.is_some() || kind.lifetime.is_some()
        || kind.mutability.is_none() || !matches!(&*kind.elem, syn::Type::Path(path)
            if path.qself.is_none() && path.path.get_ident()
                .is_some_and(|name| llmlang_spg::scalar_integer_kind(&name.to_string()) == Some("i64")))
        || !reference.attrs.is_empty() || reference.mutability.is_none() || !write.attrs.is_empty()
        || !deref.attrs.is_empty() || !matches!(deref.op, UnOp::Deref(_))
        || !matches!(&*deref.expr, Expr::Path(path) if path.qself.is_none() && path.attrs.is_empty()
                    && path.path.is_ident(&binding.ident))
    {
        return Ok(None);
    }
    let Some((_, layout)) = graph.exact_structure_type(input) else { return Ok(None) };
    let Some(place) = exact_scalar_projection(graph, package, layout, &owner.to_string(), "I64", &reference.expr)?
    else { return Ok(None) };
    Ok((place.order == ByteOrder::Host).then_some((&binding.ident, place, &*write.right)))
}

/// Resolve a one-write loan through explicit parent aliases of the owned literal.
fn staged_parent_write(graph: &Graph, package: &Package, input: &str, owner: &syn::Ident,
                       alias: &syn::Local, write: &syn::ExprAssign) -> Result<Option<Vec<String>>> {
    let (Pat::Ident(binding), Some(init), Expr::Field(target)) = (&alias.pat, &alias.init, &*write.left)
    else { return Ok(None) };
    let (Expr::Reference(reference), Member::Named(field), Expr::Path(through)) =
        (&*init.expr, &target.member, &*target.base)
    else { return Ok(None) };
    if !alias.attrs.is_empty() || !binding.attrs.is_empty() || binding.ident.unraw() == owner.unraw()
        || binding.by_ref.is_some() || binding.mutability.is_some() || binding.subpat.is_some()
        || init.diverge.is_some() || !reference.attrs.is_empty() || reference.mutability.is_none()
        || !write.attrs.is_empty() || !target.attrs.is_empty()
        || through.qself.is_some() || !through.attrs.is_empty() || !through.path.is_ident(&binding.ident)
    {
        return Ok(None);
    }
    let Some((mut path, _)) = named_projection(&reference.expr, &owner.to_string()) else { return Ok(None) };
    let Some((_, mut layout)) = graph.exact_structure_type(input) else { return Ok(None) };
    if path.is_empty() {
        return Ok(None);
    }
    for name in &path {
        let declaration = native_record::declaration(package, layout.declaration_hash())?;
        let Some(parent) = declaration.parents.iter().find(|parent| &parent.name == name) else { return Ok(None) };
        let Some(nested) = layout.nested_layout_hash(name).and_then(|pin| graph.exact_structure_layout(pin))
        else { return Ok(None) };
        if nested.declaration_hash() != parent.struct_impl_hash {
            return Ok(None);
        }
        layout = nested;
    }
    let name = field.unraw().to_string();
    let declaration = native_record::declaration(package, layout.declaration_hash())?;
    if !matches!(native_record::member_type(&declaration, &name), Some(MemberType::Scalar(kind)) if kind == "I64")
        || layout.field_byte_order(&name) != ByteOrder::Host
    {
        return Ok(None);
    }
    path.push(name);
    Ok(Some(path))
}

pub(super) struct ClosedObservation {
    pub body: Block,
    pub call: ResolvedCall,
    pub construction: ExactConstruction,
}

/// Observe a freshly initialized local value through one exact private projection.
pub(super) fn closed_observation(graph: &Graph, package: &Package, signature: &Value, block: &Block)
    -> Result<Option<ClosedObservation>>
{
    if !signature["parameters"].as_array().is_some_and(Vec::is_empty) || signature["safety"] == "unsafe"
        || signature.get("callable_kind").is_some() || signature.get("type_parameters").is_some()
    {
        return Ok(None);
    }
    let (local, staged, double, call) = match block.stmts.as_slice() {
        [Stmt::Local(local), Stmt::Expr(Expr::Call(call), None)] => (local, None, None, call),
        [Stmt::Local(local), Stmt::Local(alias), Stmt::Expr(Expr::Assign(write), Some(_)),
         Stmt::Expr(Expr::Call(call), None)] => (local, Some((alias, write)), None, call),
        [Stmt::Local(local), Stmt::Local(first), Stmt::Local(second),
         Stmt::Expr(Expr::Assign(write_first), Some(_)), Stmt::Expr(Expr::Assign(write_second), Some(_)),
         Stmt::Expr(Expr::Call(call), None)] => (
            local, None, Some(([first, second], [write_first, write_second])), call,
        ),
        _ => return Ok(None),
    };
    let (Pat::Ident(binding), Some(init)) = (&local.pat, &local.init) else { return Ok(None) };
    let Expr::Struct(source) = init.expr.as_ref() else { return Ok(None) };
    if !local.attrs.is_empty() || !binding.attrs.is_empty() || binding.by_ref.is_some()
        || binding.mutability.is_some() != (staged.is_some() || double.is_some()) || binding.subpat.is_some() || init.diverge.is_some()
    {
        return Ok(None);
    }
    let Some((pin, callee_signature, callee_body)) = pinned_private_observer(package, call, &binding.ident)?
    else { return Ok(None) };
    if callee_signature["result"] != signature["result"] {
        return Ok(None);
    }
    let Some(observer) = private_observer(graph, package, &callee_signature, &callee_body)? else { return Ok(None) };
    let Some(mut construction) = super::state_verification::exact_literal_construction(graph, package, &observer.input, source)?
    else { return Ok(None) };
    let binding = &binding.ident;
    let symbol = native::source_symbol(&pin.callee_impl_hash);
    let body = if let Some(([first, second], [write_first, write_second])) = double {
        let (Pat::Ident(first_name), Pat::Ident(second_name)) = (&first.pat, &second.pat) else { return Ok(None) };
        if first_name.ident.unraw() == second_name.ident.unraw() {
            return Ok(None);
        }
        // Match loans by their actual assignment, so the checks follow write order even when
        // the loans are introduced in a different order.
        let mut paths = Vec::new();
        for write in [write_first, write_second] {
            let path = if let Some(path) = staged_parent_write(graph, package, &observer.input, binding, first, write)? {
                path
            } else if let Some(path) = staged_parent_write(graph, package, &observer.input, binding, second, write)? {
                path
            } else {
                return Ok(None);
            };
            paths.push(path);
        }
        if paths[0].first() == paths[1].first()
            || !construction.observe_after_parent_writes(&pin, &observer.forwarded, &observer.read,
                [(&paths[0], &write_first.right), (&paths[1], &write_second.right)])
        {
            return Ok(None);
        }
        let value = &construction.expression;
        parse_quote!({ let mut #binding = #value; #first #second #write_first; #write_second; #symbol(#binding) })
    } else if let Some((alias, write)) = staged {
        let (path, assigned, edit) =
            if let Some((alias, place, assigned)) = staged_alias(graph, package, &observer.input, binding, alias, write)? {
                let field = &place.expression;
                (place.path, assigned, quote!(let #alias: &mut i64 = &mut #field; *#alias = #assigned;))
            } else if let Some(path) = staged_parent_write(graph, package, &observer.input, binding, alias, write)? {
                (path, &*write.right, quote!(#alias #write;))
            } else {
                return Ok(None);
            };
        if !construction.observe_after_i64_write(&pin, &observer.forwarded, &observer.read, &path, assigned) {
            return Ok(None);
        }
        let value = &construction.expression;
        parse_quote!({ let mut #binding = #value; #edit #symbol(#binding) })
    } else {
        construction.observe(&pin, &observer.forwarded, &observer.read);
        let value = &construction.expression;
        parse_quote!({ let #binding = #value; #symbol(#binding) })
    };
    Ok(Some(ClosedObservation { body, call: pin, construction }))
}

pub(super) fn lower(
    graph: &Graph, package: &Package, catalog: &native::Catalog,
    signature: &Value, source: &str, check_borrows: bool,
) -> Result<(Block, BTreeSet<ResolvedCall>)> {
    let mut block: Block = syn::parse_str(source).map_err(validation)?;
    if let Some(observer) = private_observer(graph, package, signature, &block)? {
        let expression = observer.expression;
        // This body calls only its immediate callee. That callee contributes its own edge.
        return Ok((parse_quote!({ #expression }), observer.forwarded.into_iter().take(1).collect()));
    }
    if let Some(observation) = closed_observation(graph, package, signature, &block)? {
        return Ok((observation.body, BTreeSet::from([observation.call])));
    }
    if let Some(construction) = super::state_verification::exact_construction(graph, package, signature, &block)? {
        let expression = construction.expression;
        return Ok((parse_quote!({ #expression }), BTreeSet::new()));
    }
    let mut lower = Lower {
        graph, package, catalog, locals: BTreeMap::new(), calls: BTreeSet::new(),
        has_local_field_borrow: false,
    };
    for parameter in signature["parameters"].as_array().expect("canonical parameters") {
        let name = parameter["name"].as_str().expect("canonical parameter");
        native_record::field_ident(name)?;
        if parameter["type"] == "Unit" {
            return Err(validation("exact field operations cannot take a unit parameter"));
        }
        let kind = lower.kind(&parameter["type"])?;
        lower.locals.insert(name.into(), kind);
    }
    let expected = lower.kind(&signature["result"])?;
    if matches!(&expected, Kind::Record(place) if place.origin == RecordOrigin::Borrowed) {
        return Err(validation("exact field operations cannot return a borrowed record"));
    }
    let mut result = Kind::Scalar("Unit".into());
    for statement in &mut block.stmts {
        match statement {
            Stmt::Local(local) => {
                let (Pat::Ident(binding), Some(init)) = (&local.pat, &mut local.init) else {
                    return Err(validation("exact-layout locals require a direct initialized binding"));
                };
                let name = binding.ident.unraw().to_string();
                if lower.locals.contains_key(&name) || !local.attrs.is_empty() || !binding.attrs.is_empty()
                    || binding.by_ref.is_some() || binding.subpat.is_some() || init.diverge.is_some()
                {
                    return Err(validation("exact-layout locals require a distinct direct binding"));
                }
                let direct_borrow = matches!(&*init.expr, Expr::Reference(reference) if reference.attrs.is_empty());
                let (expression, mut kind) = match &*init.expr {
                    Expr::Reference(reference) if direct_borrow => lower.borrow_field(reference, true)?,
                    _ => lower.value(&init.expr)?,
                };
                if !direct_borrow {
                    kind.reject_parent_value()?;
                    if matches!(kind, Kind::ScalarReference { .. }) {
                        return Err(validation("exact field references require a direct local borrow binding"));
                    }
                }
                *init.expr = expression;
                if let Kind::Record(place) = &mut kind {
                    match place.origin {
                        RecordOrigin::Borrowed => {
                            return Err(validation("exact field operations require direct record borrows"));
                        }
                        RecordOrigin::Owned => place.writable = binding.mutability.is_some(),
                        _ => {}
                    }
                }
                lower.locals.insert(name, kind);
            }
            Stmt::Expr(Expr::Assign(write), _) if write.attrs.is_empty() => {
                let assignment = lower.assignment(write)?;
                let Stmt::Expr(expression, _) = statement else { unreachable!("assignment statement") };
                *expression = assignment;
            }
            Stmt::Expr(expression, semicolon) => {
                let (value, kind) = lower.value(expression)?;
                *expression = value;
                if semicolon.is_none() {
                    result = kind;
                } else {
                    kind.reject_parent_value()?;
                    if matches!(&kind, Kind::Record(place) if place.origin == RecordOrigin::Borrowed) {
                        return Err(validation("exact field operations cannot consume a record borrow"));
                    }
                    if matches!(kind, Kind::ScalarReference { .. }) {
                        return Err(validation("exact field references may only be dereferenced or bound locally"));
                    }
                }
            }
            _ => return Err(validation("unsupported exact-layout statement")),
        }
    }
    result.check(&expected)?;
    if lower.has_local_field_borrow {
        if !lower.calls.is_empty() {
            return Err(validation("exact field borrows require a leaf function without calls"));
        }
        if check_borrows {
            // Check overlapping field projections and live loans before publication.
            native::check_exact_types(package, signature, source, &block, false)?;
        }
    }
    Ok((block, lower.calls))
}

/// Check selected layout roots through all directly pinned source calls before
/// verification or native lowering consumes a layout.
pub(super) fn check_reachable_layouts<'a>(
    graph: &Graph,
    package: &Package,
    bindings: &native::CallBindings,
    roots: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<()> {
    let mut reachable = native_record::Reachable::default();
    let mut pending = roots.into_iter().map(|(name, implementation)| {
        (implementation.to_owned(), name.to_owned())
    }).collect::<Vec<_>>();
    let mut visited = BTreeSet::new();
    while let Some((implementation, path)) = pending.pop() {
        if !visited.insert(implementation.clone()) {
            continue;
        }
        let row = &package.tables["functions"][&implementation];
        let signature = package.function_signature(row).map_err(validation)?;
        let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing exact-layout function source"))?;
        let catalog = bindings.interfaces.get(&implementation)
            .ok_or_else(|| validation("missing exact-layout interface catalog"))?;
        reachable.add_exact_signature(&signature.typed, &format!("{path} -> signature"));
        reachable.add_exact_source(source, &format!("{path} -> body"))?;
        if super::native_region::lower_exact_static(package, graph, row)?.is_some()
            || super::native_region::lower_exact_runtime(package, graph, row, false)?.is_some()
        {
            continue;
        }
        let (_, calls) = lower(graph, package, catalog, &signature.typed, source, false)?;
        for call in calls {
            let name = call.binding.as_ref().map_or(call.callee_impl_hash.as_str(), |binding| binding.interface.name.as_str());
            let callee_path = format!("{path} -> {name}");
            pending.push((call.callee_impl_hash, callee_path));
        }
    }
    reachable.check_exact_layouts(graph)
}
