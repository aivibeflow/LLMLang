//! U018. A resolved edge is a set member. Repeated sites in a body
//! still have to survive emission with their own operands and order.
//! The comparison selects the historical stdlib byte-vector bindings.
use super::{
    callable_source, changes,
    framing_projection::{emitted, lower_entry, Bootstrap, HEX, IDENT, OWNER},
    native,
    native_projection::PACKAGES,
    obligations,
    stdlib_projection::{module, require_item},
    validation, Package, Program, Result, Server,
};
use llmlang_spg::canonical_ast::{PackageCall, PackageCallSignature};
use quote::{quote, ToTokens};
use std::{collections::BTreeMap, path::Path};
use syn::visit_mut::{self, VisitMut};

const TO_VEC: &str = "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832";
const REQUIRED: &str = "77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f";
const BYTE_VECTORS: &[&str] = &["stdlib.to_vec", "stdlib.extend_from_slice"];

const UNREACHABLE: &str = "184ee0382ceda231744b3f3fe8e0b4f7876466bf3461b099bec057ba1a61acb9";

/// Resolve the two ordinary stdlib declarations for the caller's exact
/// dependency. The U018 candidate starts at the dependency catalog, while
/// the reference projection reconstructs its pins from emitted sites.
pub(super) fn byte_vectors(package: &Package) -> Result<BTreeMap<String, PackageCall>> {
    let provider = Server::load_snapshot(&Path::new(PACKAGES).join("stdlib"))?.0;
    resolve(package, &provider, BYTE_VECTORS)
}

/// Resolve the byte writers used by the historical verification record.
pub(super) fn verification_vectors(package: &Package) -> Result<BTreeMap<String, PackageCall>> {
    let provider = Server::load_snapshot(&Path::new(PACKAGES).join("stdlib"))?.0;
    resolve(package, &provider, &["stdlib.to_vec", "stdlib.extend_from_slice", "stdlib.push_value"])
}

fn resolve(package: &Package, provider: &Program, names: &[&str]) -> Result<BTreeMap<String, PackageCall>> {
    let version = package
        .manifest
        .dependencies
        .get("stdlib")
        .ok_or_else(|| validation("missing stdlib dependency"))?;
    let version_hash = changes::version_identity(version)?;
    let library = provider.package();
    let revision = library.tables["versions"]
        .get(&version_hash)
        .ok_or_else(|| validation("missing stdlib revision"))?;
    if provider.name != "stdlib"
        || provider.unified
        || package.is_unified_profile()
        || provider.selection.binding_version.as_ref() != Some(version)
        || provider.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || provider.manifest.language_version != package.manifest.language_version
        || provider.manifest.language_component_registry_digest
            != package.manifest.language_component_registry_digest
        || revision["version"] != *version
        || revision["binding_hash"] != changes::binding_identity(&library, &version_hash)?
    {
        return Err(validation("inconsistent stdlib dependency selection"));
    }
    let catalog = Server::native_catalog(provider)?;
    let mut imports = BTreeMap::new();
    for &name in names {
        let binding = catalog.get(name).ok_or_else(|| validation(format!("missing {name}")))?;
        let (scope, id) = binding.select(native::LINUX_X86_64, &library.tables["functions"])?;
        let row = &library.tables["functions"][id];
        let signature = library.function_signature(row).map_err(validation)?;
        let hash = row["function_signature_hash"]
            .as_str()
            .ok_or_else(|| validation("missing signature"))?;
        let required = &binding.pin.required_contract_hash;
        let interface = &binding.pin.interface_hash;
        if binding.pin.version_hash != version_hash
            || changes::interface_identity(name, required)? != *interface
            || library.tables["interfaces"][interface]["interface_hash"] != *interface
            || !library.tables["contracts"].contains_key(required)
            || row["provided_contract_hash"] != *required
            || row["impl_hash"] != id
            || scope != ("", "")
            || llmlang_spg::target_scope(row).map_err(validation)? != scope
            || changes::function_identity(&signature.typed, &row["canonical_body"], required, scope)? != id
        {
            return Err(validation(format!("inconsistent {name} binding")));
        }
        let reference = PackageCall {
            package_slot: provider.name.clone(),
            qualified_interface: name.into(),
            required_interface_hash: llmlang_spg::semantic_identity::interface_hash(name, required, hash)
                .map_err(validation)?,
            required_contract_hash: required.clone(),
            function_signature_hash: hash.into(),
        };
        PackageCallSignature::byte_vector(&reference).map_err(validation)?;
        imports.insert(name.into(), reference);
    }
    Ok(imports)
}

type Site = (String, String);

struct Sites {
    source: bool,
    calls: Vec<Site>,
}

impl VisitMut for Sites {
    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        visit_mut::visit_expr_call_mut(self, call);
        let syn::Expr::Path(path) = call.func.as_ref() else {
            return;
        };
        let name = native::call_spelling(&path.path);
        let args = &call.args;
        if self.source {
            if name == "stdlib::to_vec" {
                assert_eq!(args.len(), 1);
                let input = &args[0];
                // CloneSequence<T> borrows the complete slice, even for
                // an empty byte string or an already borrowed input.
                self.calls.push((TO_VEC.into(), quote!(&(#input)[..]).to_string()));
            } else if name == "call" {
                let pin = native::direct_pin(call).expect("published direct pin");
                if matches!(pin.callee_impl_hash.as_str(), HEX | IDENT) {
                    let operands = args.iter().skip(2);
                    self.calls
                        .push((pin.callee_impl_hash, quote!(#(#operands),*).to_string()));
                }
            }
        } else if let Some(id @ (HEX | IDENT | TO_VEC)) = name.strip_prefix("llmlang_source_") {
            self.calls.push((id.into(), args.to_token_stream().to_string()));
        }
    }
}

fn sites(body: &mut syn::Block, source: bool) -> Vec<Site> {
    let mut visitor = Sites { source, calls: vec![] };
    visitor.visit_block_mut(body);
    visitor.calls
}

fn check_provider(linked: &super::Package, file: &syn::File) -> Result<()> {
    let row = &linked.tables["functions"][TO_VEC];
    let signature = linked.function_signature(row).map_err(validation)?;
    assert_eq!(
        llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?,
        "<T>(value: CloneSequence<T>) -> Vector<T>"
    );
    assert_eq!(row["provided_contract_hash"], REQUIRED);
    let mut rules = linked.tables["contract_rules"]
        .values()
        .filter(|row| row["contract_hash"] == REQUIRED);
    let rule = rules.next().expect("stdlib.to_vec postcondition");
    assert!(rules.next().is_none());
    assert_eq!(
        rule["rule_hash"],
        "c8ce431084948c0da8b3d07cce12c09653ed68448cdff71b9105456d208b194f"
    );
    assert_eq!(rule["kind"], "ensures");
    assert_eq!(rule["predicate"], "clones_sequence(value)");

    let provider = native::source_symbol(TO_VEC);
    let trap = native::source_symbol("39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324");
    require_item(&file.items, quote!(pub(crate) use llmlang_record_owner_0::#provider;))?;
    require_item(
        module(&file.items, "llmlang_record_owner_0")?,
        quote! {
            pub(crate) fn #provider<T: Clone>(value: &[T]) -> Vec<T> {
                let mut output = llmlang_allocate_values_or_abort(<[_]>::len(&(value)[..]));
                for element in value {
                    if let Err(_) = llmlang_allocation_push(&mut output, core::clone::Clone::clone(element)) {
                        #trap();
                    }
                }
                llmlang_allocation_into_values(output)
            }
        },
    )
}

fn check_binding(edge: &obligations::ResolvedCall) {
    let binding = edge.binding.as_ref().expect("imported stdlib.to_vec");
    assert_eq!(binding.interface.name, "stdlib.to_vec");
    assert_eq!(
        binding.interface.interface_hash,
        "ff5932898d8c261cd60f5c46927fd1134cb380f4fb2949a11a7cd14903456a33"
    );
    assert_eq!(
        binding.interface.version_hash,
        "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1"
    );
    assert_eq!(binding.interface.required_contract_hash, REQUIRED);
    assert_eq!(edge.required_contract_hash, REQUIRED);
    assert_eq!(
        (binding.target_arch.as_str(), binding.target_os.as_str()),
        native::LINUX_X86_64
    );
    assert!(binding.binding_arch.is_empty() && binding.binding_os.is_empty());
}

#[test]
fn bootstrap_call_sites_and_requirements_agree() -> Result<()> {
    let mut first = (0, 0);
    // Admitting byte widening advances one more framing caller to its
    // first external edge. Keep the earlier inventory independently pinned.
    const AFTER_WIDENING: &str = "af528ad2a9d1134944965f1a5040bfc6db6fd4438b9e45e8567ccc2b98d6d2fb";
    let mut additional = None;
    for (owner, callers, counts) in [(OWNER, 31, [7, 4, 233]), ("bootstrap_rust_compiller", 19, [0, 0, 89])] {
        let package = Server::load_snapshot(&crate::native_projection::archive_path(owner))?.0.package();
        let Bootstrap {
            output,
            linked,
            root,
            bindings,
        } = lower_entry(owner, &package)?;
        let file = syn::parse_file(&output.source).map_err(validation)?;
        check_provider(&linked, &file)?;
        let mut edges = obligations::CallsByCaller::new();
        let mut totals = [0; 3];
        for (caller, function) in &package.tables["functions"] {
            let source = function["canonical_body"].as_str().unwrap();
            let expected = sites(&mut syn::parse_str(source).map_err(validation)?, true);
            let calls = native::resolved_calls(owner, &linked, function, &bindings)?;
            if caller == UNREACHABLE {
                // The compiler's private helper has no incoming edge from main.
                // Keep its authoring evidence separate from emitted sites.
                assert!(!output.calls.contains_key(caller));
                assert!(!file.items.iter().any(|item| matches!(item,
                    syn::Item::Fn(f) if f.sig.ident == native::source_symbol(caller))));
                assert_eq!(expected.len(), 4);
                assert!(expected.iter().all(|(id, _)| id == TO_VEC));
            } else {
                let symbol = if caller == &root {
                    quote::format_ident!("llmlang_main")
                } else {
                    native::source_symbol(caller)
                };
                let actual = sites(&mut emitted(&file, symbol)?.block.clone(), false);
                assert_eq!(actual, expected, "{owner} {caller}");
                assert_eq!(output.calls[caller], calls, "{caller}");
            }
            let [hex, ident, clones] =
                [HEX, IDENT, TO_VEC].map(|id| expected.iter().filter(|(callee, _)| callee == id).count());
            totals[0] += hex;
            totals[1] += ident;
            totals[2] += clones;
            let mut selected = calls.iter().filter(|edge| edge.callee_impl_hash == TO_VEC);
            if clones > 0 {
                let edge = selected.next().expect("missing stdlib.to_vec edge");
                check_binding(edge);
                edges.entry(caller.clone()).or_default().insert(edge.clone());
            }
            assert!(selected.next().is_none());
            // Re-run the original, candidate-only reader to track the
            // historical cohort independently of the new linked probe.
            let unlinked = callable_source::project_callable_source(
                &package,
                package.function_signature(function).map_err(validation)?,
                source,
            );
            if unlinked.is_err_and(|error| {
                error
                    .message
                    .ends_with("resolved interface stdlib.to_vec is outside the candidate package")
            }) {
                assert!(clones > 0 && caller != UNREACHABLE);
                if caller == AFTER_WIDENING {
                    assert_eq!(owner, OWNER);
                    assert!(additional.replace(clones).is_none());
                } else {
                    first.0 += 1;
                    first.1 += clones;
                }
            }
        }
        assert_eq!(totals, counts);
        assert_eq!(edges.len(), callers);
        let stored = package.tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| row["kind"] == "call_compatibility" && row["callee_impl_hash"] == TO_VEC)
            .map(|(key, row)| (key.clone(), row.clone()))
            .collect();
        assert_eq!(obligations::rows(&linked, &edges)?, stored);
    }
    assert_eq!(first, (22, 190));
    assert_eq!(additional, Some(5));
    Ok(())
}

#[test]
fn site_comparison_detects_argument_borrow_order_and_multiplicity_changes() {
    let provider = native::source_symbol(TO_VEC);
    let expected = sites(
        &mut syn::parse_quote!({
            let text = b"stdlib::to_vec(header)";
            stdlib::to_vec(prefix);
            stdlib::to_vec(b"");
            stdlib::to_vec(b"");
        }),
        true,
    );
    let check = |mut body: syn::Block| sites(&mut body, false);
    let a = quote!(#provider(&(prefix)[..]););
    let b = quote!(#provider(&(b"")[..]););
    assert_eq!(expected, check(syn::parse_quote!({ #a #b #b })));
    assert_ne!(expected, check(syn::parse_quote!({ #a #b })));
    assert_ne!(expected, check(syn::parse_quote!({ #b #a #b })));
    assert_ne!(expected, check(syn::parse_quote!({ #provider(prefix); #b #b })));
    assert_ne!(expected, check(syn::parse_quote!({ #a #b #provider(&(b"x")[..]); })));
}

#[test]
fn byte_vector_projection_keeps_the_selected_prototype_and_order() -> Result<()> {
    let mut package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let mut provider = Server::load_snapshot(&Path::new(PACKAGES).join("stdlib"))?.0;
    let imports = resolve(&package, &provider, BYTE_VECTORS)?;
    let row = &package.tables["functions"][super::bootstrap_path::PATH];
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"].as_str().unwrap();
    let project = |text: &str| {
        callable_source::project_with_imports(&package, signature.clone(), text, &imports)?
            .body_hash()
            .map_err(validation)
    };
    let hash = project(source)?;
    assert_eq!(hash, project(&source.replace("path", "joined"))?);
    assert_ne!(hash, project(&source.replace("to_vec(directory)", "to_vec(suffix)"))?);
    assert_ne!(hash, project(&source.replace("(path, suffix)", "(path, directory)"))?);
    for changed in [
        source.replace("let mut path", "let path"),
        source.replace("Vec<u8>", "Vec<u16>"),
        source.replace("to_vec(directory)", "to_vec(&directory[1..])"),
        source.replace("to_vec(directory)", "to_vec(directory, suffix)"),
        source.replace("(path, suffix)", "(path, path)"),
        source.replace("(path, suffix)", "(&mut path, suffix)"),
    ] {
        assert_ne!(changed, source);
        assert!(project(&changed).is_err(), "{changed}");
    }
    let unannotated = source.replace(": Vec<u8>", "");
    assert_eq!(hash, project(&unannotated)?);
    assert!(callable_source::project_callable_source(&package, signature, &unannotated).is_err());
    for id in [TO_VEC, super::bootstrap_path::EXTEND] {
        let mut changed = provider.clone();
        changed.tables.get_mut("functions").unwrap().get_mut(id).unwrap()["provided_contract_hash"] =
            serde_json::json!("ab".repeat(32));
        assert!(resolve(&package, &changed, BYTE_VECTORS).is_err());
        let mut changed = provider.clone();
        let binding =
            changed.tables.get_mut("bindings").unwrap().values_mut().find(|row| row["impl_hash"] == id).unwrap();
        binding["impl_hash"] = serde_json::json!("ab".repeat(32));
        assert!(resolve(&package, &changed, BYTE_VECTORS).is_err());
    }
    provider.selection.binding_version = None;
    assert!(resolve(&package, &provider, BYTE_VECTORS).is_err());
    package.manifest.dependencies.remove("stdlib");
    assert!(byte_vectors(&package).is_err());
    assert_eq!(hash, "348af19351d9cf143732446229531a80728a3571288b8ef7c953972f5f14d534");
    Ok(())
}

#[test]
fn full_literal_inputs_preserve_bytes_and_every_append_site() -> Result<()> {
    use llmlang_spg::canonical_ast::{Expression, Statement};
    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let imports = byte_vectors(&package)?;
    let row = &package.tables["functions"][super::bootstrap_path::CONTENT];
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"].as_str().unwrap();
    let project = |text: &str| callable_source::project_with_imports(&package, signature.clone(), text, &imports);
    let prefix = r#"&b"llmlang-spg-content/v1\0{\"content\":"[..]"#;
    assert_eq!(source.matches(prefix).count(), 1);
    let with = |input: &str| project(&source.replace(prefix, input));
    let original = project(source)?;
    assert_eq!(original, with(r#"b"llmlang-spg-content/v1\x00{\"content\":""#)?);
    let all: Vec<u8> = (0..=255).collect();
    let escaped: String = all.iter().map(|b| format!("\\x{b:02x}")).collect();
    let whole = format!("b\"{escaped}\"");
    for (input, expected) in [
        (r#"b"""#, b"".as_slice()),
        (r#"b"\0\xff\"\\\r\n\t\x00""#, b"\0\xff\"\\\r\n\t\0"),
        (r##"br#"\0"#"##, br"\0"),
        ("b\"ab\\\n   cd\"", b"abcd"),
        (whole.as_str(), all.as_slice()),
    ] {
        let body = with(input)?;
        assert_eq!(body, with(&format!("&({input})[..]"))?);
        let Statement::Let { initializer: Expression::PackageCall { arguments, .. }, .. } = &body.statements[0]
        else {
            panic!("missing byte vector initializer");
        };
        assert_eq!(
            arguments,
            &[Expression::ByteString { bytes: expected.to_vec(), length: expected.len() as u64 }]
        );
    }
    for invalid in [
        r#""x""#,
        r#"c"x""#,
        "b'x'",
        r#"b"x"u8"#,
        r#"b"\xGG""#,
        r#"#[cfg(test)] (b"x")"#,
        r#"&mut b"x"[..]"#,
        r#"&b"x"[..1]"#,
        r#"&b"x"[0..]"#,
        r#"&b"x"[..=0]"#,
        r#"b"x"[..]"#,
    ] {
        assert!(with(invalid).is_err(), "{invalid}");
    }
    assert!(project(&source.replace("(material, content)", r#"(b"", content)"#)).is_err());
    assert!(project(&source.replace("let mut material", "#[cfg(any())] let mut material")).is_err());
    let hash = original.body_hash().map_err(validation)?;
    let block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let hash_for =
        |body: syn::Block| project(&body.to_token_stream().to_string())?.body_hash().map_err(validation);
    assert_eq!(hash_for(block.clone())?, hash);
    let mut swapped = block.clone();
    swapped.stmts.swap(1, 3);
    let mut fewer = block.clone();
    fewer.stmts.remove(2);
    let mut extra = block.clone();
    extra.stmts.insert(2, block.stmts[2].clone());
    for changed in [swapped, fewer, extra] {
        assert_ne!(hash_for(changed)?, hash);
    }
    assert_ne!(with(&prefix.replace(r"\0", r"\x01"))?.body_hash().map_err(validation)?, hash);
    Ok(())
}
