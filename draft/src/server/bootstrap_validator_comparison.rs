//! Compare the complete portable frame validator at its archived provider pins.

use super::{
    bootstrap_path::{check_private, direct},
    bootstrap_projector_equivalence::historical_body,
    bootstrap_tokens::OWNER,
    callable_source::project_named_byte_body,
    framing_projection::{emitted, Bootstrap},
    native, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::SIGNATURE,
        frame_validator_archive::{self, ARCHIVED_LAYOUT, PROVIDERS},
        AstEnvelope, ScalarBody, ACTIVE_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
        ACTIVE_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_STRIDE, ARCHIVED_BOOTSTRAP_CAPACITY,
        ARCHIVED_BOOTSTRAP_SIGNED_READ, ARCHIVED_BOOTSTRAP_STRIDE, AST_ENCODING_VERSION,
        BOOTSTRAP_LENGTH_CONTRACT as CONTRACT, BOOTSTRAP_SCALAR_FRAME_VALIDATOR,
    },
    named_function_text::{signed_read_body, NamedFunctionText},
    semantic_identity::{body_hash, SemanticFunction},
    FunctionSignature, Manifest, CALLABLE_EFFECTS_LANGUAGE_VERSION,
};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Block, Expr, ExprCall, File, ItemFn, Lit, LitStr, TypePath,
};

pub(super) const IMPLEMENTATION: &str = BOOTSTRAP_SCALAR_FRAME_VALIDATOR;
const SIGNATURE_PIN: &str = "83299827cf2d043bcf0045720fa34cdd81dbfaa4b1f35ef87e39619e6762e939";
const FRAME_ENTRY: &str = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45";
const HELPER_ENTRY: &str = "71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0";
const DIRECT: [(&str, usize); 4] = [
    (ARCHIVED_BOOTSTRAP_CAPACITY, 2),
    (ARCHIVED_LAYOUT, 2),
    (ARCHIVED_BOOTSTRAP_STRIDE, 1),
    (ARCHIVED_BOOTSTRAP_SIGNED_READ, 2),
];
const VALIDATOR_CALLS: [&str; 5] = [
    ARCHIVED_BOOTSTRAP_CAPACITY,
    ARCHIVED_BOOTSTRAP_CAPACITY,
    ARCHIVED_LAYOUT,
    ARCHIVED_BOOTSTRAP_STRIDE,
    ARCHIVED_BOOTSTRAP_SIGNED_READ,
];

/// Replay both incoming calls and all four outgoing private portable requirements.
fn check_archive(package: &Package, bootstrap: &Bootstrap) -> Result<()> {
    check_private(package, bootstrap, OWNER, IMPLEMENTATION, SIGNATURE, 2, 4)?;
    let row = &package.tables["functions"][IMPLEMENTATION];
    if row["function_signature_hash"] != SIGNATURE_PIN
        || !native::slice_len_is_intrinsic(
            &package.manifest.language_version,
            &bootstrap.bindings.interfaces[IMPLEMENTATION],
        )
        || ![FRAME_ENTRY, HELPER_ENTRY]
            .into_iter()
            .all(|caller| direct(bootstrap, caller, IMPLEMENTATION))
        || !DIRECT
            .into_iter()
            .all(|(callee, _)| direct(bootstrap, IMPLEMENTATION, callee))
    {
        return Err(validation(
            "changed archived frame validator signature or call closure",
        ));
    }
    for (pin, expected) in [
        (
            ARCHIVED_BOOTSTRAP_CAPACITY,
            "(length: I32, capacity: I32) -> I32",
        ),
        (ARCHIVED_LAYOUT, "(input: ByteSlice, count: I32) -> I32"),
        (ARCHIVED_BOOTSTRAP_STRIDE, "(index: I32) -> I32"),
        (
            ARCHIVED_BOOTSTRAP_SIGNED_READ,
            "(input: ByteSlice, offset: I32) -> I32",
        ),
    ] {
        let provider = &package.tables["functions"][pin];
        let signature = package.function_signature(provider).map_err(validation)?;
        if llmlang_spg::target_scope(provider).map_err(validation)? != ("", "")
            || provider["provided_contract_hash"] != CONTRACT
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
                != expected
        {
            return Err(validation(format!(
                "changed archived frame validator provider {pin}"
            )));
        }
    }
    Ok(())
}

struct RestoreRustAliases;

impl VisitMut for RestoreRustAliases {
    fn visit_type_path_mut(&mut self, value: &mut TypePath) {
        if value.qself.is_none() && value.path.is_ident("i32") {
            *value = parse_quote!(I32);
        } else if value.qself.is_none() && value.path.is_ident("u8") {
            *value = parse_quote!(U8);
        }
        visit_mut::visit_type_path_mut(self, value);
    }
}

/// Recognize the private emitted function and invert only the historical call and type veneers.
fn archived_body(file: &File) -> Result<Block> {
    let symbol = native::source_symbol(IMPLEMENTATION);
    let expected: syn::Signature = parse_quote!(fn #symbol(input: &[u8], callee_arity: u8) -> bool);
    let item: &ItemFn = emitted(file, symbol)?;
    if !item.attrs.is_empty()
        || !matches!(item.vis, syn::Visibility::Inherited)
        || item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(validation(
            "changed archived frame validator emission signature",
        ));
    }
    crate::stdlib_projection::require_item(
        &file.items,
        quote!(
            type Usize = usize;
        ),
    )?;
    let mut body = historical_body(item, &DIRECT)?;
    RestoreRustAliases.visit_block_mut(&mut body);
    Ok(body)
}

#[derive(Default)]
struct NormalizeProviderPins {
    found: Vec<String>,
}

impl VisitMut for NormalizeProviderPins {
    fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
        if matches!(call.func.as_ref(), Expr::Path(path) if path.path.is_ident("call")) {
            if let Some(Expr::Lit(value)) = call.args.first_mut() {
                if let Lit::Str(pin) = &mut value.lit {
                    let archive = pin.value();
                    self.found.push(archive.clone());
                    if let Some((_, normalized)) =
                        PROVIDERS.iter().find(|(from, _)| *from == archive)
                    {
                        *pin = LitStr::new(normalized, pin.span());
                    }
                }
            }
        }
        visit_mut::visit_expr_call_mut(self, call);
    }

    fn visit_type_path_mut(&mut self, value: &mut TypePath) {
        if value.qself.is_none() && value.path.is_ident("Usize") {
            *value = parse_quote!(USize);
        }
        visit_mut::visit_type_path_mut(self, value);
    }
}

/// Normalize only the four exact historical pins for the existing typed projector.
fn normalize(mut body: Block, ordered_calls: &[&str]) -> Result<Block> {
    let mut visitor = NormalizeProviderPins::default();
    visitor.visit_block_mut(&mut body);
    if visitor
        .found
        .iter()
        .map(String::as_str)
        .ne(ordered_calls.iter().copied())
    {
        return Err(validation(
            "changed archived frame validator call order or pin",
        ));
    }
    Ok(body)
}

/// Parse the original provider body by its historical implementation.
fn source_body(package: &Package, implementation: &str) -> Result<Block> {
    let source = package.tables["functions"][implementation]["canonical_body"]
        .as_str()
        .ok_or_else(|| {
            validation(format!(
                "missing archived frame validator source {implementation}"
            ))
        })?;
    syn::parse_str(source).map_err(validation)
}

/// Reconstruct the comparison projector's providers in a local package without publishing it.
fn projection_context(archive: &Package) -> Result<Package> {
    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let mut package = Package::empty(manifest)
        .as_unified_profile()
        .map_err(validation)?;
    package
        .tables
        .get_mut("contracts")
        .expect("unified contracts")
        .insert(
            CONTRACT.into(),
            json!({"contract_hash": CONTRACT, "contract_kind": "function"}),
        );
    for (original, normalized, calls) in [
        (ARCHIVED_BOOTSTRAP_STRIDE, ACTIVE_BOOTSTRAP_STRIDE, &[][..]),
        (
            ARCHIVED_BOOTSTRAP_SIGNED_READ,
            ACTIVE_BOOTSTRAP_SIGNED_READ,
            &[][..],
        ),
        (
            ARCHIVED_LAYOUT,
            ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
            &[
                ARCHIVED_BOOTSTRAP_STRIDE,
                ARCHIVED_BOOTSTRAP_SIGNED_READ,
                ARCHIVED_BOOTSTRAP_SIGNED_READ,
            ][..],
        ),
        (
            ARCHIVED_BOOTSTRAP_CAPACITY,
            ACTIVE_BOOTSTRAP_CAPACITY,
            &[][..],
        ),
    ] {
        let prior = &archive.tables["functions"][original];
        let prototype = archive.function_signature(prior).map_err(validation)?;
        let body = normalize(source_body(archive, original)?, calls)?;
        let (image, named) = match original {
            ARCHIVED_LAYOUT => {
                let named =
                    NamedFunctionText::from_frame_layout(body.into_token_stream(), &prototype)
                        .map_err(validation)?
                        .ok_or_else(|| validation("missing normalized archival layout text"))?;
                let (envelope, _) = named
                    .frame_layout_body()
                    .map_err(validation)?
                    .ok_or_else(|| validation("missing normalized archival layout body"))?;
                (envelope.body, named)
            }
            ARCHIVED_BOOTSTRAP_CAPACITY => {
                let named =
                    NamedFunctionText::from_frame_scalar(body.to_token_stream(), &prototype)
                        .map_err(validation)?
                        .ok_or_else(|| validation("missing normalized archival capacity text"))?;
                (
                    project_named_byte_body(&package, prototype.clone(), &body)?,
                    named,
                )
            }
            _ => {
                let named = NamedFunctionText::from_source_tokens(body.to_token_stream())
                    .map_err(validation)?;
                let image = if original == ARCHIVED_BOOTSTRAP_SIGNED_READ {
                    signed_read_body()
                } else {
                    project_named_byte_body(&package, prototype.clone(), &body)?
                };
                (image, named)
            }
        };
        let pin = package
            .stage_function_signature(&prototype.typed)
            .map_err(validation)?;
        let envelope = serde_json::to_value(AstEnvelope {
            encoding_version: AST_ENCODING_VERSION,
            body: image,
        })?;
        let mut function =
            SemanticFunction::new(&pin, envelope, CONTRACT, "", "").map_err(validation)?;
        function.named_text = Some(named);
        if function.impl_hash != normalized {
            return Err(validation(format!(
                "changed normalized archival frame provider {original}"
            )));
        }
        package
            .tables
            .get_mut("functions")
            .expect("unified functions")
            .insert(normalized.into(), function.to_row().map_err(validation)?);
    }
    Ok(package)
}

/// Independently project both bodies, then restore the historical references in the comparison AST.
pub(super) fn compare(
    archive: &Package,
    bootstrap: &Bootstrap,
    file: &File,
) -> Result<(String, String)> {
    check_archive(archive, bootstrap)?;
    let source = source_body(archive, IMPLEMENTATION)?;
    let historical = archived_body(file)?;
    if historical.to_token_stream().to_string() != source.to_token_stream().to_string() {
        return Err(validation(
            "archived frame validator emission differs from its complete stored source",
        ));
    }
    let package = projection_context(archive)?;
    let signature = archive
        .function_signature(&archive.tables["functions"][IMPLEMENTATION])
        .map_err(validation)?;
    let project = |body: Block| -> Result<ScalarBody> {
        let normalized = normalize(body, &VALIDATOR_CALLS)?;
        project_named_byte_body(&package, signature.clone(), &normalized)
    };
    let old =
        frame_validator_archive::comparison_body(&project(historical)?).map_err(validation)?;
    let named =
        frame_validator_archive::comparison_body(&project(source.clone())?).map_err(validation)?;
    let tokens = source.into_token_stream().to_string();
    for (original, changed) in [
        ("(Ok (1) , Ok (1))", "(Ok (1) , Ok (0))"),
        ("1284_i32", "1285_i32"),
        ("value >= 0", "value > 0"),
        ("second == block_end", "second != block_end"),
        ("kinds [block_start] = 0", "kinds [block_start] = b'i'"),
        ("kinds [count - 1] == b'i'", "kinds [count - 1] == b'b'"),
    ] {
        let mutated = tokens.replacen(original, changed, 1);
        if mutated == tokens
            || project(syn::parse_str(&mutated).map_err(validation)?)
                .is_ok_and(|body| frame_validator_archive::comparison_body(&body).is_ok())
        {
            return Err(validation(format!(
                "archived frame validator accepted changed source: {original}"
            )));
        }
    }
    let mut wrong_pin = named.clone();
    let reference = &mut wrong_pin["body"]["validator"]["statements"][3]["statements"][0]
        ["scrutinee"]["reference"];
    if reference["impl_hash"] != ARCHIVED_BOOTSTRAP_CAPACITY {
        return Err(validation(
            "missing archived frame validator capacity reference",
        ));
    }
    reference["impl_hash"] = json!(ACTIVE_BOOTSTRAP_CAPACITY);
    if body_hash(&wrong_pin).is_ok() {
        return Err(validation(
            "archived frame validator accepted a changed capacity reference",
        ));
    }
    check_comparison_only(&package.manifest, &signature, &named)?;
    Ok((
        body_hash(&old).map_err(validation)?,
        body_hash(&named).map_err(validation)?,
    ))
}

/// Verify production storage and both graph entry points still reject the comparison body.
fn check_comparison_only(
    manifest: &Manifest,
    signature: &FunctionSignature,
    body: &Value,
) -> Result<()> {
    let mut candidate = Package::empty(manifest.clone())
        .as_unified_profile()
        .map_err(validation)?;
    let pin = candidate
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    let function =
        SemanticFunction::new(&pin, body.clone(), CONTRACT, "", "").map_err(validation)?;
    let row = function.to_row().map_err(validation)?;
    let storage =
        llmlang_spg::unified_record_proto_json(manifest, "functions", &function.impl_hash, &row);
    candidate
        .tables
        .get_mut("functions")
        .expect("unified functions")
        .insert(function.impl_hash, row);
    for result in [
        storage.map(|_| ()),
        llmlang_spg::Graph::from_named_package(&candidate, Some(OWNER)).map(|_| ()),
        llmlang_spg::Graph::from_linked_package(&candidate, Some(OWNER)).map(|_| ()),
    ] {
        if !result.is_err_and(|error| error.to_string().contains("only for comparison")) {
            return Err(validation(
                "archived frame validator reached production storage or graph admission",
            ));
        }
    }
    Ok(())
}
