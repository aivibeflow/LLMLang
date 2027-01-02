//! Source-member replay for the ordinary validator. The reference form is
//! used only as a typed schema. All five executable pins are member-local.
use super::{member_pin, ordinary_validator as ordinary, Form, NamedFunctionText};
use crate::{
    canonical_ast::{
        self as ast, verification_ir::frame_validator::entry_composition::call_schema, AstEnvelope,
        DirectCall, ScalarBody, empty_length_contract as EMPTY,
    },
    invalid,
    semantic_identity::SemanticFunction,
    Result,
};
use std::sync::OnceLock;

pub(crate) fn layout_pins(member: &str) -> Result<[String; 2]> {
    Ok([
        member_pin(
            member, "(index: I32) -> I32", Form::FrameOffset,
            &[], super::frame_scalar_body(true),
        )?,
        member_pin(
            member, "(input: ByteSlice, offset: I32) -> I32", Form::SignedRead,
            &[("__bytes", "input")],
            super::signed_read_body(),
        )?,
    ])
}

// Keep leaf construction separate. Checking the projected layout itself
// needs the checked stride and the signed reader, never the reverse.
fn portable_leaves() -> &'static [String; 2] {
    static MODEL: OnceLock<[String; 2]> = OnceLock::new();
    MODEL.get_or_init(|| layout_pins("").expect("portable frame leaf models"))
}

pub fn portable_frame_stride() -> &'static str {
    &portable_leaves()[0]
}

pub fn portable_frame_signed_read() -> &'static str {
    &portable_leaves()[1]
}

fn portable_providers() -> &'static [String; 2] {
    static MODEL: OnceLock<[String; 2]> = OnceLock::new();
    MODEL.get_or_init(|| provider_pins("", portable_frame_stride(), portable_frame_signed_read())
        .expect("portable validator provider models"))
}

pub fn portable_frame_capacity() -> &'static str {
    &portable_providers()[0]
}

pub fn portable_frame_layout() -> &'static str {
    &portable_providers()[1]
}

pub fn pins(member: &str) -> Result<[&'static str; 5]> {
    static C: OnceLock<[String; 2]> = OnceLock::new();
    static RUST: OnceLock<[String; 2]> = OnceLock::new();
    let cache = match member {
        "c-lang" => &C,
        "rust-lang" => &RUST,
        _ => return Err(invalid("unsupported validator source member")),
    };
    let [stride, reader] = ast::source_layout_pins(member)?;
    if cache.get().is_none() {
        let _ = cache.set(provider_pins(member, stride, reader)?);
    }
    let [capacity, layout] = cache.get().expect("initialized");
    Ok([capacity, capacity, layout, stride, reader])
}

fn provider_pins(member: &str, stride: &str, reader: &str) -> Result<[String; 2]> {
    let edge = |id: &str| DirectCall {
        impl_hash: id.into(),
        required_contract_hash: EMPTY().into(),
    };
    Ok([
        member_pin(
            member, "(length: I32, capacity: I32) -> I32", Form::FrameCapacity,
            &[],
            super::frame_scalar_body(false),
        )?,
        member_pin(
            member, "(input: ByteSlice, count: I32) -> I32", Form::FrameLayout,
            &[
                ("__result", "value"), ("__frame_stride", stride), ("__frame_read", reader),
                ("__frame_contract", EMPTY()),
            ],
            ast::frame_layout::project(edge(stride), edge(reader))?.body,
        )?,
    ])
}

fn change(body: &ScalarBody, member: &str, forward: bool) -> Result<ScalarBody> {
    let mut value = serde_json::to_value(body)?;
    for ((path, original), selected) in call_schema().into_iter().zip(pins(member)?) {
        let (before, after) = if forward {
            (original, selected)
        } else {
            (selected, original)
        };
        let call = value
            .pointer_mut(&path[5..])
            .ok_or_else(|| invalid("missing validator site"))?;
        if call["kind"] != "direct_call"
            || call["reference"]["impl_hash"] != before
            || call["reference"]["required_contract_hash"] != EMPTY()
        {
            return Err(invalid(
                "validator call differs from exact member pin or contract",
            ));
        }
        call["reference"]["impl_hash"] = after.into();
    }
    Ok(serde_json::from_value(value)?)
}

pub fn reference(body: &ScalarBody, member: &str) -> Result<AstEnvelope> {
    let original = change(body, member, false)?;
    if original.body_hash()? != ast::frame_validator::ordinary_frame_body_hash()
        || change(&original, member, true)? != *body
    {
        return Err(invalid("validator member changes the typed program"));
    }
    Ok(AstEnvelope {
        encoding_version: ast::AST_ENCODING_VERSION,
        body: original,
    })
}

pub(crate) fn exact_body(body: &ScalarBody) -> bool {
    if body.statements.len() < 24
        || !matches!(body.statements.get(3),Some(ast::Statement::Let{initializer:ast::Expression::DirectCall{reference,..},..}) if reference.impl_hash!=ast::portable_frame_capacity())
        || body.result != ast::BodyType::Scalar(ast::ScalarType::Bool)
    {
        return false;
    }
    ["c-lang", "rust-lang"]
        .into_iter()
        .any(|member| reference(body, member).is_ok())
}

pub(super) fn wire(text: &NamedFunctionText, contract: &str) -> Result<Option<AstEnvelope>> {
    for member in ["c-lang", "rust-lang"] {
        let selected = pins(member)?;
        if !text.text.contains(selected[0]) {
            continue;
        }
        let mut schema = text.clone();
        for i in [0, 2, 3, 4] {
            let literal = format!("call(\"{}\"", selected[i]);
            if schema.text.matches(&literal).count() != if i == 0 { 2 } else { 1 } {
                return Err(invalid(
                    "validator source requires five exact selected calls",
                ));
            }
            schema.text = schema
                .text
                .replace(&literal, &format!("call(\"{}\"", call_schema()[i].1));
        }
        let mut projected = ordinary::schema_body(&schema, contract)?;
        projected.body = change(&projected.body, member, true)?;
        projected.validate()?;
        return Ok(Some(projected));
    }
    Ok(None)
}

/// Construct a candidate, without granting provider proof or publication.
pub fn candidate(signature: &str, source: &str, member: &str) -> Result<SemanticFunction> {
    let text = ordinary::named(source)?;
    let envelope = wire(&text, EMPTY())?
        .ok_or_else(|| invalid("validator requires portable scope or exact member pins"))?;
    reference(&envelope.body, member)?;
    SemanticFunction::from_projection(
        signature,
        serde_json::to_value(envelope)?,
        EMPTY(),
        "",
        member,
        Some(text),
    )
}

/// Reconstruct the checked source deductions from the actual member and
/// provider bodies. Package selection and independent jobs remain mandatory.
pub fn deductions(
    function: &SemanticFunction,
    signature: &crate::FunctionSignature,
    providers: [&ScalarBody; 4],
) -> Result<serde_json::Value> {
    use ast::{
        frame_validator::{dispatch::transition, vir_prefix},
        verification_ir::frame_validator::project_language,
    };
    use serde_json::json;
    function.validate()?;
    let member = &function.os;
    let envelope: AstEnvelope = serde_json::from_value(function.canonical_body.clone())?;
    let original = reference(&envelope.body, member)?;
    let vir = project_language(&original, signature)?;
    let body = &original.body;
    let correspondence = vir.check_correspondence(body)?;
    let source = vir.check_member_source(member, providers)?;
    let transitions = transition::check(body)?;
    let entry = vir.check_entry_composition(body, &source, &transitions)?;
    let header = vir_prefix::header::project_header(body)?;
    let bounds = vir_prefix::header_bounds::generate(&header)?;
    let reads = vir_prefix::header_bounds::check(body, &bounds, 9)?;
    let mut sites = Vec::new();
    for ((literal, path), pin) in vir.calls().zip(pins(member)?) {
        let call = function
            .canonical_body
            .pointer(path)
            .ok_or_else(|| invalid("missing typed call"))?;
        if call["reference"]["impl_hash"] != pin
            || call["reference"]["required_contract_hash"] != literal.required_contract_hash
        {
            return Err(invalid("typed validator call changed"));
        }
        sites
            .push(json!({"path":path,"reference":call["reference"],"signature":call["signature"]}));
    }
    if sites.len() != call_schema().len() {
        return Err(invalid("incomplete validator sites"));
    }
    let terms = serde_json::to_value(&vir)?;
    Ok(
        json!({"schema_body":body.body_hash()?,"sites":sites,"entry":entry,
        "obligations":terms["obligations"], "correspondence":correspondence,
        "vir_digest":crate::semantic_identity::identity("validator-source-terms/v1",&terms)?,
        "header_offsets":reads,"capacity":header.capacity,"source":source,"transitions":transitions}),
    )
}

#[test]
fn portable_models_match_checked_rows() -> Result<()> {
    use ast::frame_validator::{layout_facts, reader_facts, scalar_facts};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/bootstrap_rust_compiller");
    let package = crate::load(&root, &[crate::CALLABLE_EFFECTS_LANGUAGE_VERSION], Default::default())?;
    let body = |pin: &str| -> Result<ScalarBody> {
        let row = package.tables["functions"].get(pin)
            .ok_or_else(|| invalid(format!("missing model {pin}")))?;
        let function = SemanticFunction::from_row(pin, row)?;
        assert!(function.arch.is_empty() && function.os.is_empty());
        assert_eq!(function.provided_contract_hash, EMPTY());
        Ok(serde_json::from_value::<AstEnvelope>(function.canonical_body)?.body)
    };
    let capacity = body(portable_frame_capacity())?;
    let stride = body(portable_frame_stride())?;
    let reader = body(portable_frame_signed_read())?;
    let layout = body(portable_frame_layout())?;
    scalar_facts::checked_capacity(&capacity)?;
    scalar_facts::checked_stride(&stride)?;
    reader_facts::checked_reader(&reader)?;
    layout_facts::checked_layout(&layout)?;
    assert!(reader_facts::checked_reader(&layout).is_err());
    assert!(layout_facts::checked_layout(&reader).is_err());
    assert_eq!(body(ast::portable_length_field())?, super::field_end_body());
    let guard = ast::portable_operand_guard();
    let row = &package.tables["functions"][guard];
    let named = SemanticFunction::from_row(guard, row)?.named_text.expect("named writer");
    assert!(named.is_stored_token_guard());
    let (projected, scanner) = named.token_consumer(&package.function_signature(row)?)?;
    assert_eq!(projected.body, body(guard)?);
    assert_eq!(scanner.required_contract_hash, EMPTY());
    assert_eq!(body(&scanner.impl_hash)?, super::token_scan_body());
    for member in ["c-lang", "rust-lang"] {
        let selected = pins(member)?;
        assert!(call_schema().iter().zip(selected).all(|((_, model), pin)| *model != pin));
    }
    Ok(())
}
