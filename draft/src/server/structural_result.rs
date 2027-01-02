//! Verify named value projections and prepare their native lowering.
mod propagation;
pub(crate) mod record_sum;
pub(super) use record_sum::{identity as project_sum_identity, project as project_record_sum};
pub(super) mod observer;
pub(super) mod calls;
pub(super) mod proof;
pub(super) mod nominal;
use super::{changes, native, native_constant, native_record, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{self, AstEnvelope, BodyType},
    constant::Declaration as Constant,
    named_function_text::{self, NamedFunctionText, RecordFieldType},
    structure_layout::{unit_enum_geometry, ExactLayout},
    FunctionSignature,
};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) fn covers_sum_try(typed: &Value) -> bool {
    named_function_text::parametric_sum::concrete_header(typed).is_some()
}

// A closed forwarding call can have the same signature. Only ordinary
// statement trees use the concrete sum checker and its scalar proof view.
pub(super) fn concrete_sum(row: &Value, typed: &Value) -> bool {
    row["canonical_body"]["body"].get("kind").is_none()
        && row["canonical_body"]["body"].get("callable_form").is_none()
        && covers_sum_try(typed)
}

pub(super) fn project_sum_try(
    package: &Package, signature: &FunctionSignature, provided: &str, source: &str,
    retained: Option<&NamedFunctionText>,
) -> Result<(NamedFunctionText, AstEnvelope)> {
    changes::check_exact_function_contract(package, provided)?;
    let rules = package.tables["contract_rules"].values()
        .filter(|rule| rule["contract_hash"] == provided).collect::<Vec<_>>();
    proof::check_clauses(&signature.typed, &rules)?;
    let imports = calls::imports(package, source, retained)?;
    let body = super::callable_source::project_body(package, signature.clone(), source, &imports, false, "USize")?;
    let envelope = AstEnvelope { encoding_version: canonical_ast::AST_ENCODING_VERSION, body };
    let text = NamedFunctionText::from_typed_compound(source, signature, &envelope)
        .map_err(validation)?
        .ok_or_else(|| validation("expected one by-value propagation and return of its success payload"))?;
    calls::check(package, &text)?;
    Ok((text, envelope))
}

pub(super) fn check_payloads(package: &Package, typed: &Value) -> Result<()> {
    let payloads = typed["result"]["result"]
        .as_array()
        .ok_or_else(|| validation("missing structural Result payloads"))?;
    for (position, payload) in payloads.iter().enumerate() {
        if let Some(pin) = payload["struct_impl_hash"].as_str() {
            native_record::declaration(package, pin)?;
        } else if let Some(pin) = payload["constant_hash"].as_str() {
            if !matches!(
                native_constant::declaration(package, pin)?,
                Constant::Enum { .. }
            ) {
                return Err(validation(
                    "structural Result constant payload must be an exact enum",
                ));
            }
        } else if payload != "Unit" || position != 0 {
            return Err(validation("unsupported structural Result payload"));
        }
    }
    Ok(())
}

pub(super) fn check_moves(
    package: &Package,
    signature: &FunctionSignature,
    provided: &str,
    text: &NamedFunctionText,
    target: native::Target<'_>,
) -> Result<BTreeMap<String, ExactLayout>> {
    check_payloads(package, &signature.typed)?;
    text.record_outcome_signature(signature)
        .map_err(validation)?;
    changes::check_exact_function_contract(package, provided)?;
    if package.tables["contract_rules"]
        .values()
        .any(|rule| rule["contract_hash"] == provided)
    {
        return Err(validation(
            "structural Result moves require an empty provided contract",
        ));
    }
    let envelope = text
        .record_outcome_body()
        .map_err(validation)?
        .ok_or_else(|| validation("missing structural Result move body"))?;
    let BodyType::Result(ok, err) = &envelope.body.result else {
        return Err(validation("missing structural Result types"));
    };
    let layouts = changes::exact_layouts(package, &[])?;
    let mut selected = BTreeMap::new();
    for (payload, ty) in signature.typed["result"]["result"]
        .as_array()
        .expect("checked Result")
        .iter()
        .zip([ok, err])
    {
        let pin = payload["struct_impl_hash"]
            .as_str()
            .expect("named record outcome");
        let declaration = native_record::declaration(package, pin)?;
        if declaration.resource.is_some()
            || declaration.cleanup.is_some()
            || declaration.contract_hash.is_some()
        {
            return Err(validation(
                "owned Result requires its verified unified resource cleanup path",
            ));
        }
        if target != native::LINUX_X86_64 {
            return Err(validation(
                "structural Result record moves require explicit Linux x86-64 scope",
            ));
        }
        let BodyType::Record(type_hash) = ty.as_ref() else {
            return Err(validation("expected exact structural Result record type"));
        };
        let row = package.tables["structure_types"]
            .get(type_hash)
            .ok_or_else(|| validation("missing exact structural Result type"))?;
        let layout = row["layout_hash"]
            .as_str()
            .and_then(|id| layouts.get(id))
            .ok_or_else(|| validation("missing exact structural Result layout"))?;
        let abi = layout.target_abi_profile();
        if abi.abi != llmlang_spg::LINUX_X86_64_C_ABI || abi.version != 1 {
            return Err(validation(
                "structural Result requires the Linux x86-64 SysV layout",
            ));
        }
        let host = ExactLayout::derive_record_with_enums(
            pin,
            &declaration,
            layout.target_abi_profile().clone(),
            Default::default(),
            |_| None,
            |pin| {
                package.tables["constants"]
                    .get(pin)
                    .map(|row| unit_enum_geometry(pin, row))
                    .transpose()
            },
        )
        .map_err(validation)?;
        if layout != &host || layout.type_hash().map_err(validation)? != *type_hash {
            return Err(validation(
                "structural Result type does not match the declared host layout",
            ));
        }
        selected.insert(pin.to_owned(), host);
    }
    Ok(selected)
}

pub(super) fn project_generic_sum(
    package: &Package, signature: &FunctionSignature, provided: &str, source: &str,
) -> Result<(NamedFunctionText, AstEnvelope)> {
    changes::check_exact_function_contract(package, provided)?;
    let rules = package.tables["contract_rules"].values().filter(|rule| rule["contract_hash"] == provided).collect::<Vec<_>>();
    if !rules.is_empty() {
        if !named_function_text::parametric_sum::observer(&signature.typed) {
            return Err(validation("generic sum requires an empty provided contract"));
        }
        named_function_text::sum_call::prototype(&signature.typed).map_err(validation)?;
        proof::check_clauses(&signature.typed, &rules)?;
    }
    let (text, envelope) = llmlang_spg::named_function_text::parametric_sum::project(&signature.typed, source)
        .map_err(validation)?;
    let checked = super::callable_source::project_callable_source(package, signature.clone(), &text.text)?;
    if checked != envelope.body {
        return Err(validation("generic sum projection changed the typed body"));
    }
    Ok((text, envelope))
}

/// Prove the closed projection against the ordinary typed source pipeline.
pub(super) fn check_option_projection(
    package: &Package,
    signature: &FunctionSignature,
    provided: &str,
    text: &NamedFunctionText,
) -> Result<AstEnvelope> {
    changes::check_exact_function_contract(package, provided)?;
    if package.tables["contract_rules"].values().any(|rule| rule["contract_hash"] == provided) {
        return Err(validation("Result-to-Option projection requires an empty provided contract"));
    }
    let envelope = text.result_option_body().map_err(validation)?
        .ok_or_else(|| validation("missing named Result-to-Option body"))?;
    let checked = super::callable_source::project_callable_source(package, signature.clone(), &text.text)?;
    if checked != envelope.body {
        return Err(validation("named Result-to-Option body changes the typed AST"));
    }
    Ok(envelope)
}

/// Expand exactly the same postorder sites in the named syntax as in the
/// typed tree. Reject a missing, extra or reordered use before lowering.
pub(super) fn expand_calls(
    body: &mut syn::Block,
    calls: &[llmlang_spg::structure_layout::static_helper::Site],
) -> Result<()> {
    use syn::visit_mut::VisitMut;
    struct Expand<'a> {
        sites: std::slice::Iter<'a, llmlang_spg::structure_layout::static_helper::Site>,
        invalid: bool,
    }
    impl VisitMut for Expand<'_> {
        fn visit_expr_mut(&mut self, expr: &mut syn::Expr) {
            syn::visit_mut::visit_expr_mut(self, expr);
            let syn::Expr::Call(call) = expr else { return };
            let Some(site) = self.sites.next() else { self.invalid = true; return };
            let matches = |arg: &syn::Expr, pin: &str| {
                matches!(arg, syn::Expr::Lit(syn::ExprLit { lit:syn::Lit::Str(s), .. }) if s.value() == pin)
            };
            if !matches!(call.func.as_ref(), syn::Expr::Path(p) if p.qself.is_none() && p.path.is_ident("call"))
                || call.args.len() != 3 || !site.matches_argument(&call.args[2])
                || !matches(&call.args[0], &site.reference.impl_hash)
                || !matches(&call.args[1], &site.reference.required_contract_hash)
            {
                self.invalid = true;
                return;
            }
            let result = site.result;
            *expr = syn::parse_quote!(#result);
        }
    }
    let mut expand = Expand { sites: calls.iter(), invalid: false };
    expand.visit_block_mut(body);
    if expand.invalid || expand.sites.next().is_some() {
        return Err(validation("closed constructor helper site mismatch"));
    }
    Ok(())
}

// Only the native expression crosses the representation boundary. The named
// source, typed literal and record_result clauses all describe logical values.
struct FieldEncoding<'a>(&'a ExactLayout);

impl syn::visit_mut::VisitMut for FieldEncoding<'_> {
    fn visit_field_value_mut(&mut self, field: &mut syn::FieldValue) {
        if let syn::Member::Named(name) = &field.member {
            if let Some((encode, _)) = native_record::byte_order_methods(self.0.field_byte_order(&name.to_string())) {
                let value = &field.expr;
                field.colon_token.get_or_insert_with(Default::default);
                field.expr = syn::parse_quote!((#value).#encode());
            }
        }
    }

    fn visit_expr_mut(&mut self, expr: &mut syn::Expr) {
        if let syn::Expr::Field(read) = expr {
            if let syn::Member::Named(name) = &read.member {
                if let Some((convert, _)) = native_record::byte_order_methods(self.0.field_byte_order(&name.to_string())) {
                    // Integer endian conversion is its own inverse. Method
                    // syntax keeps the already checked member width.
                    *expr = syn::parse_quote!((#read).#convert());
                    return;
                }
            }
        }
        syn::visit_mut::visit_expr_mut(self, expr);
    }
}

pub(super) fn project_constructor(
    package: &Package,
    signature: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, AstEnvelope, CheckedRow)> {
    use canonical_ast::{Expression, Statement};
    use llmlang_spg::structure::MemberType;
    use syn::visit_mut::VisitMut;

    let pin = signature.typed["result"]["struct_impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing exact record result"))?;
    changes::check_exact_function_contract(package, provided)?;
    let (declaration, layout, type_hash) = value_layout(package, pin, "constructor", true, target)?;
    // Only a closed, total literal has target-independent verification here.
    // Keep constructor contracts and invariant proofs on their admitted target.
    if target != native::LINUX_X86_64 && (declaration.contract_hash.is_some()
        || package.tables["contract_rules"].values().any(|r| r["contract_hash"] == provided))
    {
        return Err(validation("record constructor proofs require Linux x86-64 scope"));
    }
    let rules = super::record_result::ordinary_rules(package, provided);
    let (text, envelope) = NamedFunctionText::from_record_constructor(source, signature, type_hash)
        .map_err(validation)?;
    let has_result =
        matches!(rules.as_slice(), [rule] if super::record_result::is_record_result(rule));
    let mut expanded = envelope.clone();
    let sites = llmlang_spg::structure_layout::static_helper::expand(&mut expanded, &package.tables)
        .map_err(validation)?;
    if !sites.is_empty() && !has_result {
        return Err(validation("closed constructor calls require record_result"));
    }
    let state = declaration.contract_hash.as_deref();
    if let Some(contract) = state {
        let state_rules = package.tables["contract_rules"]
            .values()
            .filter(|rule| rule["contract_hash"] == contract)
            .collect::<Vec<_>>();
        if (!rules.is_empty() && !has_result)
            || package.tables["contracts"]
                .get(contract)
                .is_none_or(|row| row["contract_kind"] != "structure"
                    || row["state_signature"]["compatibility"] != "static")
            || state_rules.is_empty()
            || state_rules.iter().any(|rule| {
                rule["kind"] != "invariant"
                    || !matches!(
                        rule["check_boundary"].as_str(),
                        Some("operation_exit" | "write")
                    )
            })
        {
            return Err(validation("expected static structure invariants and an empty or record_result function contract"));
        }
        let parameters = signature.typed["parameters"]
            .as_array()
            .ok_or_else(|| validation("missing constructor parameters"))?;
        super::state_verification::unified_construction(&expanded.body, parameters)
            .ok_or_else(|| validation("unsupported invariant constructor initializer"))?;
    } else if !has_result && !(rules.is_empty() && !envelope.body.parameters.is_empty()
        && package.tables["contract_rules"].values().any(|r| r["contract_hash"] == provided && r["kind"] == "function_case"))
    {
        // Parameterized case-only constructors go through the scalar
        // safety proof as well as the concrete outcome checks.
        // An ADR-062 constructor can be authored before its first slot.
        // Only the closed, total return has no behavioral obligation here.
        // All record_result contracts still follow their existing checker.
        if !rules.is_empty() || signature.typed["parameters"] != serde_json::json!([]) {
            return Err(validation("record construction requires its exact record_result contract"));
        }
        llmlang_spg::structure_layout::closed_record_return(
            &declaration, pin, text.record_constructor_type_hash.as_deref()
                .ok_or_else(|| validation("missing exact constructor type"))?,
            &serde_json::json!(envelope),
        ).map_err(validation)?;
    }
    if super::record_values::extended(&envelope.body) {
        let model = super::record_values::Model::build(&envelope.body,
            (0..envelope.body.parameters.len()).map(|i| format!("record_input_{i}")).collect(),
            Some(&declaration))?;
        if !model.arithmetic.is_empty() && (state.is_none() || has_result) {
            return Err(validation("guarded U64 constructor arithmetic requires a static invariant and empty function contract"));
        }
        // Boolean and word expressions remain outside integer result mappings.
        if has_result && (!model.boolean_fields().is_empty() || envelope.body.parameters.iter().any(|ty|
            !matches!(ty, BodyType::Scalar(canonical_ast::ScalarType::U8 | canonical_ast::ScalarType::U16
                | canonical_ast::ScalarType::U32 | canonical_ast::ScalarType::U64 | canonical_ast::ScalarType::I8
                | canonical_ast::ScalarType::I16 | canonical_ast::ScalarType::I32 | canonical_ast::ScalarType::I64)))) {
            return Err(validation("record_result requires fixed integer parameters and fields"));
        }
        let mut body = syn::parse_str(&text.text).map_err(validation)?;
        FieldEncoding(&layout).visit_block_mut(&mut body);
        return Ok((text, envelope, CheckedRow {
            body, layouts: BTreeMap::from([(pin.to_owned(), layout)]),
        }));
    }
    let fields = match envelope.body.statements.as_slice() {
        [.., Statement::Return {
            value: Expression::RecordLiteral { fields, .. },
        }]
        | [.., Statement::Let {
            initializer: Expression::RecordLiteral { fields, .. },
            ..
        }, Statement::Return { .. }] => fields,
        _ => return Err(validation("missing checked record literal")),
    };
    let mut body: syn::Block = syn::parse_str(&text.text).map_err(validation)?;
    if has_result
        && (named_function_text::record_constructor_literal(&body).is_none()
            || envelope
                .body
                .parameters
                .iter()
                .chain(fields.iter().map(|f| &f.ty))
                .any(|ty| {
                    !matches!(
                        ty,
                        BodyType::Scalar(
                            canonical_ast::ScalarType::U8
                                | canonical_ast::ScalarType::U16
                                | canonical_ast::ScalarType::U32
                                | canonical_ast::ScalarType::U64
                                | canonical_ast::ScalarType::I8 | canonical_ast::ScalarType::I16
                                | canonical_ast::ScalarType::I32 | canonical_ast::ScalarType::I64
                        )
                    )
                }))
    {
        return Err(validation(
            "record_result requires the integer literal projection",
        ));
    }
    if fields.len() != declaration.fields.len() {
        return Err(validation(
            "record literal must initialize every declared field",
        ));
    }
    for field in fields {
        let declared = declaration
            .fields
            .iter()
            .find(|member| member.name == field.name)
            .ok_or_else(|| validation(format!("unknown record initializer {}", field.name)))?;
        if !matches!(&declared.kind, MemberType::Scalar(spelling)
            if canonical_ast::parse_body_type_annotation(spelling).map_err(validation)? == field.ty)
        {
            return Err(validation(format!(
                "record initializer type mismatch for {}",
                field.name
            )));
        }
    }

    // FUNCTION bodies use LLMLang cast spelling. The record_result proof
    // checks every cast and arithmetic bound before this Rust body executes.
    struct UnsignedCasts;
    impl VisitMut for UnsignedCasts {
        fn visit_expr_cast_mut(&mut self, cast: &mut syn::ExprCast) {
            syn::visit_mut::visit_expr_cast_mut(self, cast);
            let kind = match cast.ty.as_ref() {
                syn::Type::Path(path) => path.path.get_ident().map(ToString::to_string),
                _ => None,
            }
            .expect("checked unsigned cast");
            cast.ty =
                Box::new(syn::parse_str(&kind.to_ascii_lowercase()).expect("native unsigned type"));
        }
    }
    expand_calls(&mut body, &sites)?;
    UnsignedCasts.visit_block_mut(&mut body);
    FieldEncoding(&layout).visit_block_mut(&mut body);
    Ok((
        text,
        envelope,
        CheckedRow {
            body,
            layouts: BTreeMap::from([(pin.to_owned(), layout)]),
        },
    ))
}

enum Representation {
    Host,
    Selected,
    Cleanup,
}

/// Value constructors, member reads and their logical proofs share the
/// selected representation. Other operations require native-order storage
/// until their lowering supports field conversions.
pub(super) fn value_layout(
    package: &Package, pin: &str, operation: &str, allow_state: bool, target: native::Target<'_>,
) -> Result<(llmlang_spg::structure::Declaration, ExactLayout, String)> {
    checked_layout(package, pin, operation, allow_state, Representation::Selected, target)
}

pub(super) fn record_layout(
    package: &Package,
    pin: &str,
    operation: &str,
    allow_state: bool,
) -> Result<(llmlang_spg::structure::Declaration, ExactLayout, String)> {
    checked_layout(package, pin, operation, allow_state, Representation::Host, native::LINUX_X86_64)
}

pub(super) fn cleanup_layout(package: &Package, pin: &str)
    -> Result<(llmlang_spg::structure::Declaration, ExactLayout, String)>
{
    checked_layout(package, pin, "cleanup", true, Representation::Cleanup, native::LINUX_X86_64)
}

fn checked_layout(
    package: &Package, pin: &str, operation: &str, allow_state: bool, representation: Representation,
    target: native::Target<'_>,
)
    -> Result<(llmlang_spg::structure::Declaration, ExactLayout, String)>
{
    let declaration = native_record::declaration(package, pin)?;
    if !declaration.parents.is_empty()
        || declaration.variants.is_some()
        || declaration.resource.is_some()
        || declaration.cleanup.is_some() != matches!(representation, Representation::Cleanup)
        || (!allow_state && declaration.contract_hash.is_some())
    {
        return Err(validation(format!(
            "record {operation} requires a plain record without cleanup"
        )));
    }
    let abi = llmlang_spg::structure_layout::TargetAbiProfile::for_native_target(target)
        .map_err(validation)?;
    let layouts = changes::exact_layouts(package, &[])?;
    let expected = if matches!(representation, Representation::Selected)
        && declaration.contract_hash.is_none() && package.is_unified_profile()
    {
        package.select_declaration_layout(&layouts, pin, &abi)
            .map_err(validation)?.clone()
    } else {
        ExactLayout::derive_record(pin, &declaration, abi, Default::default(), |_| None)
            .map_err(validation)?
    };
    let type_hash = expected.type_hash().map_err(validation)?;
    let layout = package.tables["structure_types"]
        .get(&type_hash)
        .and_then(|row| row["layout_hash"].as_str())
        .ok_or_else(|| validation(format!("missing exact record {operation} layout")))?;
    if layouts.get(layout) != Some(&expected) {
        return Err(validation(format!(
            "record {operation} type does not match the declared target layout"
        )));
    }
    Ok((declaration, expected, type_hash))
}

/// Resolve a plain by-value record and compare its canonical member read
/// with the ordinary typed projector using the layout that native code emits.
pub(super) fn project_record(
    package: &Package,
    signature: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, AstEnvelope, CheckedRow)> {
    let suffix = named_function_text::record_suffix_parameters(&signature.typed);
    let (_, pin, result) = if let Some((dst, _, pin)) = suffix {
        (dst, pin, canonical_ast::ScalarType::Usize)
    } else {
        named_function_text::record_field_parameter(&signature.typed)
            .ok_or_else(|| validation("missing exact record projection signature"))?
    };
    changes::check_exact_function_contract(package, provided)?;
    let rules = super::record_result::ordinary_rules(package, provided);
    if let [rule] = rules.as_slice() {
        if suffix.is_none() || super::suffix_proof::padding(&signature.typed, rule).is_none() {
            return Err(validation("record projection requires its exact suffix contract"));
        }
    } else if suffix.is_some() || !rules.is_empty() {
        return Err(validation("record field projection requires an empty provided contract, or one exact suffix guarantee for a copy"));
    }
    if target != native::LINUX_X86_64 {
        return Err(validation("record field projection requires Linux x86-64 scope"));
    }
    let (declaration, expected, type_hash) = value_layout(package, pin, "field", false, target)?;
    let members = declaration.fields.iter().map(|field| {
        let llmlang_spg::structure::MemberType::Scalar(kind) = &field.kind else {
            return Err(validation("record field projection requires scalar members"));
        };
        Ok(canonical_ast::ExactRecordMember {
            name: field.name.clone(),
            ty: canonical_ast::parse_body_type_annotation(kind).map_err(validation)?,
        })
    }).collect::<Result<Vec<_>>>()?;
    if suffix.is_some() && members.iter().any(|member| member.ty != BodyType::Scalar(canonical_ast::ScalarType::U8)) {
        return Err(validation("record suffix requires a record of U8 fields"));
    }
    let text = NamedFunctionText::from_record_projection(source, signature, RecordFieldType {
        type_hash: type_hash.clone(), result,
    }).map_err(validation)?;
    let body: syn::Block = syn::parse_str(&text.text).map_err(validation)?;
    let records = BTreeMap::from([(pin.into(), canonical_ast::ExactRecordRevision {
        type_hash, members, constructible: false,
    })]);
    let checked = super::callable_source::project_named_record_field(package, signature.clone(), &body, records)?;
    let envelope = text.record_projection_body().map_err(validation)?
        .ok_or_else(|| validation("missing named record field body"))?;
    if checked != envelope.body {
        return Err(validation("named record field changes the typed AST or selected field type"));
    }
    let body = if let Some((dst, _, _)) = suffix {
        // Indices use the Rust slice index of the checked x86-64 target.
        // The public LLMLang result stays fixed-width USize.
        let dst = syn::parse_str::<syn::Ident>(dst).map_err(validation)?;
        let mut body = body;
        use syn::visit_mut::VisitMut;
        struct SliceIndices;
        impl VisitMut for SliceIndices {
            fn visit_type_mut(&mut self, kind: &mut syn::Type) {
                if matches!(kind, syn::Type::Path(path) if path.path.is_ident("USize")) {
                    *kind = syn::parse_quote!(usize);
                }
            }
        }
        SliceIndices.visit_block_mut(&mut body);
        let syn::Stmt::Local(length) = &mut body.stmts[0] else {
            return Err(validation("missing checked slice length binding"));
        };
        let init = length.init.as_mut().ok_or_else(|| validation("missing checked slice length"))?;
        init.expr = Box::new(syn::parse_quote!(<[u8]>::len(&*#dst)));
        syn::parse_quote!({ (|| -> usize #body)() as u64 })
    } else {
        body
    };
    let mut body = body;
    syn::visit_mut::VisitMut::visit_block_mut(&mut FieldEncoding(&expected), &mut body);
    Ok((text, envelope, CheckedRow { body, layouts: BTreeMap::from([(pin.into(), expected)]) }))
}

pub(super) struct CheckedRow {
    pub body: syn::Block,
    pub layouts: BTreeMap<String, ExactLayout>,
}

pub(super) fn checked_generic_sum(
    package: &Package, row: &Value, signature: &FunctionSignature,
) -> Result<CheckedRow> {
    // This earlier projection has its own exact named reader. Reuse its
    // check for declaration admission, selection and concrete replay.
    if llmlang_spg::named_function_text::result_option_parameter(&signature.typed).is_some()
        && !row["named_text"].is_null()
    {
        let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
        let provided = row["provided_contract_hash"].as_str()
            .ok_or_else(|| validation("missing Result-to-Option contract"))?;
        let body = check_option_projection(package, signature, provided, &text)?;
        let named = NamedFunctionText::from_result_option(&text.text, signature).map_err(validation)?;
        if named != text || row["canonical_body"] != serde_json::to_value(body)? {
            return Err(validation("stored Result projection does not match its exact typed body"));
        }
        return Ok(CheckedRow {
            body: syn::parse_str(&text.text).map_err(validation)?,
            layouts: BTreeMap::new(),
        });
    }
    if !llmlang_spg::named_function_text::parametric_sum::covers(&signature.typed) {
        return Err(validation("unsupported generic function declaration"));
    }
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    let provided = row["provided_contract_hash"].as_str()
        .ok_or_else(|| validation("missing generic sum contract"))?;
    let (named, body) = project_generic_sum(package, signature, provided, &text.text)?;
    if named != text || row["canonical_body"] != serde_json::to_value(&body)? {
        return Err(validation("stored generic sum disagrees with its exact typed body"));
    }
    Ok(CheckedRow {
        body: propagation::lower(&body.body, &text.text)?,
        layouts: BTreeMap::new(),
    })
}

pub(super) fn checked_row(package: &Package, row: &Value) -> Result<Option<CheckedRow>> {
    let signature = package.function_signature(row).map_err(validation)?;
    if row["canonical_body"]["body"]["kind"] == named_function_text::record_sum::KIND {
        let provided = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing record sum contract"))?;
        let source = row["named_text"]["text"].as_str().ok_or_else(|| validation("missing record sum source"))?;
        let named = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
        let (text, ast, checked) = project_record_sum(package, record_sum::Scope::Reopen(&named), &signature, provided, source,
            llmlang_spg::target_scope(row).map_err(validation)?)?;
        if serde_json::to_value(text)? != row["named_text"] || ast != row["canonical_body"] {
            return Err(validation("record sum differs from its exact typed projection"));
        }
        return Ok(Some(checked));
    }
    if row["canonical_body"]["body"]["kind"] == named_function_text::nominal::KIND {
        return Ok(Some(CheckedRow {
            body: nominal::lower(package, row)?,
            layouts: BTreeMap::new(),
        }));
    }
    if let Some(looping) = super::memory_read::kind(row) {
        return super::memory_read::native_stream::lower(package, row, looping).map(Some);
    }
    if super::record_call::tail(row) {
        return Ok(Some(super::record_call::checked(package, row)?.outcome));
    }
    if row["canonical_body"]["body"]["kind"] == named_function_text::parent_record::KIND {
        return Ok(Some(super::parent_record::checked(package, row)?.0));
    }
    if super::native_region::transaction::matches(row) {
        return Ok(Some(super::native_region::transaction::check(package,row)?.0));
    }
    if super::native_region::observes(row) {
        return Ok(Some(super::native_region::observation(package,row)?.0));
    }
    if super::native_region::unified(row) {
        return super::native_region::checked(package, row).map(Some);
    }
    if row["canonical_body"]["body"]["kind"] == named_function_text::record_mutation::KIND {
        let provided = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing mutation contract"))?;
        let source = row["named_text"]["text"].as_str().ok_or_else(|| validation("missing mutation source"))?;
        if let Some((text, ast, checked)) = project_sum_identity(package, &signature, provided, source,
            llmlang_spg::target_scope(row).map_err(validation)?)?
        {
            if serde_json::to_value(text)? != row["named_text"] || ast != row["canonical_body"] {
                return Err(validation("record identity differs from its exact typed projection"));
            }
            return Ok(Some(checked));
        }
        return Ok(Some(super::record_mutation::checked(package, row)?.0));
    }
    if row["named_text"]["record_constructor_type_hash"].is_string() {
        let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
        let provided = row["provided_contract_hash"].as_str()
            .ok_or_else(|| validation("missing record constructor contract"))?;
        let (checked_text, body, checked) = project_constructor(
            package, &signature, provided, &text.text, llmlang_spg::target_scope(row).map_err(validation)?,
        )?;
        if text != checked_text || row["canonical_body"] != serde_json::to_value(body)? {
            return Err(validation("stored record constructor does not match its exact typed projection"));
        }
        return Ok(Some(checked));
    }
    if concrete_sum(row, &signature.typed) && !row["named_text"].is_null() {
        let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
        let provided = row["provided_contract_hash"].as_str()
            .ok_or_else(|| validation("missing pure sum propagation contract"))?;
        let (checked_text, body) = project_sum_try(package, &signature, provided, &text.text, Some(&text))?;
        if text != checked_text || row["canonical_body"] != serde_json::to_value(&body)? {
            return Err(validation("stored sum propagation does not match its exact typed body"));
        }
        return Ok(Some(CheckedRow {
            body: propagation::lower(&body.body, &text.text)?,
            layouts: BTreeMap::new(),
        }));
    }
    if !row["named_text"]["record_field_type"].is_null() {
        let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
        let provided = row["provided_contract_hash"].as_str()
            .ok_or_else(|| validation("missing record field contract"))?;
        let target = llmlang_spg::target_scope(row).map_err(validation)?;
        let (checked_text, checked_body, checked) = project_record(
            package, &signature, provided, &text.text, target,
        )?;
        if text != checked_text || row["canonical_body"] != serde_json::to_value(checked_body)? {
            return Err(validation("stored record field does not match its exact typed projection"));
        }
        return Ok(Some(checked));
    }
    if llmlang_spg::named_function_text::parametric_sum::covers(&signature.typed)
        || (llmlang_spg::named_function_text::result_option_parameter(&signature.typed).is_some()
            && !row["named_text"].is_null())
    {
        return checked_generic_sum(package, row, &signature).map(Some);
    }
    if !signature.typed["result"]["result"].is_array() || row["named_text"].is_null() {
        return Ok(None);
    }
    let text: NamedFunctionText =
        serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    if text.record_outcome_body().map_err(validation)?.is_none() {
        return Ok(None);
    }
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing structural Result contract"))?;
    let target = llmlang_spg::target_scope(row).map_err(validation)?;
    let layouts = check_moves(package, &signature, provided, &text, target)?;
    let mut block: syn::Block = syn::parse_str(&text.text).map_err(validation)?;
    // The named locals carry the checked TypeHash. Rust's record symbol
    // uses the corresponding declaration pin, after the layout check.
    let payloads = signature.typed["result"]["result"]
        .as_array()
        .expect("checked Result");
    for (statement, payload) in block.stmts.iter_mut().zip(payloads) {
        let syn::Stmt::Local(local) = statement else {
            unreachable!("checked record move")
        };
        let syn::Pat::Type(typed) = &mut local.pat else {
            unreachable!("checked record type")
        };
        let symbol = native_record::symbol(
            payload["struct_impl_hash"]
                .as_str()
                .expect("checked payload"),
        );
        typed.ty = Box::new(syn::parse_quote!(#symbol));
    }
    Ok(Some(CheckedRow {
        body: block,
        layouts,
    }))
}

/// Resolve calls against the same catalog used for the emitted body.
/// Mixed values keep their source names until the target is selected.
pub(super) fn selected_calls(
    package: &Package, row: &Value, bindings: &native::CallBindings, target: native::Target<'_>,
    body: &mut syn::Block,
) -> Result<std::collections::BTreeSet<super::obligations::ResolvedCall>> {
    if record_sum::present(row) {
        return record_sum::linked_edges(package, row, bindings, target, body);
    }
    if nominal::external(row)?.is_some() {
        if target != native::LINUX_X86_64 { return Err(validation("wrong nominal package target")); }
        let calls = nominal::select(package, row, bindings)?;
        for (id, expected) in crate::obligations::rows(package, &BTreeMap::from([(
            row["impl_hash"].as_str().unwrap_or_default().to_string(), calls.iter().cloned().collect()
        )]))? {
            if package.tables["verification_obligations"].get(&id) != Some(&expected) {
                return Err(validation("nominal provider differs from selected call obligation"));
            }
        }
        return Ok(calls.into_iter().collect());
    }
    if nominal::forwarding(row) {
        if target != native::LINUX_X86_64 { return Err(validation("wrong nominal call target")); }
        return Ok(nominal::select(package, row, bindings)?.into_iter().collect());
    }
    if let Some(looping) = super::memory_read::kind(row) {
        return super::memory_read::native_stream::calls(package, row, bindings, target, looping);
    }
    Ok(Default::default())
}
