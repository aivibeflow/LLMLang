//! Lower exact record revisions within their declaring package's Rust module.

mod tagged;

use super::{native, native_constant, validation, Package, Result, ServerError};
use llmlang_spg::structure::{CopyPolicy, Declaration, MemberType};
use llmlang_spg::structure_layout::{ByteOrder, ExactLayout};
use llmlang_spg::{Graph, EXACT_LAYOUTS_LANGUAGE_VERSION};
use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use syn::{
    ext::IdentExt, parse_quote,
    visit_mut::{self, VisitMut},
    Block, ExprStruct, Ident, Member, Path, Type, TypePath,
};

/// Emit the affine descriptor take and its guarded callback for a resource record.
pub(super) fn resource_release_method(field: &Ident) -> syn::ImplItemFn {
    parse_quote! {
        pub(super) fn __llmlang_resource_release(
            &mut self,
            release: impl FnOnce(i32) -> isize,
        ) -> i64 {
            let acquired = core::mem::replace(&mut self.#field, -1);
            if acquired == -1 {
                return 0;
            }
            release(acquired) as i64
        }
    }
}

/// Emit the checked release comparison inside the descriptor's defining module.
pub(super) fn checked_resource_release_method(field: &Ident) -> syn::ImplItemFn {
    parse_quote! {
        pub(super) fn __llmlang_resource_release_checked<E>(
            &mut self,
            release: impl FnOnce(i32) -> core::result::Result<i64, E>,
        ) -> core::result::Result<(), E> {
            let acquired = core::mem::replace(&mut self.#field, -1);
            if acquired == -1 {
                return core::result::Result::Ok(());
            }
            let _ = release(acquired)?;
            core::result::Result::Ok(())
        }
    }
}

fn named_path(path: &Path) -> Option<String> {
    let first = path.segments.first()?;
    if first.ident != "record"
        || path.leading_colon.is_some()
        || path.segments.len() < 3
        || path
            .segments
            .iter()
            .any(|segment| !segment.arguments.is_empty())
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

fn authoring_paths(
    source: &str,
    map: &mut dyn FnMut(&str) -> Result<Option<String>>,
) -> Result<Option<Block>> {
    struct Paths<'a> {
        map: &'a mut dyn FnMut(&str) -> Result<Option<String>>,
        error: Option<ServerError>,
        changed: bool,
    }

    impl Paths<'_> {
        fn resolve(&mut self, path: &mut Path) {
            if let Some(name) = named_path(path) {
                match (self.map)(&name) {
                    Ok(Some(hash)) => {
                        let ident = symbol(&hash);
                        *path = parse_quote!(#ident);
                        self.changed = true;
                    }
                    Ok(None) => {}
                    Err(error) => {
                        self.error.get_or_insert(error);
                    }
                }
            }
        }
    }

    impl Paths<'_> {
        fn resolve_variant(&mut self, path: &mut Path) {
            if path.segments.len() < 4 || path.segments.first().is_none_or(|part| part.ident != "record") {
                return;
            }
            let mut prefix = path.clone();
            let variant = prefix.segments.pop().expect("variant segment").into_value();
            prefix.segments.pop_punct();
            if !variant.arguments.is_empty() {
                return;
            }
            self.resolve(&mut prefix);
            if prefix.get_ident().is_some() {
                prefix.segments.push(variant);
                *path = prefix;
            }
        }
    }

    impl VisitMut for Paths<'_> {
        fn visit_path_mut(&mut self, path: &mut Path) {
            self.resolve_variant(path);
            visit_mut::visit_path_mut(self, path);
        }

        fn visit_expr_struct_mut(&mut self, record: &mut ExprStruct) {
            if record.qself.is_none() {
                self.resolve(&mut record.path);
            }
            visit_mut::visit_expr_struct_mut(self, record);
        }

        fn visit_type_path_mut(&mut self, kind: &mut TypePath) {
            if kind.qself.is_none() {
                self.resolve(&mut kind.path);
            }
            visit_mut::visit_type_path_mut(self, kind);
        }
    }

    if !source.contains("record") {
        return Ok(None);
    }
    let tokens: TokenStream = source.parse().map_err(validation)?;
    if !llmlang_spg::structure::contains_named_source_record(tokens.clone()) {
        return Ok(None);
    }
    let mut body: Block = syn::parse2(tokens).map_err(validation)?;
    let mut paths = Paths {
        map,
        error: None,
        changed: false,
    };
    paths.visit_block_mut(&mut body);
    if let Some(error) = paths.error {
        return Err(error);
    }
    Ok(paths.changed.then_some(body))
}

pub(super) fn authored_names(source: &str) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    authoring_paths(source, &mut |name| {
        names.insert(name.to_owned());
        Ok(None)
    })?;
    Ok(names)
}

pub(super) fn canonicalize(
    source: &str,
    resolve: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<Option<String>> {
    Ok(
        authoring_paths(source, &mut |name| resolve(name).map(Some))?
            .map(|body| quote!(#body).to_string()),
    )
}

pub(super) fn exact_path(path: &Path) -> Option<String> {
    let ident = path.get_ident()?.to_string();
    llmlang_spg::structure::source_record_pin(&ident).map(str::to_owned)
}

pub(super) fn exact_record_literal(mut value: &syn::Expr) -> Option<String> {
    while let syn::Expr::Paren(parenthesized) = value {
        value = &parenthesized.expr;
    }
    let syn::Expr::Struct(record) = value else { return None };
    exact_path(&record.path)
}

fn local_name(expr: &syn::Expr) -> Option<String> {
    match expr {
        syn::Expr::Paren(p) => local_name(&p.expr),
        syn::Expr::Path(path) if path.qself.is_none() => Some(path.path.get_ident()?.unraw().to_string()),
        _ => None,
    }
}

/// A use alone does not prove a move out of the coroutine. Follow a definite
/// return through simple moves. An intervening early exit or suspension can
/// still destroy the old owner (including cancellation while parked).
pub(super) fn scope_owned_records(
    package: &Package, block: &Block, root: bool, parameters: &BTreeMap<String, String>,
    initializer: impl Fn(&syn::Expr) -> BTreeSet<String>,
) -> Result<BTreeSet<String>> {
    let mut records = BTreeSet::new();
    let mut steps = block.stmts.as_slice();
    let mut transferred = None;
    if root {
        if let Some((syn::Stmt::Expr(expr, semi), rest)) = steps.split_last() {
            transferred = match expr {
                syn::Expr::Return(r) => r.expr.as_deref().and_then(local_name),
                _ if semi.is_none() => local_name(expr),
                _ => None,
            };
            if transferred.is_some() {
                steps = rest;
            }
        }
    }
    let mut updated = BTreeSet::new();
    for statement in steps.iter().rev() {
        match statement {
            syn::Stmt::Local(local) => {
                let Some(init) = &local.init else {
                    transferred = None;
                    continue;
                };
                let moves_out = matches!(&local.pat, syn::Pat::Ident(binding)
                    if binding.by_ref.is_none() && binding.subpat.is_none() && init.diverge.is_none()
                    && transferred.as_ref() == Some(&binding.ident.unraw().to_string()));
                for hash in initializer(&init.expr) {
                    if !moves_out || !updated.is_empty() && !scalar_updates(package, &hash, &updated)? {
                        records.insert(hash);
                    }
                }
                if moves_out {
                    transferred = local_name(&init.expr);
                } else if !matches!(init.expr.as_ref(), syn::Expr::Lit(_) | syn::Expr::Path(_)) {
                    transferred = None;
                }
            }
            syn::Stmt::Expr(syn::Expr::Assign(assignment), Some(_)) => {
                if let Some((owner, field)) = exclusive_field_place(&assignment.left) {
                    if transferred.as_ref() == Some(&owner.unraw().to_string())
                        && matches!(assignment.right.as_ref(), syn::Expr::Lit(_))
                    {
                        updated.insert(field.unraw().to_string());
                        continue;
                    }
                }
                transferred = None;
            }
            _ => transferred = None,
        }
    }
    if root {
        for (name, hash) in parameters {
            if transferred.as_ref() != Some(name) || !updated.is_empty() && !scalar_updates(package, hash, &updated)? {
                records.insert(hash.clone());
            }
        }
    }
    Ok(records)
}

fn scalar_updates(package: &Package, hash: &str, fields: &BTreeSet<String>) -> Result<bool> {
    let record = declaration(package, hash)?;
    Ok(fields.iter().all(|name| {
        record.fields.iter().any(|field| field.name == *name && matches!(field.kind, MemberType::Scalar(_)))
    }))
}

fn exclusive_field_place(place: &syn::Expr) -> Option<(&Ident, &Ident)> {
    let syn::Expr::Field(field) = place else { return None };
    let Member::Named(member) = &field.member else { return None };
    let syn::Expr::Paren(base) = field.base.as_ref() else { return None };
    let syn::Expr::Reference(reference) = base.expr.as_ref() else { return None };
    reference.mutability.as_ref()?;
    let syn::Expr::Path(path) = reference.expr.as_ref() else { return None };
    if path.qself.is_some() {
        return None;
    }
    Some((path.path.get_ident()?, member))
}

/// `size_of` takes one explicit, exact C record type and no value operands.
pub(super) fn size_query(call: &syn::ExprCall) -> Option<String> {
    let syn::Expr::Path(callee) = call.func.as_ref() else { return None };
    if callee.qself.is_some() || !callee.attrs.is_empty() || !call.attrs.is_empty()
        || callee.path.leading_colon.is_some() || callee.path.segments.len() != 1
        || !call.args.is_empty()
    {
        return None;
    }
    let segment = callee.path.segments.first()?;
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else { return None };
    if segment.ident != "size_of" || arguments.colon2_token.is_none() || arguments.args.len() != 1 {
        return None;
    }
    let syn::GenericArgument::Type(Type::Path(record)) = arguments.args.first()? else { return None };
    if record.qself.is_some() {
        return None;
    }
    exact_path(&record.path)
}

pub(super) fn size_type_hash<'a>(package: &'a Package, record: &str) -> Result<&'a str> {
    if declaration(package, record)?.variants.is_some() {
        return Err(validation("size_of requires a C record layout"));
    }
    package.tables["structures"][record]["type_hash"]
        .as_str()
        .ok_or_else(|| validation("missing record type for size_of"))
}

pub(super) fn uses_source(version: &str, source: &str) -> bool {
    version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        && llmlang_spg::structure::body_record_pins(source).is_ok_and(|pins| !pins.is_empty())
}

pub(super) fn symbol(hash: &str) -> Ident {
    format_ident!("Record_{hash}")
}

pub(super) fn byte_order_methods(order: ByteOrder) -> Option<(Ident, Ident)> {
    match order {
        ByteOrder::Le => Some((format_ident!("to_le"), format_ident!("from_le"))),
        ByteOrder::Be | ByteOrder::Net => Some((format_ident!("to_be"), format_ident!("from_be"))),
        ByteOrder::Host => None,
    }
}

pub(super) fn scalar_member_type(
    version: &str, kind: &str, layout: Option<&ExactLayout>,
) -> Result<syn::Type> {
    // Rust's niche layout differs from the declaration's tagged union.
    if llmlang_spg::structure::sum_field(kind).is_some() {
        return Err(validation("native emission of tagged record members is unsupported"));
    }
    let kind = match (kind, layout) {
        ("IWord" | "UWord", Some(layout)) =>
            llmlang_spg::target_word::record_scalar(layout.target_abi_profile(), kind).map_err(validation)?,
        _ => kind,
    };
    native::library_type(version, &Value::String(kind.to_owned()), true)
}

pub(super) fn field_ident(name: &str) -> Result<Ident> {
    syn::parse_str(name)
        .map_err(|_| validation(format!("unsupported native record member name {name}")))
}

pub(super) fn receiver_binding(
    package: &Package,
    function: &Value,
) -> Result<Option<(Ident, llmlang_spg::structure::ReceiverMode)>> {
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return Ok(None);
    }
    let signature = package
        .function_signature(function)
        .map_err(validation)?
        .typed;
    let parameters = signature["parameters"]
        .as_array()
        .expect("canonical parameters");
    let Some(receiver) = parameters
        .first()
        .filter(|parameter| parameter["name"] == "self")
    else {
        return Ok(None);
    };
    let (_, mode) = llmlang_spg::structure::receiver_type(&receiver["type"])
        .ok_or_else(|| validation("self requires an exact structure type"))?;
    fn collect(tokens: TokenStream, names: &mut BTreeSet<String>) {
        for token in tokens {
            match token {
                proc_macro2::TokenTree::Group(group) => collect(group.stream(), names),
                proc_macro2::TokenTree::Ident(name) => {
                    let spelling = name.to_string();
                    names.insert(spelling.trim_start_matches("r#").into());
                }
                _ => {}
            }
        }
    }
    let mut names: BTreeSet<_> = parameters
        .iter()
        .filter_map(|parameter| parameter["name"].as_str().map(str::to_owned))
        .collect();
    let source = if function["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::record_mutation::KIND
        || super::record_call::covers(function)
    {
        function["named_text"]["text"].as_str()
    } else {
        function["canonical_body"].as_str()
    }.ok_or_else(|| validation("associated operations require a source implementation"))?;
    collect(source.parse().map_err(validation)?, &mut names);
    let mut binding = "__llmlang_self".to_owned();
    while names.contains(&binding) {
        binding.push('_');
    }
    Ok(Some((format_ident!("{binding}"), mode)))
}

pub(super) fn lower_receiver(package: &Package, row: &Value, body: &mut syn::Block) -> Result<()> {
    if let Some((receiver, _)) = receiver_binding(package, row)? {
        // Only paths accepted by the typed place reader reach emission.
        // Replace the receiver everywhere, including saved field reads.
        struct Receiver(syn::Ident);
        impl syn::visit_mut::VisitMut for Receiver {
            fn visit_expr_path_mut(&mut self, path: &mut syn::ExprPath) {
                if path.path.is_ident("self") { path.path = self.0.clone().into(); }
            }
        }
        syn::visit_mut::VisitMut::visit_block_mut(&mut Receiver(receiver), body);
    }
    Ok(())
}

pub(super) fn signature_type(kind: &Value, parameter: bool) -> Result<Option<Type>> {
    // A mixed operation can take a record in one slot and return a
    // scalar-only sum in another. Lower both from the checked type tree.
    if let Some(ty) = kind.as_str().and_then(llmlang_spg::named_function_text::parametric_sum::scalar_sum) {
        return super::sum_call::lower_sum_type(&ty).map(Some);
    }
    // A declaration pin can occur under any number of checked sum tags.
    // Resolve it here alongside ordinary by-value record signatures.
    if kind.as_str().is_some_and(|s| (s.starts_with("Option<") || s.starts_with("Result<"))
        && s.contains("Record_"))
    {
        let ty = llmlang_spg::named_function_text::record_sum::parse_type(kind).map_err(validation)?;
        return super::sum_call::lower_sum_type(&ty).map(Some);
    }
    if let Some(hash) = kind.get("struct_impl_hash").and_then(Value::as_str) {
        let ident = symbol(hash);
        return Ok(Some(parse_quote!(#ident)));
    }
    if let Some(borrow) = kind.get("borrow") {
        let hash = kind
            .as_object()
            .filter(|fields| fields.len() == 2)
            .and_then(|fields| fields.get("type"))
            .and_then(|kind| kind.get("struct_impl_hash"))
            .and_then(Value::as_str)
            .ok_or_else(|| validation("record borrow requires an exact record type"))?;
        let ident = symbol(hash);
        return Ok(Some(match (parameter, borrow.as_str()) {
            (true, Some("shared")) => parse_quote!(&#ident),
            (true, Some("exclusive")) => parse_quote!(&mut #ident),
            _ => {
                return Err(validation(
                    "native record borrows require a shared or exclusive parameter",
                ))
            }
        }));
    }
    Ok(None)
}

pub(super) fn exact_signature_type(kind: &Value, parameter: bool) -> Result<Option<Type>> {
    use llmlang_spg::structure::ReceiverMode::*;
    let Some((hash, mode)) = llmlang_spg::structure::exact_receiver_type(kind) else {
        return Ok(None);
    };
    let ident = symbol(hash);
    Ok(Some(match (mode, parameter) {
        (Owned, _) => parse_quote!(#ident),
        (Shared, true) => parse_quote!(&#ident),
        (Exclusive, true) => parse_quote!(&mut #ident),
        _ => return Err(validation("native exact record borrows require a parameter")),
    }))
}

pub(super) fn member_type(declaration: &Declaration, name: &str) -> Option<MemberType> {
    if let Some(parent) = declaration
        .parents
        .iter()
        .find(|parent| parent.name == name)
    {
        return Some(MemberType::Structure {
            struct_impl_hash: parent.struct_impl_hash.clone(),
        });
    }
    declaration
        .fields
        .iter()
        .find(|field| field.name == name)
        .map(|field| field.kind.clone())
}

/// Resolve the associated cleanup name in the declaring type's namespace.
/// The binding and the exclusive receiver still require separate validation.
pub(super) fn cleanup_interface(declaration: &Declaration) -> Result<String> {
    let operation = declaration.cleanup.as_deref()
        .ok_or_else(|| validation("missing associated cleanup declaration"))?;
    let name = format!("{}.{operation}", declaration.name);
    if declaration.copy_policy != CopyPolicy::Forbidden || operation.contains('.')
        || !llmlang_spg::structure::qualified_name(&declaration.name)
        || !llmlang_spg::structure::qualified_name(&name)
    {
        return Err(validation("invalid associated cleanup declaration"));
    }
    Ok(name)
}

pub(super) fn declaration(package: &Package, hash: &str) -> Result<Declaration> {
    let row = package.tables["structures"]
        .get(hash)
        .ok_or_else(|| validation(format!("missing structure pin {hash}")))?;
    serde_json::from_value(row["canonical_declaration"].clone()).map_err(validation)
}

pub(super) fn variant_arity(package: &Package, path: &Path) -> Option<usize> {
    if path.leading_colon.is_some() || path.segments.len() != 2
        || path.segments.iter().any(|part| !part.arguments.is_empty())
    {
        return None;
    }
    let type_name = path.segments.first()?.ident.to_string();
    let hash = llmlang_spg::structure::source_record_pin(&type_name)?;
    let variant_name = &path.segments.last()?.ident;
    declaration(package, hash).ok()?.variants?.into_iter()
        .find(|variant| variant_name == &variant.name)
        .map(|variant| variant.payload.len())
}

pub(super) fn load(package: &Package, hash: &str) -> Result<Declaration> {
    let declaration = declaration(package, hash)?;
    if declaration.variants.is_some() {
        return Err(validation("enum types are unsupported in the C ABI"));
    }
    if declaration.contract_hash.is_some() {
        return Err(validation(format!(
            "record {} requires state verification before native use",
            declaration.name
        )));
    }
    Ok(declaration)
}

pub(super) fn order_literal(package: &Package, hash: &str, record: &mut ExprStruct) -> Result<()> {
    let declaration = declaration(package, hash)?;
    if declaration.resource.is_some() {
        return Err(validation("resource record construction requires resource::acquire"));
    }
    order_members(&declaration, record, None)
}

pub(super) fn order_resource_literal(package: &Package, hash: &str, record: &mut ExprStruct) -> Result<()> {
    let declaration = declaration(package, hash)?;
    let resource = declaration.resource.as_ref()
        .ok_or_else(|| validation("resource acquisition requires a resource declaration"))?;
    order_members(&declaration, record, Some(&resource.field))
}

fn order_members(declaration: &Declaration, record: &mut ExprStruct, omitted: Option<&str>) -> Result<()> {
    if record.rest.is_some() {
        return Err(validation(
            "record construction requires explicit initialization of every member",
        ));
    }
    let mut fields = BTreeMap::new();
    for field in std::mem::take(&mut record.fields) {
        let Member::Named(name) = &field.member else {
            return Err(validation("record constructors require named members"));
        };
        if fields.insert(name.to_string(), field).is_some() {
            return Err(validation("duplicate record initializer"));
        }
    }
    if omitted.is_some_and(|field| fields.contains_key(field)) {
        return Err(validation("only resource acquisition initializes the owned field"));
    }
    let mut bindings = Vec::new();
    for name in declaration
        .parents
        .iter()
        .map(|parent| &parent.name)
        .chain(declaration.fields.iter().map(|field| &field.name))
    {
        if Some(name.as_str()) == omitted {
            continue;
        }
        let field = fields
            .remove(name)
            .ok_or_else(|| validation(format!("missing record initializer {name}")))?;
        bindings.push(field);
    }
    if let Some((name, _)) = fields.first_key_value() {
        return Err(validation(format!("unknown record initializer {name}")));
    }
    // Rust evaluates field expressions in the written order.
    record.fields = bindings.into_iter().collect();
    Ok(())
}

#[derive(Default)]
pub(super) struct Reachable {
    pins: BTreeSet<String>,
    constants: BTreeSet<String>,
    exact_types: BTreeMap<String, String>,
    ordinary_exact_types: BTreeSet<String>,
    foreign_layouts: BTreeMap<String, ExactLayout>,
    checked_release_records: BTreeSet<String>,
    mixed_functions: BTreeSet<Ident>,
}

type Definitions = BTreeMap<String, Vec<(Ident, TokenStream)>>;

impl Reachable {
    pub(super) fn add_mixed_function(&mut self, symbol: Ident) {
        self.mixed_functions.insert(symbol);
    }

    /// Select the checked release helper and verified geometry for this exact File record.
    pub(super) fn add_checked_release(&mut self, layout: &ExactLayout) -> Result<()> {
        let record = layout.declaration_hash().to_owned();
        self.pins.insert(record.clone());
        self.checked_release_records.insert(record.clone());
        self.add_foreign_layouts(&BTreeMap::from([(record, layout.clone())]))
    }

    pub fn into_pins(self) -> BTreeSet<String> {
        self.pins
    }

    /// Retain the selected record even though the size query's signature contains no record.
    pub(super) fn add_layout_size(&mut self, layout: &ExactLayout) -> Result<()> {
        let record = layout.declaration_hash().to_owned();
        self.pins.insert(record.clone());
        self.add_foreign_layouts(&BTreeMap::from([(record, layout.clone())]))
    }

    pub fn add_foreign_layouts(&mut self, layouts: &BTreeMap<String, ExactLayout>) -> Result<()> {
        for (pin, layout) in layouts {
            if let Some(previous) = self.foreign_layouts.insert(pin.clone(), layout.clone()) {
                if previous != *layout {
                    return Err(validation(format!("conflicting foreign layouts for {pin}: {} and {}",
                        previous.layout_hash(), layout.layout_hash())));
                }
            }
        }
        Ok(())
    }

    pub fn add_signature(&mut self, signature: &Value) {
        self.add_signature_pins(signature, None);
    }

    pub fn add_exact_signature(&mut self, signature: &Value, path: &str) {
        self.add_signature_pins(signature, Some(path));
    }

    fn add_signature_pins(&mut self, kind: &Value, exact_source: Option<&str>) {
        match kind {
            Value::String(name) => {
                self.pins.extend(llmlang_spg::callback_records(kind).map(|(pin, _)| pin.to_owned()));
                if name.contains("Record_") {
                    use llmlang_spg::named_function_text::record_sum;
                    if let Ok(ty) = record_sum::parse_type(kind) {
                        let mut pins = BTreeSet::new();
                        record_sum::pins(&ty, &mut pins);
                        self.pins.extend(pins.into_iter().map(str::to_owned));
                    }
                }
            }
            Value::Array(values) => values.iter().for_each(|value| self.add_signature_pins(value, exact_source)),
            Value::Object(fields) => {
                if let Ok(Some(handle)) = llmlang_spg::managed_read_type(kind) {
                    self.pins.insert(handle.record.into());
                    return;
                }
                if let Some(hash) = fields.get("struct_impl_hash").and_then(Value::as_str) {
                    self.pins.insert(hash.into());
                }
                if let Some(hash) = fields.get("constant_hash").and_then(Value::as_str) {
                    self.constants.insert(hash.into());
                }
                if let (Some(path), Some(hash)) = (exact_source, fields.get("type_hash").and_then(Value::as_str)) {
                    self.ordinary_exact_types.insert(hash.into());
                    self.exact_types.entry(hash.into()).or_insert_with(|| path.into());
                }
                fields.values().for_each(|value| self.add_signature_pins(value, exact_source));
            }
            _ => {}
        }
    }

    pub fn add_exact_source(&mut self, source: &str, path: &str) -> Result<()> {
        self.add_exact_source_pins(source, path, false)
    }

    pub fn add_exact_managed_source(&mut self, source: &str, path: &str) -> Result<()> {
        self.add_exact_source_pins(source, path, true)
    }

    fn add_exact_source_pins(&mut self, source: &str, path: &str, managed: bool) -> Result<()> {
        for hash in llmlang_spg::structure::body_record_pins(source).map_err(validation)? {
            if !managed {
                self.ordinary_exact_types.insert(hash.clone());
            }
            self.exact_types.entry(hash).or_insert_with(|| path.into());
        }
        Ok(())
    }

    pub fn resolve_exact_paths(
        &mut self,
        exports: &BTreeMap<String, String>,
        calls: &super::obligations::CallsByCaller,
    ) {
        let mut pending: VecDeque<_> = exports.iter().map(|(name, implementation)| {
            (implementation.as_str(), name.clone())
        }).collect();
        let mut paths = BTreeMap::new();
        while let Some((implementation, path)) = pending.pop_front() {
            if paths.contains_key(implementation) {
                continue;
            }
            for call in calls.get(implementation).into_iter().flatten() {
                let callee = call.callee_impl_hash.as_str();
                let name = call.binding.as_ref().map_or(callee, |binding| binding.interface.name.as_str());
                pending.push_back((callee, format!("{path} -> {name}")));
            }
            paths.insert(implementation, path);
        }
        for path in self.exact_types.values_mut() {
            if let Some(resolved) = paths.get(path.as_str()) {
                path.clone_from(resolved);
            }
        }
    }

    pub fn check_exact_layouts(&self, graph: &Graph) -> Result<()> {
        graph.check_exact_type_layouts(self.exact_types.iter().map(|(pin, path)| {
            (pin.as_str(), path.clone())
        })).map_err(validation)
    }

    pub fn add_source(&mut self, source: &str) -> Result<()> {
        self.pins
            .extend(llmlang_spg::structure::body_record_pins(source).map_err(validation)?);
        Ok(())
    }

    pub fn add_constant_source(&mut self, source: &str) -> Result<()> {
        self.constants.extend(llmlang_spg::constant::body_constant_pins(source).map_err(validation)?);
        Ok(())
    }

    pub fn cleanup_records(&self, package: &Package) -> Result<BTreeSet<String>> {
        let mut pending = self.pins.clone();
        let mut seen = BTreeSet::new();
        let mut cleanups = BTreeSet::new();
        while let Some(hash) = pending.pop_first() {
            if !seen.insert(hash.clone()) {
                continue;
            }
            let declaration = declaration(package, &hash)?;
            if declaration.cleanup.is_some() {
                cleanups.insert(hash);
            }
            pending.extend(declaration.dependencies().map(str::to_owned));
        }
        Ok(cleanups)
    }

    fn definitions(
        mut self,
        package: &Package,
        cleanups: &BTreeMap<String, String>,
        tagged: &mut tagged::Fields,
    ) -> Result<(Definitions, BTreeSet<String>, bool)> {
        if package.manifest.language_version == EXACT_LAYOUTS_LANGUAGE_VERSION {
            return self.exact_definitions(package);
        }
        if self.pins.is_empty() {
            return Ok((BTreeMap::new(), self.constants, false));
        }
        let graph = if package.is_unified_profile() {
            None
        } else {
            let mut combined = package.clone();
            combined.manifest.dependencies.clear();
            Some(llmlang_spg::Graph::from_package(&combined).map_err(validation)?)
        };
        let mut pending = self.pins;
        let mut resolved = BTreeSet::new();
        let mut ordered = Vec::new();
        let mut declarations = BTreeMap::new();
        let mut requires_state_verification = false;
        // The admitted graph is acyclic. Use a stack to visit embedded
        // declarations first so the Copy policy is derived bottom-up.
        let mut work = Vec::new();
        while let Some((hash, expanded)) = work
            .pop()
            .or_else(|| pending.pop_first().map(|hash| (hash, false)))
        {
            if resolved.contains(&hash) {
                continue;
            }
            if expanded {
                resolved.insert(hash.clone());
                ordered.push(hash);
                continue;
            }
            let declaration = declaration(package, &hash)?;
            self.constants.extend(declaration.constants().map(str::to_owned));
            requires_state_verification |= declaration.contract_hash.is_some();
            work.push((hash.clone(), true));
            work.extend(declaration.dependencies().map(|dependency| (dependency.into(), false)));
            declarations.insert(hash, declaration);
        }
        let mut owners = BTreeMap::<_, Vec<_>>::new();
        for hash in ordered {
            let declaration = &declarations[&hash];
            let owner = declaration
                .name
                .rsplit_once('.')
                .expect("admitted qualified declaration")
                .0;
            if let Some(variants) = &declaration.variants {
                let name = symbol(&hash);
                let definition = native_constant::enum_definition(
                    &name, variants, declaration.copy_policy, &package.manifest.language_version,
                )?;
                owners.entry(owner.to_owned()).or_default().push((name, definition));
                continue;
            }
            let mut members = Vec::new();
            for parent in &declaration.parents {
                let name = field_ident(&parent.name)?;
                let ty = symbol(&parent.struct_impl_hash);
                members.push((name, parse_quote!(#ty)));
            }
            for field in &declaration.fields {
                let name = field_ident(&field.name)?;
                let ty = match &field.kind {
                    MemberType::Structure { struct_impl_hash } => {
                        let ident = symbol(struct_impl_hash);
                        parse_quote!(#ident)
                    }
                    MemberType::FixedArray { .. } => {
                        return Err(validation("fixed array fields are unsupported in native record lowering"));
                    }
                    MemberType::Constant { constant_hash } => {
                        let ident = native_constant::symbol(constant_hash);
                        parse_quote!(#ident)
                    }
                    MemberType::Scalar(kind) => {
                        let layout = self.foreign_layouts.get(&hash);
                        if let Some(ty) = llmlang_spg::structure::sum_field(kind).filter(|_| package.is_unified_profile()) {
                            tagged.member(layout, &hash, &field.name, kind, &ty)?
                        } else {
                            scalar_member_type(
                                &package.manifest.language_version, kind,
                                if matches!(kind.as_str(), "IWord" | "UWord") && package.is_unified_profile() {
                                    Some(layout.ok_or_else(|| validation("missing exact record word layout"))?)
                                } else { None },
                            )?
                        }
                    }
                };
                members.push((name, ty));
            }
            let member_definitions = members.iter().map(|(name, ty)| {
                let visibility = match &declaration.resource {
                    Some(resource) if *name == resource.field => quote!(),
                    Some(_) => quote!(pub(super)),
                    None => quote!(pub),
                };
                quote!(#visibility #name: #ty)
            });
            let derive = (declaration.copy_policy == CopyPolicy::Copyable)
                .then(|| quote!(#[derive(Clone, Copy)]));
            let name = symbol(&hash);
            let layout = if let Some(graph) = &graph {
                package.tables["structures"][&hash]["type_hash"].as_str()
                    .and_then(|pin| graph.c_structure_layout(pin))
            } else {
                self.foreign_layouts.get(&hash).map(ExactLayout::geometry)
            }.ok_or_else(|| validation("missing target layout for record"))?;
            let geometry = check_geometry(&name, members.iter().map(|(name, _)| name), layout);
            if declaration.cleanup.is_some() != cleanups.contains_key(&hash) {
                return Err(validation(format!("cleanup selection differs from declaration {hash}")));
            }
            let cleanup = cleanups.get(&hash).map(|implementation| {
                let function = native::source_symbol(implementation);
                quote! {
                    impl core::ops::Drop for #name {
                        fn drop(&mut self) {
                            #function(self);
                        }
                    }
                }
            });
            let definition = quote! {
                #derive #[repr(C)]
                pub struct #name { #(#member_definitions,)* }
                #cleanup
                #geometry
            };
            let definition = if let Some(resource) = &declaration.resource {
                let module = format_ident!("llmlang_resource_{hash}");
                let field = field_ident(&resource.field)?;
                let release_method = resource_release_method(&field);
                let checked_release = self.checked_release_records.contains(&hash)
                    .then(|| checked_resource_release_method(&field));
                let mut arguments = Vec::new();
                let mut initializers = Vec::new();
                for (index, (name, ty)) in members.iter().enumerate() {
                    if *name != field {
                        let argument = format_ident!("value_{index}");
                        arguments.push(quote!(#argument: #ty));
                        initializers.push(quote!(#name: #argument));
                    }
                }
                quote! {
                    mod #module {
                        use super::*;
                        #definition
                        impl #name {
                            pub(super) fn __llmlang_resource_acquire(
                                #(#arguments,)*
                                raw: isize,
                            ) -> Result<Self, i64> {
                                if raw < 0 {
                                    return Err(raw as i64);
                                }
                                assert!(raw <= i32::MAX as isize);
                                Ok(Self { #field: raw as i32, #(#initializers,)* })
                            }

                            pub fn __llmlang_resource_get(&self) -> i32 {
                                self.#field
                            }

                            #release_method
                            #checked_release
                        }
                    }
                    pub use #module::#name;
                }
            } else {
                definition
            };
            owners
                .entry(owner.to_owned())
                .or_default()
                .push((name, definition));
        }
        Ok((owners, self.constants, requires_state_verification))
    }

    fn exact_definitions(self, package: &Package) -> Result<(Definitions, BTreeSet<String>, bool)> {
        if !self.pins.is_empty() {
            return Err(validation("native exact records require type pins"));
        }
        if self.exact_types.is_empty() {
            return Ok((Definitions::new(), self.constants, false));
        }
        let mut combined = package.clone();
        combined.manifest.dependencies.clear();
        let graph = Graph::from_package(&combined).map_err(validation)?;
        self.check_exact_layouts(&graph)?;
        let layout = |pin: &String| graph.exact_structure_type(pin).expect("checked type layout").1;
        let mut emitted = BTreeSet::new();
        let mut definitions = Definitions::new();
        let mut requires_state_verification = false;
        // Walk ordinary roots first so a layout shared with a managed candidate
        // still requires the ordinary proof gate.
        let managed_only = self.exact_types.keys().filter(|pin| !self.ordinary_exact_types.contains(*pin));
        for (ordinary, mut pending) in [
            (true, self.ordinary_exact_types.iter().map(layout).collect::<Vec<_>>()),
            (false, managed_only.map(layout).collect::<Vec<_>>()),
        ] {
            while let Some(layout) = pending.pop() {
                if !emitted.insert(layout.layout_hash()) {
                    continue;
                }
                let declaration = declaration(package, layout.declaration_hash())?;
                if declaration.cleanup.is_some() || declaration.resource.is_some() {
                    return Err(validation("exact records with cleanup or resource ownership require layout-aware lowering"));
                }
                requires_state_verification |= ordinary && declaration.contract_hash.is_some();
                let owner = declaration.name.rsplit_once('.').expect("admitted qualified declaration").0;
                let (name, definition) = exact_record_definition(
                    &declaration, layout, &graph, &mut pending,
                    #[cfg(test)]
                    None,
                )?;
                definitions.entry(owner.into()).or_default().push((name, definition));
            }
        }
        Ok((definitions, self.constants, requires_state_verification))
    }
}

pub(super) fn check_geometry<'a>(
    record: &Ident, fields: impl Iterator<Item = &'a Ident>,
    layout: &llmlang_spg::RecordLayout,
) -> TokenStream {
    let size = Literal::u64_unsuffixed(layout.size);
    let alignment = Literal::u64_unsuffixed(layout.alignment);
    let offsets = layout.field_offsets.iter().copied().map(Literal::u64_unsuffixed);
    quote! {
        const _: () = {
            assert!(core::mem::size_of::<#record>() == #size);
            assert!(core::mem::align_of::<#record>() == #alignment);
            #(assert!(core::mem::offset_of!(#record, #fields) == #offsets);)*
        };
    }
}

pub(super) fn exact_record_definition<'a>(
    declaration: &Declaration,
    layout: &'a ExactLayout,
    graph: &'a Graph,
    pending: &mut Vec<&'a ExactLayout>,
    #[cfg(test)] ordinary_cleanup: Option<&Ident>,
) -> Result<(Ident, TokenStream)> {
    let name = symbol(&layout.type_hash().map_err(validation)?);
    let members = declaration.parents.iter().map(|parent| {
        (parent.name.as_str(), MemberType::Structure { struct_impl_hash: parent.struct_impl_hash.clone() })
    }).chain(declaration.fields.iter().map(|field| (field.name.as_str(), field.kind.clone())));
    let mut field_names = Vec::new();
    let mut member_definitions = TokenStream::new();
    let mut arguments = Vec::new();
    let mut initializers = Vec::new();
    let mut accessors = TokenStream::new();
    #[cfg(test)]
    let mut explicit_drops = Vec::new();
    #[cfg(test)]
    let mut fallible_members = Vec::new();
    for (index, (field, kind)) in members.enumerate() {
        let member = field_ident(field)?;
        let ty = match kind {
            MemberType::Structure { .. } => {
                let nested = layout.nested_layout_hash(field).and_then(|hash| graph.exact_structure_layout(hash))
                    .ok_or_else(|| validation("missing admitted inline record layout"))?;
                pending.push(nested);
                let symbol = symbol(&nested.type_hash().map_err(validation)?);
                parse_quote!(#symbol)
            }
            MemberType::Scalar(kind) => native::library_type(EXACT_LAYOUTS_LANGUAGE_VERSION, &Value::String(kind), true)?,
            MemberType::Constant { .. } | MemberType::FixedArray { .. } => {
                return Err(validation("unsupported exact record member type"));
            }
        };
        let arg = format_ident!("value_{index}");
        arguments.push(quote!(#arg: #ty));
        #[cfg(test)]
        if ordinary_cleanup.is_some() {
            fallible_members.push((arg.clone(), ty.clone()));
        }
        match layout.field_byte_order(field) {
            ByteOrder::Host => {
                #[cfg(test)]
                if ordinary_cleanup.is_some() && layout.nested_layout_hash(field).is_some() {
                    // Preserve the admitted C layout and suppress automatic forward drops.
                    member_definitions.extend(quote!(#member: core::mem::ManuallyDrop<#ty>,));
                    initializers.push(quote!(#member: core::mem::ManuallyDrop::new(#arg)));
                    explicit_drops.push(quote! {
                        // Each initializer takes an owned value. It stays private and is dropped
                        // exactly once here, after the exclusive call to the owner's hook.
                        unsafe { core::mem::ManuallyDrop::drop(&mut self.#member); }
                    });
                    field_names.push(member);
                    continue;
                }
                member_definitions.extend(quote!(pub #member: #ty,));
                initializers.push(quote!(#member: #arg));
            }
            byte_order => {
                let (encode, decode) = byte_order_methods(byte_order).expect("non-host field");
                let field_get = format_ident!("__llmlang_get_{member}");
                let field_set = format_ident!("__llmlang_set_{member}");
                member_definitions.extend(quote!(#member: #ty,));
                initializers.push(quote!(#member: #arg.#encode()));
                accessors.extend(quote! {
                    pub(crate) fn #field_get(&self) -> #ty {
                        #ty::#decode(self.#member)
                    }

                    pub(crate) fn #field_set(&mut self, value: #ty) {
                        self.#member = value.#encode();
                    }
                });
            }
        }
        field_names.push(member);
    }
    let derive = (declaration.copy_policy == CopyPolicy::Copyable)
        .then(|| quote!(#[derive(Clone, Copy)]));
    let geometry = check_geometry(&name, field_names.iter(), layout.geometry());
    let definition = quote! {
        #derive #[repr(C)]
        pub struct #name { #member_definitions }

        impl #name {
            pub(crate) fn __llmlang_new(#(#arguments),*) -> Self {
                Self { #(#initializers,)* }
            }

            #accessors
        }

        #geometry
    };
    #[cfg(test)]
    let definition = if let Some(function) = ordinary_cleanup {
        let reverse_drops = explicit_drops.iter().rev();
        let parameters = fallible_members.iter().map(|(arg, ty)| {
            quote!(#arg: impl FnOnce() -> core::result::Result<#ty, InitError>)
        });
        let evaluation = fallible_members.iter().map(|(arg, _)| quote!(let #arg = #arg()?;));
        let values = fallible_members.iter().map(|(arg, _)| arg);
        quote! {
            #definition
            impl #name {
                pub(crate) fn __llmlang_try_new<InitError>(
                    #(#parameters),*
                ) -> core::result::Result<Self, InitError> {
                    // Scope-owned locals carry just the completed initialization prefix.
                    // The first error drops that prefix in reverse without creating Self.
                    #(#evaluation)*
                    Ok(Self::__llmlang_new(#(#values),*))
                }
            }
            impl core::ops::Drop for #name {
                fn drop(&mut self) {
                    #function(self);
                    #(#reverse_drops)*
                }
            }
        }
    } else {
        definition
    };
    Ok((name, definition))
}

pub(super) struct Function {
    pub owner: Option<String>,
    pub name: Ident,
    pub public: bool,
    pub item: syn::ItemFn,
}

/// Give colliding data bindings fresh names on the emission copy. Escaping
/// the prefix itself makes this injective. Equal names get the same spelling
/// in every scope, preserving shadowing by nested nominal payload patterns.
fn bind_data_arguments(package: &Package, function: &mut Function) -> Result<()> {
    if !package.is_unified_profile() {
        return Ok(());
    }
    fn escaped(id: &Ident) -> Option<Ident> {
        const PREFIX: &str = "__llmlang_binding_";
        let source = id.to_string();
        let name = source.strip_prefix("r#").unwrap_or(&source);
        if !matches!(name, "Ok" | "Err" | "Some" | "None")
            && !name.starts_with("llmlang_source_") && !name.starts_with(PREFIX)
            && llmlang_spg::constant::source_constant_pin(name).is_none()
        {
            return None;
        }
        let fresh = format!("{PREFIX}{name}");
        Some(if source.starts_with("r#") {
            Ident::new_raw(&fresh, id.span())
        } else {
            Ident::new(&fresh, id.span())
        })
    }
    let symbol = function.name.to_string();
    let Some(id) = symbol.strip_prefix("llmlang_source_") else { return Ok(()) };
    let Some(row) = package.tables["functions"].get(id) else { return Ok(()) };
    let nominal = row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::nominal::KIND;
    let mut parameters = Vec::new();
    for argument in &mut function.item.sig.inputs {
        let syn::FnArg::Typed(arg) = argument else { return Ok(()) };
        let syn::Pat::Ident(binding) = arg.pat.as_mut() else { return Ok(()) };
        if let Some(name) = escaped(&binding.ident) {
            parameters.push((&mut binding.ident, name));
        }
    }
    if !nominal {
        if parameters.is_empty() || row["named_text"].is_null() {
            return Ok(());
        }
        let text: llmlang_spg::named_function_text::NamedFunctionText =
            serde_json::from_value(row["named_text"].clone())?;
        // A terminal record call contains only parameter places and
        // a selected callee. A receiver name can shadow a Rust variant.
        if !super::record_call::covers(row) && !text.is_closed_data_operation() {
            return Ok(());
        }
    }

    struct Bindings {
        nominal: bool,
        parameters: BTreeSet<Ident>,
    }
    impl VisitMut for Bindings {
        // Checked nominal patterns have qualified variants and plain payload
        // bindings. Each bare value path denotes a parameter or a payload.
        fn visit_pat_ident_mut(&mut self, binding: &mut syn::PatIdent) {
            if self.nominal {
                if let Some(name) = escaped(&binding.ident) {
                    binding.ident = name;
                }
            }
        }

        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            // Call targets are constructors or statically selected functions.
            for argument in &mut call.args {
                self.visit_expr_mut(argument);
            }
        }

        fn visit_expr_path_mut(&mut self, value: &mut syn::ExprPath) {
            if value.qself.is_some() {
                return;
            }
            if let Some(id) = value.path.get_ident() {
                if self.nominal || self.parameters.contains(&id.unraw()) {
                    if let Some(name) = escaped(id) {
                        value.path = parse_quote!(#name);
                    }
                }
            }
        }
    }
    let mut bindings = Bindings { nominal, parameters: BTreeSet::new() };
    for (id, name) in parameters {
        bindings.parameters.insert(id.unraw());
        *id = name;
    }
    bindings.visit_block_mut(&mut function.item.block);
    Ok(())
}

pub(super) fn emit(
    package: &Package,
    reachable: Reachable,
    functions: Vec<Function>,
    cleanups: &BTreeMap<String, String>,
) -> Result<(String, bool)> {
    emit_inner(package, reachable, functions, cleanups, #[cfg(test)] None)
}

#[cfg(test)]
pub(super) fn emit_with_lifecycle(
    package: &Package,
    reachable: Reachable,
    functions: Vec<Function>,
    cleanups: &BTreeMap<String, String>,
    probe: native::ProvedLifecycle<'_>,
) -> Result<(String, bool)> {
    emit_inner(package, reachable, functions, cleanups, Some(probe))
}

fn emit_inner(
    package: &Package,
    mut reachable: Reachable,
    functions: Vec<Function>,
    cleanups: &BTreeMap<String, String>,
    #[cfg(test)] probe: Option<native::ProvedLifecycle<'_>>,
) -> Result<(String, bool)> {
    let mixed = std::mem::take(&mut reachable.mixed_functions);
    let mut tagged = tagged::Fields::default();
    let (records, constants, requires_state_verification) = reachable.definitions(package, cleanups, &mut tagged)?;
    #[cfg(test)]
    if let Some(probe) = probe {
        let pins = &probe.pins;
        let implementation = cleanups.get(pins.owner)
            .ok_or_else(|| validation("lifecycle owner has no selected Drop provider"))?;
        let owner = declaration(package, pins.owner)?;
        let (namespace, _) = owner.name.rsplit_once('.')
            .ok_or_else(|| validation("lifecycle owner requires a package"))?;
        let record = symbol(pins.owner);
        let definition = records.get(namespace).and_then(|definitions| {
            definitions.iter().find(|(name, _)| name == &record).map(|(_, tokens)| tokens)
        }).ok_or_else(|| validation("lifecycle owner has no emitted record"))?;
        if !constants.contains(pins.key)
            || !matches!(native_constant::declaration(package, pins.key)?,
                llmlang_spg::constant::Declaration::Literal { kind, value }
                    if kind == "I64" && value.as_str() == Some("0"))
        {
            return Err(validation("lifecycle requires the emitted I64 seed pin"));
        }
        probe.finish(&functions, &owner, implementation, record, definition)?;
    }
    let mut groups = BTreeMap::<String, Vec<Function>>::new();
    let mut root = tagged.definitions();
    for hash in constants {
        root.extend(native_constant::emit(package, &hash)?);
    }
    for mut function in functions {
        bind_data_arguments(package, &mut function)?;
        if mixed.contains(&function.name) {
            tagged.lower(&mut function.item.block);
        }
        if let Some(owner) = function
            .owner
            .as_ref()
            .filter(|owner| records.contains_key(*owner))
        {
            groups.entry(owner.clone()).or_default().push(function);
        } else {
            if function.public {
                function.item.vis = parse_quote!(pub);
            }
            let item = function.item;
            root.extend(quote!(#item));
        }
    }
    for (index, (owner, definitions)) in records.into_iter().enumerate() {
        let module = format_ident!("llmlang_record_owner_{index}");
        let mut items = TokenStream::new();
        for (name, definition) in definitions {
            items.extend(definition);
            root.extend(quote!(pub use #module::#name;));
        }
        for mut function in groups.remove(&owner).into_iter().flatten() {
            let visibility = if function.public {
                quote!(pub)
            } else {
                quote!(pub(crate))
            };
            function.item.vis = syn::parse2(visibility.clone()).expect("generated visibility");
            let item = function.item;
            let name = function.name;
            items.extend(quote!(#item));
            root.extend(quote!(#visibility use #module::#name;));
        }
        root.extend(quote! {
            mod #module {
                use super::*;
                #items
            }
        });
    }
    Ok((root.to_string(), requires_state_verification))
}
