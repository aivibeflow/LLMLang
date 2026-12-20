//! Compare the archived renderer and check its exact active vector dependencies.

#[path = "renderer_safety_comparison.rs"]
mod renderer_safety_comparison;
#[path = "renderer_successful_length.rs"]
mod renderer_successful_length;
#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
#[path = "renderer_joint_preflight.rs"]
mod renderer_joint_preflight;

use crate::{
    bootstrap_calls, callable_source, changes, dependency_upgrade, native,
    native_projection::PACKAGES, obligations, publication, unified_resolution::RequiredPins,
    validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        AstEnvelope, PackageCall, PackageCallSignature, BOOTSTRAP_LENGTH_CONTRACT,
        BOOTSTRAP_SCALAR_FRAME_RENDERER,
    },
    unified_imports::{self, ImportType},
    FunctionSignature,
};
use quote::ToTokens;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use syn::{
    visit_mut::{self, VisitMut},
    Block, Ident, TypePath,
};

const SIGNATURE: &str = "(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec";
const SIGNATURE_HASH: &str = "92cc8408632a0ca1e8854bdc7a9a0fc230e49f614542ad8cd54c40e4dab9bef8";
const ARCHIVE_BODY_HASH: &str = "719388ae866ca3ad6b6f1762fa4d3eb865b6c4d0b87b4a3bbeac0b1bc9d77953";
const NAMES: [&str; 2] = ["stdlib.to_vec", "stdlib.extend_from_slice"];
// Counts from the archived source, including early returns and match arms.
const VECTOR_SITE_COUNTS: [usize; 2] = [3, 96];

struct RendererIdentity {
    comparison_body: Value,
    body_hash: String,
    references: [PackageCall; 2],
}

struct ActiveSizeSpelling;

impl VisitMut for ActiveSizeSpelling {
    fn visit_type_path_mut(&mut self, path: &mut TypePath) {
        if path.qself.is_none() && path.path.is_ident("Usize") {
            let ident = &mut path.path.segments[0].ident;
            *ident = Ident::new("USize", ident.span());
        }
        visit_mut::visit_type_path_mut(self, path);
    }
}

fn archive() -> Result<Block> {
    let functions: Vec<Value> = serde_json::from_str(include_str!(
        "../../../packages/bootstrap_rust_compiller/functions.json"
    ))?;
    let row = functions
        .iter()
        .find(|row| row["implHash"] == BOOTSTRAP_SCALAR_FRAME_RENDERER)
        .filter(|row| row["functionSignatureHash"] == SIGNATURE_HASH)
        .filter(|row| row["providedContractHash"] == BOOTSTRAP_LENGTH_CONTRACT)
        .filter(|row| row["arch"] == "" && row["os"] == "")
        .ok_or_else(|| validation("missing archived frame renderer"))?;
    let source = row["canonicalBody"]
        .as_str()
        .ok_or_else(|| validation("missing archived frame renderer source"))?;
    syn::parse_str(source).map_err(validation)
}

fn archived_owner() -> Result<Program> {
    Ok(Server::load_snapshot(&Path::new(PACKAGES).join("bootstrap_rust_compiller"))?.0)
}

fn active_replay_source(mut syntax: Block) -> String {
    ActiveSizeSpelling.visit_block_mut(&mut syntax);
    syntax.to_token_stream().to_string()
}

fn retained_references(package: &Package) -> Result<[PackageCall; 2]> {
    let [clone, extend] =
        NAMES.map(|name| changes::pinned_package_requirement(package, "stdlib", name));
    let references = [clone?, extend?];
    for reference in &references {
        PackageCallSignature::byte_vector(reference).map_err(validation)?;
    }
    Ok(references)
}

fn import_map(references: impl IntoIterator<Item = PackageCall>) -> BTreeMap<String, PackageCall> {
    references
        .into_iter()
        .map(|reference| (reference.qualified_interface.clone(), reference))
        .collect()
}

// Compare the exact active spelling using the archived grammar and resolver.
fn identify(
    package: &Package,
    signature: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<RendererIdentity> {
    if !package.is_unified_profile()
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != SIGNATURE
        || provided != BOOTSTRAP_LENGTH_CONTRACT
        || target != ("", "")
    {
        return Err(validation(
            "frame renderer requires the exact portable signature and provided contract",
        ));
    }
    changes::check_exact_function_contract(package, provided)?;
    let references = retained_references(package)?;
    let syntax = archive()?;
    let replay_source = active_replay_source(syntax.clone());
    let submitted: Block = syn::parse_str(source).map_err(validation)?;
    if submitted.to_token_stream().to_string() != replay_source {
        return Err(validation(
            "frame renderer source differs from the exact active archived rendering",
        ));
    }
    let archived = archived_owner()?.package();
    let imports = import_map(references.clone());
    if imports != bootstrap_calls::byte_vectors(&archived)? {
        return Err(validation(
            "frame renderer vector requirements differ from the archived requirements",
        ));
    }
    // The legacy comparison grammar derives a positive-stride measure for
    // offset += 5. The ordinary active grammar still requires a counted
    // loop's guard to compare the same local that increments by one.
    let body = callable_source::project_with_imports(
        &archived,
        signature.clone(),
        &syntax.to_token_stream().to_string(),
        &imports,
    )?;
    let body_hash = body.body_hash().map_err(validation)?;
    if body_hash != ARCHIVE_BODY_HASH {
        return Err(validation(
            "changed active frame renderer typed source replay",
        ));
    }
    let ast = serde_json::to_value(AstEnvelope {
        encoding_version: 1,
        body,
    })?;
    let mut sites = Vec::new();
    dependency_upgrade::sites(&ast, "/canonical_body", &mut sites)?;
    let mut paths = BTreeSet::new();
    let mut counts = [0; 2];
    for (path, call) in &sites {
        let index = references
            .iter()
            .position(|reference| reference == call)
            .ok_or_else(|| {
                validation(format!(
                    "unexpected frame renderer vector requirement at {path}: {call:?}"
                ))
            })?;
        if !paths.insert(path) {
            return Err(validation(format!(
                "duplicate frame renderer vector site at {path}"
            )));
        }
        counts[index] += 1;
    }
    if counts != VECTOR_SITE_COUNTS {
        return Err(validation(format!(
            "frame renderer vector site counts differ: expected {VECTOR_SITE_COUNTS:?}, got {counts:?}"
        )));
    }
    Ok(RendererIdentity {
        comparison_body: ast,
        body_hash,
        references,
    })
}

struct VerifiedVectorLink {
    call: obligations::ResolvedCall,
    proof: Value,
}

// Keep the normal verifier's exact selected proof and assumptions together.
fn verified_vector_links(
    server: &Server,
    owner: &Program,
    renderer: &RendererIdentity,
) -> Result<[VerifiedVectorLink; 2]> {
    if !owner.unified || retained_references(&owner.package())? != renderer.references {
        return Err(validation(
            "frame renderer vector requirements differ from those owned by the caller",
        ));
    }
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let slot = unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
        .map_err(validation)?;
    let mut required = RequiredPins::default();
    required.path.push(owner.name.clone());
    let (_, provider) = required
        .select(server, owner, slot)?
        .ok_or_else(|| required.missing.expect("unresolved renderer stdlib pin"))?;
    if !provider.unified || provider.name != "stdlib" {
        return Err(validation(
            "frame renderer requires the selected unified stdlib",
        ));
    }
    let inputs = provider.publication_inputs()?;
    let target = native::LINUX_X86_64;
    let resolve = |reference: &PackageCall| -> Result<VerifiedVectorLink> {
        let selected = publication::select_package_binding(
            provider,
            reference,
            &reference.qualified_interface,
            target,
        )?;
        if selected.interface_hash != reference.required_interface_hash {
            return Err(validation(
                "frame renderer vector provider differs from its retained requirement",
            ));
        }
        let implementation = selected.implementation_hash;
        let provided = reference.required_contract_hash.as_str();
        let mut proof = json!({});
        dependency_upgrade::prove_bootstrap_vector_provider(
            server,
            owner,
            reference,
            provider,
            implementation,
            provided,
            &mut proof,
        )?;
        Ok(VerifiedVectorLink {
            call: obligations::ResolvedCall {
                callee_impl_hash: implementation.into(),
                required_contract_hash: provided.into(),
                binding: Some(selected.resolved_dependent_binding(target, &inputs)?),
            },
            proof,
        })
    };
    Ok([
        resolve(&renderer.references[0])?,
        resolve(&renderer.references[1])?,
    ])
}

fn candidate(version: String) -> Result<(Program, FunctionSignature, String)> {
    use unified_imports::Import;

    // This test retains real archived prototypes and rules under the unified
    // interface identities. It tests source identity, before provider proof.
    let mut owner = archived_owner()?;
    let compiler = owner.package();
    let stdlib = Server::load_snapshot(&Path::new(PACKAGES).join("stdlib"))?
        .0
        .package();
    let archived = bootstrap_calls::byte_vectors(&compiler)?;
    let mut manifest = compiler.manifest.clone();
    manifest.dependencies.clear();
    let mut candidate = Package::empty(manifest)
        .as_unified_profile()
        .map_err(validation)?;
    let import = Import {
        library: "stdlib".into(),
        kind: ImportType::NativePackage,
        version: Some(version),
    };
    candidate.tables.insert(
        "imports".into(),
        unified_imports::to_rows(&[import], false).map_err(validation)?,
    );
    for reference in archived.values() {
        let contract = &reference.required_contract_hash;
        let signature = &reference.function_signature_hash;
        candidate.tables.get_mut("contracts").unwrap().insert(
            contract.clone(),
            stdlib.tables["contracts"][contract].clone(),
        );
        candidate.tables.get_mut("contract_rules").unwrap().extend(
            stdlib.tables["contract_rules"]
                .iter()
                .filter(|(_, rule)| rule["contract_hash"] == *contract)
                .map(|(id, rule)| (id.clone(), rule.clone())),
        );
        candidate
            .tables
            .get_mut("function_signatures")
            .unwrap()
            .insert(
                signature.clone(),
                stdlib.tables["function_signatures"][signature].clone(),
            );
        candidate.tables.get_mut("interfaces").unwrap().insert(
            reference.required_interface_hash.clone(),
            json!({
                "interface_hash": reference.required_interface_hash,
                "name": reference.qualified_interface, "public_contract_hash": contract,
                "function_signature_hash": signature,
            }),
        );
    }
    candidate.tables.get_mut("contracts").unwrap().insert(
        BOOTSTRAP_LENGTH_CONTRACT.into(),
        compiler.tables["contracts"][BOOTSTRAP_LENGTH_CONTRACT].clone(),
    );

    let row = &compiler.tables["functions"][BOOTSTRAP_SCALAR_FRAME_RENDERER];
    let signature = compiler.function_signature(row).map_err(validation)?;
    let source = active_replay_source(archive()?);
    owner.manifest = candidate.manifest;
    owner.tables = candidate.tables;
    owner.unified = true;
    Ok((owner, signature, source))
}

#[test]
fn active_frame_renderer_identity_requires_exact_source_and_vector_metadata() -> Result<()> {
    use llmlang_spg::semantic_identity::SemanticFunction;

    let (owner, signature, source) = candidate("ab".repeat(32))?;
    let mut candidate = owner.package();
    let reconstruct = |package: &Package, text: &str| {
        identify(
            package,
            &signature,
            BOOTSTRAP_LENGTH_CONTRACT,
            text,
            ("", ""),
        )
    };
    let active = reconstruct(&candidate, &source)?;
    assert_eq!(active.body_hash, ARCHIVE_BODY_HASH);
    assert_eq!(
        reconstruct(&candidate, &format!("\n{source}\n"))?.comparison_body,
        active.comparison_body
    );
    let ordinary = callable_source::project_prefix_rewrite(
        &candidate,
        signature.clone(),
        &source,
        &import_map(active.references.clone()),
    )
    .unwrap_err();
    assert_eq!(ordinary.code, "ValidationFailed");
    assert!(ordinary.message.contains(
        "a counted while condition must contain exactly one comparison of its incremented counter with the bound"
    ));
    let row = SemanticFunction::new(
        SIGNATURE_HASH,
        active.comparison_body.clone(),
        BOOTSTRAP_LENGTH_CONTRACT,
        "",
        "",
    )
    .map_err(validation)?;
    let staging = llmlang_spg::unified_record_proto_json(
        &candidate.manifest,
        "functions",
        &row.impl_hash,
        &row.to_row().map_err(validation)?,
    )
    .unwrap_err();
    assert_eq!(
        staging.to_string(),
        "functions: U8 and USize remainders are comparison-only",
    );
    for (before, after) in [
        ("% 16", "% 15"),
        ("offset += 5", "offset += 4"),
        ("input [3]", "input [2]"),
    ] {
        let edit = source.replacen(before, after, 1);
        assert_ne!(source, edit, "lost renderer control {before}");
        assert!(reconstruct(&candidate, &edit).is_err(), "{before}");
    }
    assert!(identify(
        &candidate,
        &signature,
        BOOTSTRAP_LENGTH_CONTRACT,
        &source,
        native::LINUX_X86_64
    )
    .is_err());
    let clone = &active.references[0].required_interface_hash;
    candidate
        .tables
        .get_mut("interfaces")
        .unwrap()
        .remove(clone);
    assert!(reconstruct(&candidate, &source).is_err());
    let directory = crate::tests::private_state_directory();
    let server = Server::open(&directory.path().join("state"))?;
    match verified_vector_links(&server, &owner, &active) {
        Err(error) => assert_eq!(error.code, "MissingDependency"),
        Ok(_) => panic!("unavailable selected stdlib must fail closed"),
    }
    Ok(())
}

#[test]
#[ignore = "requires LLMLANG_ACTIVE_RENDERER_PACKAGES containing the regenerated unified packages"]
fn active_frame_renderer_vector_links_use_verified_current_publications() -> Result<()> {
    use llmlang_spg::semantic_identity::SemanticFunction;
    use std::path::PathBuf;

    let packages = PathBuf::from(std::env::var_os("LLMLANG_ACTIVE_RENDERER_PACKAGES").expect(
        "set LLMLANG_ACTIVE_RENDERER_PACKAGES to the regenerated state packages directory",
    ));
    let directory = crate::tests::private_state_directory();
    let mut server = Server::open(&directory.path().join("state"))?;
    let stdlib_path = packages.join("stdlib").join("@unified");
    let stdlib_inputs = Server::load_snapshot(&stdlib_path)?
        .0
        .publication_inputs()?;
    for library in ["builtin", "syscalls", "stdlib", "bootstrap_rust_compiller"] {
        if library == "syscalls"
            && stdlib_inputs["imports"]
                .get("syscalls:native_package")
                .is_none()
        {
            continue;
        }
        let path = packages.join(library).join("@unified");
        let expected = Server::load_snapshot(&path)?.0.publication_inputs()?;
        let selected = server.call("import_package", json!({"path": path}))?;
        assert_eq!(selected["version_hash"], expected["version_hash"]);
        assert_eq!(selected["imports"], expected["imports"]);
    }
    let stdlib = server.active_unified("stdlib")?.expect("active stdlib").1;
    let version = Server::unified_version_hash(stdlib)?;
    let owner = server
        .active_unified("bootstrap_rust_compiller")?
        .expect("active compiler")
        .1;
    let signature =
        llmlang_spg::resolve_function_signature(&owner.manifest, SIGNATURE_HASH, SIGNATURE)
            .map_err(validation)?;
    let source = active_replay_source(archive()?);
    let renderer = identify(
        &owner.package(),
        &signature,
        BOOTSTRAP_LENGTH_CONTRACT,
        &source,
        ("", ""),
    )?;
    assert_eq!(renderer.body_hash, ARCHIVE_BODY_HASH);
    let links = verified_vector_links(&server, &owner, &renderer)?;
    let append_site: syn::Stmt = syn::parse_quote!(
        stdlib::extend_from_slice(module, &caller_output[..]);
    );
    let append_hash = json!(crate::hash(&append_site.to_token_stream().to_string())?);
    let append = super::dispatch_calls::replay_append(&server, owner, &append_hash)?;
    assert_eq!(append["status"], "CHECKED_CONDITIONAL");
    assert_eq!(append["source_hash"], append_hash);
    assert_eq!(append["call"], serde_json::to_value(&links[1].call)?);
    assert_eq!(append["proof"], links[1].proof);
    assert!(super::dispatch_calls::replay_append(&server, owner, &Value::Null).is_err());
    for (link, reference) in links.iter().zip(&renderer.references) {
        let binding = link.call.binding.as_ref().expect("exact selected binding");
        assert_eq!(binding.interface.version_hash, version);
        assert_eq!(
            binding.interface.interface_hash,
            reference.required_interface_hash
        );
        assert_eq!(
            link.call.required_contract_hash,
            reference.required_contract_hash
        );
        assert!(binding.provider_inputs_hash.is_some());
        let checks = link.proof["implementation_proof"]["checks"]
            .as_array()
            .expect("provider proofs");
        assert_eq!(checks.len(), 2);
        for (check, kind) in checks.iter().zip(["body_conformance", "public_refinement"]) {
            assert_eq!(check["status"], "VERIFIED");
            assert_eq!(check["kind"], kind);
            assert_eq!(check["implementation_hash"], link.call.callee_impl_hash);
            assert_eq!(check["contract_hash"], link.call.required_contract_hash);
        }
    }
    // The archived identity test above retains the historical loop. Reconstruct the
    // distinct guarded body with the same two exact, now verified active requirements.
    let (named, guarded) = super::renderer_counted_comparison::rebuild_guarded_candidate(
        archive()?,
        &signature,
        renderer.references.clone(),
    )?;
    let references = [&renderer.references[0], &renderer.references[1]];
    let receipts = [&links[0].call, &links[1].call];
    let safety = renderer_safety_comparison::check(&guarded.body, references, receipts)?;
    assert_eq!(safety["status"], "CHECKED_LOCAL_SAFETY_UNDER_VECTOR_PREMISES");
    assert_eq!(
        safety["sites"].as_array().expect("typed safety sites").len(),
        255
    );
    let query_hash = safety["query_hash"].as_str().expect("renderer safety query hash");
    llmlang_spg::check_hash(query_hash).map_err(validation)?;
    renderer_safety_comparison::check_negative_controls(&guarded.body, references)?;
    renderer_safety_comparison::check_receipt_controls(&guarded.body, references, receipts);
    let lengths = renderer_successful_length::check(
        &guarded.body,
        references,
        &links,
        &safety,
        &append_site,
        &append,
    )?;
    assert_eq!(lengths["single"]["lengths"]["one_output_maximum_bytes"], 164_931);
    assert_eq!(lengths["paired"]["successful_pair_maximum_bytes"], 329_862);
    renderer_successful_length::check_negative_controls(
        &guarded.body,
        references,
        &links,
        &safety,
        &append,
        &lengths,
    )?;

    let mut comparison = SemanticFunction::new(
        SIGNATURE_HASH,
        serde_json::to_value(&guarded)?,
        BOOTSTRAP_LENGTH_CONTRACT,
        native::LINUX_X86_64.0,
        native::LINUX_X86_64.1,
    )
    .map_err(validation)?;
    comparison.named_text = Some(named);
    let refusal = llmlang_spg::unified_record_proto_json(
        &owner.manifest,
        "functions",
        &comparison.impl_hash,
        &comparison.to_row().map_err(validation)?,
    )
    .expect_err("active renderer safety preflight must preserve the comparison-only storage gate");
    assert_eq!(
        refusal.to_string(),
        "functions: counted renderer is available only for comparison"
    );

    println!(
        "guarded_renderer_active_vector_safety {}",
        json!({
            "preflight": safety,
            "active_stdlib_version": version,
            "active_stdlib_inputs": stdlib_inputs,
            "provider_proofs": [&links[0].proof, &links[1].proof],
            "storage_refusal": refusal.to_string(),
        })
    );

    println!("guarded_renderer_successful_length {lengths}");

    #[cfg(all(target_arch = "x86_64", target_os = "linux"))]
    {
        let joint = renderer_joint_preflight::check(
            &server, owner, &comparison, &renderer, &safety, &lengths, &append_site, &append,
        )?;
        assert_eq!(joint["status"], "CHECKED_DETACHED_LOWERING_PUBLICATION_REFUSED");
        println!("guarded_renderer_joint_preflight {joint}");
    }

    let mut stale = owner.clone();
    let mut imports =
        unified_imports::from_rows(&stale.tables["imports"], false).map_err(validation)?;
    let import = imports
        .iter_mut()
        .find(|import| import.library == "stdlib" && import.kind == ImportType::NativePackage)
        .expect("active compiler stdlib pin");
    assert_eq!(import.version.as_deref(), Some(version));
    import.version = Some("ab".repeat(32));
    stale.tables.insert(
        "imports".into(),
        unified_imports::to_rows(&imports, false).map_err(validation)?,
    );
    match verified_vector_links(&server, &stale, &renderer) {
        Err(error) => assert_eq!(error.code, "MissingDependency"),
        Ok(_) => panic!("stale selected stdlib must fail closed"),
    }
    assert_eq!(
        super::dispatch_calls::replay_append(&server, &stale, &append_hash)
            .unwrap_err()
            .code,
        "MissingDependency"
    );
    Ok(())
}
