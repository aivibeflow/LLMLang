//! Refusal-only closure for one proposed entry and the freestanding translation
//! unit. There is no arbitrary main, pre-existing code or provider callback.
use super::*;
use crate::{native_static, primitive_contracts, syscall_contracts};
use std::collections::{BTreeMap, BTreeSet};

use llmlang_spg::canonical_ast::empty_length_contract as PLAIN;
const SIGNATURE: &str = "() -> ExitStatus";

// Validate the complete application request on the original workspace. The
// normal frontend stopped at the first unbound call, before bind/set_entry.
fn entry(owner: &Program, operations: &Value, source_hash: &Value) -> Result<Value> {
    if !owner.unified
        || owner.selection != crate::changes::Selection::default()
        || !owner.manifest.dependencies.is_empty()
        || owner.tables.iter().any(|(name, rows)| {
            rows.len()
                != match name.as_str() {
                    "contracts" | "imports" | "versions" => 1,
                    "interfaces" | "function_signatures" => 3,
                    _ => 0,
                }
        })
        || !owner.tables["contracts"].contains_key(PLAIN())
    {
        return Err(validation(
            "pipe root requires only the three selected requirements and empty contract",
        ));
    }
    let name = format!("{}.main", owner.name);
    let body = crate::changes::local_entry_source(
        operations, &name, SIGNATURE, PLAIN(), native::LINUX_X86_64,
    )?;
    if source_hash != &super::super::source_hash(&body)?
        || !super::super::pipe_memory::matches(&syn::parse_str(&body).map_err(validation)?)
    {
        return Err(validation(
            "expected only the whole-pair entry, signature, binding and root",
        ));
    }
    Ok(
        json!({"role":name,"signature":SIGNATURE,"contract":PLAIN(),"target":native::LINUX_X86_64,
        "workspace_version":Server::unified_version_hash(owner)?,
        "workspace_hash":hash(&("llmlang-pipe-workspace/v1",owner))?,
        "operations_hash":hash(&("llmlang-pipe-request/v1",operations))?}),
    )
}

// Use the reviewed ordinary edges only. No File issuer or File ownership
// policy applies. Each use of the raw primitive in the closed unit has a
// fixed number, checked again in the native body checkers and the unit pin.
fn selected(server: &Server, provider: &Program, roles: &Value) -> Result<Value> {
    let mut edges = BTreeMap::new();
    let raw = primitive_implementation()?;
    let mut reachable = BTreeSet::from([raw]);
    for role in &interfaces()? {
        let implementation = roles[role]["implementation"]
            .as_str()
            .ok_or_else(|| validation("missing selected role"))?;
        if !reachable.insert(implementation) {
            return Err(validation("aliased pipe role"));
        }
        edges.insert(implementation, vec![raw]);
    }
    let package = server.combined_package(provider)?;
    let boundary =
        primitive_contracts::resolve(&package, &reachable, &edges, native::LINUX_X86_64)?;
    let mut checked =
        server.review_scoped_transfers(provider, &package, &reachable, &boundary.rows)?;
    let mut evidence = json!({});
    let plans = providers(&package, roles)?;
    let [(input, _), _, (release, _)] = required_operations()?;
    for (role, plan) in interfaces()?.iter().zip(plans) {
        let number = plan.number()?;
        let implementation = roles[role]["implementation"].as_str().unwrap();
        let proof = checked
            .remove(implementation)
            .ok_or_else(|| validation("missing selected conditional evidence"))?;
        let id = proof["obligation_hash"]
            .as_str()
            .ok_or_else(|| validation("missing selected compatibility"))?;
        let correspondence = &proof["correspondence"];
        if number != release {
            let transfer: dependent_syscall::OrdinaryTransfer =
                serde_json::from_value(correspondence["conditional_transfer"].clone())?;
            let mode = if number == input { Mode::Read } else { Mode::Write };
            plan.check_transfer(mode, &transfer)?;
        }
        if !provider.tables["verification_obligations"].contains_key(id)
            || (number == release
                && !syscall_contracts::is_recorded_close_effect(
                    &correspondence["conditional_descriptor"],
                )?)
            || correspondence["primitive_obligation_hash"] != id
            || correspondence["ordinary_implementation_hash"] != implementation
        {
            return Err(validation("incorrect pipe transfer or cleanup boundary"));
        }
        evidence[role] = json!({"number":number,"obligation":id,"conditional_query":proof["query_hash"],
            "implementation":implementation,"primitive":raw});
    }
    Ok(evidence)
}

// Rename only complete implementation identifiers, including tokens in
// macro arguments. Reject occurrences in comments, literals and longer
// identifiers. Keep every other byte for the independent closed-unit check.
fn replay_symbol(source: &str, actual: &str, historical: &str) -> Result<String> {
    use proc_macro2::{TokenStream, TokenTree};
    let bad = || validation("changed selected pipe identifier");
    let file = syn::parse_file(source).map_err(validation)?;
    unique(&file, actual)?;
    if actual != historical && source.contains(historical) {
        return Err(bad());
    }
    let mut pending = vec![source.parse::<TokenStream>().map_err(|_| bad())?];
    let mut count = 0;
    while let Some(stream) = pending.pop() {
        for token in stream {
            match token {
                TokenTree::Group(group) => pending.push(group.stream()),
                TokenTree::Ident(name) if name == actual => count += 1,
                _ => {}
            }
        }
    }
    // One definition and at least one use. The complete reviewed source
    // binds the exact number, position and arguments of every invocation.
    if count < 2 || source.matches(actual).count() != count {
        return Err(bad());
    }
    Ok(source.replace(actual, historical))
}

// Restore only implementation identifiers in a copy of the closed template.
// Each selected body and its raw call were checked before composition. Derive
// both spellings from the same typed wrapper and distinct raw interface pins.
fn unit_for_review(unit: &str) -> Result<String> {
    use llmlang_spg::{
        named_function_text::NamedFunctionText,
        semantic_identity::SemanticFunction,
    };
    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let packet = &syscall_contracts::archive()?.packets.transfer;
    let live = syscall_contracts::primitive_reference()?;
    let prior = syscall_contracts::comparison_reference(&live)?
        .ok_or_else(|| validation("missing reviewed raw operation"))?;
    let mut normalized = unit.to_owned();
    let (release, _) = syscall_contracts::DescriptorUse::RELEASE.operation().map_err(validation)?;
    for (number, role) in required_operations()? {
        let (wrapper, key) = if number == release {
            (&packet["descriptors"][role], "signature_hash")
        } else {
            (&packet["transfers"][role]["unified_candidate"], "function_signature_hash")
        };
        let pin = wrapper[key].as_str().ok_or_else(|| validation("missing pipe prototype"))?;
        let signature = llmlang_spg::resolve_function_signature(
            &manifest, pin, wrapper["signature"].as_str().unwrap_or_default(),
        ).map_err(validation)?;
        let args = signature.typed["parameters"].as_array()
            .ok_or_else(|| validation("missing pipe parameters"))?.iter()
            .map(|arg| {
                let name = arg["name"].as_str().ok_or_else(|| validation("missing pipe argument"))?;
                syn::parse_str::<Ident>(name).map_err(validation)
            })
            .collect::<Result<Vec<_>>>()?;
        let derive = |reference: &llmlang_spg::canonical_ast::PackageCall| -> Result<String> {
            let tail = llmlang_spg::canonical_ast::syscall_adapter::SyscallTail {
                main: reference.qualified_interface.replace('.', "::"),
                number,
                args: args.clone(),
                fallback: None,
            };
            let (named, body) = NamedFunctionText::from_ordinary_scoped_syscall(
                &tail, &signature, reference.clone(),
            ).map_err(validation)?;
            Ok(SemanticFunction::from_projection(
                pin, serde_json::to_value(body)?, PLAIN(), "x86_64", "linux", Some(named),
            ).map_err(validation)?.impl_hash)
        };
        let selected = derive(&live)?;
        if selected != syscall_contracts::descriptor_implementation(role)? {
            return Err(validation("unreviewed selected pipe operation"));
        }
        let actual = native::source_symbol(&selected).to_string();
        let historical = native::source_symbol(&derive(&prior)?).to_string();
        normalized = replay_symbol(&normalized, &actual, &historical)?;
    }
    Ok(normalized)
}

fn freestanding(start: &str, unit: &str) -> Result<String> {
    // Only the unchanged runtime with no injected static initializer
    // belongs to this profile. Both the runtime and the complete private
    // unit are covered by the single closed-source review below.
    if start != include_str!("../native_start.rs") {
        return Err(validation("unexpected private startup"));
    }
    let template = unit_for_review(unit)?;
    let bridge = quote! {
        type ExitStatus=i32;
        fn llmlang_initialize_runtime(){}
        fn llmlang_main()->ExitStatus{unsafe{owners::run()}}
    };
    // With a fixed prefix and the same bridge and runtime suffix, every
    // byte of the normalized unit is bound by the freestanding review.
    // Keep the historical identity until independent semantic checks
    // cover the complete control flow, including macro bodies and cleanup.
    let compose = |body: &str| format!("#![no_main]\n{body}\n{bridge}\n{start}");
    let reviewed = compose(&template);
    if hash(&("llmlang-pipe-freestanding/v1", &reviewed))?
        != crate::reviewed_digest("VERILANG_REVIEW_FREESTANDING_PIPE")
    {
        return Err(validation("unreviewed freestanding source"));
    }
    let source = compose(unit);
    syn::parse_file(&source).map_err(validation)?;
    Ok(source)
}

pub(super) fn review(
    server: &Server,
    owner: &Program,
    provider: &Program,
    operations: &Value,
    lowering: &Value,
    comparison: &Comparison,
) -> Result<Value> {
    let unit = &comparison.unit;
    let mut syscalls = comparison.syscalls.clone();
    // rt_sigaction and exit_group belong to the independently pinned startup.
    syscalls.extend([13, 231]);
    let q = &lowering["query"];
    let entry = entry(owner, operations, &q["caller_source_hash"])?;
    let edges = selected(server, provider, &q["selected"])?;
    let startup = native_static::Plan::default()
        .startup(include_str!("../native_start.rs"), "llmlang_entry")?;
    let source = freestanding(&startup, unit)?;
    let query = json!({"status":"PRIVATE_ROOT_COMPARISON","entry":entry,"selected":edges,
        "lowering":lowering["query_hash"],"startup":hash(&("llmlang-pipe-start/v1",&startup))?,
        "unit":hash(&("llmlang-private-pipe-rust/v1",unit))?,
        "freestanding_source":hash(&("llmlang-pipe-freestanding/v1",source))?,
        "private_entry":"_start","explicit_syscalls":syscalls,
        "explicit_restart_excluded_in_private_source":true,
        "process_environment_checked":false,"deployed_process_checked":false,
        "selected_issuers":[],"missing_typed_providers":comparison.missing,
        "kernel_issuance_checked":false,"application_admitted":false,"native_binary_verified":false});
    Ok(json!({"query_hash":hash(&("llmlang-pipe-root/v1",&query))?,"query":query}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, process::Command};

    #[test]
    fn entry_request_binds_local_ids_without_assuming_their_spelling() -> Result<()> {
        let check = |request: &Value| crate::changes::local_entry_source(
            request, "client.main", SIGNATURE, PLAIN(), native::LINUX_X86_64,
        );
        let batch = json!([
            {"op":"put_function","id":"compute","signature":SIGNATURE,"canonical_body":"{ return 4; }",
             "provided_contract":PLAIN(),"arch":"x86_64","os":"linux"},
            {"op":"put_interface","id":"api","name":"client.main","signature":SIGNATURE,"public_contract":PLAIN()},
            {"op":"bind","interface":{"local":"api"},"implementation":{"local":"compute"},
             "arch":"x86_64","os":"linux","expected_implementation":null},
            {"op":"set_entry_point","implementation":{"local":"compute"},"expected_implementation":null}
        ]);
        // Only request wiring is checked here. The root still checks the
        // independently bound source digest and the whole-pair frame.
        assert_eq!(check(&batch)?, "{ return 4; }");
        let mut another = batch[0].clone();
        another["id"] = json!("alternative");
        another["canonical_body"] = json!("{ return 5; }");
        let proposals = json!([another, batch[0]]);
        let earlier = super::super::super::source_hash("{ return 4; }")?;
        let recover = |ops| crate::changes::proposed_body(ops, |text| {
            Ok(super::super::super::source_hash(text)? == earlier)
        });
        assert_eq!(recover(&proposals)?, "{ return 4; }");
        assert!(recover(&json!([another])).is_err());
        for (step, field, replacement) in [
            (0, "provided_contract", json!("ab".repeat(32))),
            (0, "previous", Value::Null),
            (1, "name", json!("other.main")),
            (1, "signature", json!("() -> I32")),
            (2, "interface", json!({"local":"compute"})),
            (2, "implementation", json!({"local":"api"})),
            (2, "arch", json!("aarch64")),
            (3, "implementation", json!({"local":"stale"})),
            (3, "expected_implementation", json!("ab".repeat(32))),
        ] {
            let mut changed = batch.clone();
            changed[step][field] = replacement;
            assert!(check(&changed).is_err());
        }
        for id in ["compute", " "] {
            let mut changed = batch.clone();
            changed[1]["id"] = json!(id);
            changed[2]["interface"]["local"] = json!(id);
            assert!(check(&changed).is_err());
        }
        Ok(())
    }

    #[test]
    fn current_selected_graph_requires_each_exact_compatibility_row() -> Result<()> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        let directory = crate::tests::private_state_directory();
        let mut server = Server::open_with_store(directory.path(), crate::StateStore::Memory)?;
        for name in ["builtin", "syscalls"] {
            server.call("import_package", json!({"path":root.join(name)}))?;
        }
        let (_, provider) = server.active_unified("syscalls")?.unwrap();
        let catalog = Server::native_catalog(provider)?;
        let mut roles = json!({});
        for role in &interfaces()? {
            let (_, implementation) =
                catalog[role].select(native::LINUX_X86_64, &provider.tables["functions"])?;
            roles[role] = json!({"implementation":implementation});
        }
        let checked = selected(&server, provider, &roles)?;
        for (interface, expected) in interfaces()?.iter().zip([0, 1, 3]) {
            assert_eq!(checked[interface]["number"], expected);
        }
        for role in &interfaces()? {
            let id = checked[role]["obligation"].as_str().unwrap();
            let mut copy = provider.clone();
            let rows = copy.tables.get_mut("verification_obligations").unwrap();
            rows.get_mut(id).unwrap()["callee_impl_hash"] = json!("0".repeat(64));
            assert!(selected(&server, &copy, &roles).is_err());
            copy.tables
                .get_mut("verification_obligations")
                .unwrap()
                .remove(id);
            assert!(selected(&server, &copy, &roles).is_err());
        }
        let names = interfaces()?;
        let read = roles[&names[0]].clone();
        roles[&names[0]] = roles[&names[1]].clone();
        roles[&names[1]] = read;
        assert!(selected(&server, provider, &roles).is_err());
        Ok(())
    }

    fn fixture() -> Result<String> {
        let (file, names, providers) = super::super::tests::selected()?;
        Ok(comparison(&file, names, &providers)?.unit)
    }
    #[test]
    fn historical_symbol_replay_tracks_tokens_and_preserves_other_bytes() -> Result<()> {
        let rewrite = |source: &str| replay_symbol(source, "selected", "earlier");
        let source = "fn selected() {} fn f(){ selected(); invoke!(selected()); selected(); selected(); }";
        assert_eq!(rewrite(source)?, source.replace("selected", "earlier"));
        for extra in [
            " // selected", " const X: &str = \"selected\";", " fn selected_more() {}",
            " fn selected() {}", " fn earlier() {}",
        ] {
            assert!(rewrite(&format!("{source}{extra}")).is_err(), "{extra}");
        }
        assert!(rewrite("fn selected() {}").is_err());
        assert!(rewrite("fn f(){ selected(); selected(); }").is_err());
        Ok(())
    }

    #[test]
    fn changes_anywhere_in_the_closed_unit_invalidate_review() -> Result<()> {
        let start = include_str!("../native_start.rs");
        let unit = fixture()?;
        freestanding(start, &unit)?;
        // The composite review covers bytes outside the parsed call graph.
        assert!(freestanding(start, &format!("{unit} ")).is_err());
        assert!(freestanding(start, &format!("{unit} fn unused() {{}}")).is_err());
        assert!(freestanding(&format!("{start} "), &unit).is_err());
        for role in ["read", "write", "close"] {
            let selected = native::source_symbol(syscall_contracts::descriptor_implementation(role)?).to_string();
            let substituted = native::source_symbol(&"cd".repeat(32)).to_string();
            let changed = unit.replace(&selected, &substituted);
            assert_ne!(changed, unit);
            assert!(freestanding(start, &changed).is_err());
        }
        for (old, new) in [
            ("raw_syscall(13", "raw_syscall(219"),
            ("231usize", "219usize"),
            (
                "llmlang_initialize_runtime();",
                "unsafe{raw_syscall(219,[0;6]);}",
            ),
            ("call {entry}", "call elsewhere"),
        ] {
            let changed = start.replace(old, new);
            assert_ne!(changed, start);
            assert!(freestanding(&changed, &unit).is_err());
        }
        for (old, new) in [
            ("finish (reader , writer)", "true"),
            ("writer as u32", "reader as u32"),
            ("struct Reader", "#[derive(Clone,Copy)]struct Reader"),
            ("entry . revents = 0", "entry . fd = 1"),
            ("& mut fds ,", "& mut fds [0] ,"),
            ("reader == writer", "false"),
            ("let closed", "unsafe{raw_syscall(219,[0;6]);} let closed"),
            ("let input", "if output.is_err(){return false;}let input"),
        ] {
            let changed = unit.replace(old, new);
            assert_ne!(changed, unit, "{old}");
            assert!(freestanding(start, &changed).is_err());
        }
        Ok(())
    }

    #[test]
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn freestanding_static_link_and_ir_without_execution() -> Result<()> {
        let unit = fixture()?;
        let source = freestanding(include_str!("../native_start.rs"), &unit)?;
        let dir = crate::tests::private_state_directory();
        let path = dir.path();
        fs::write(path.join("root.rs"), &source)?;
        let status = Command::new(std::env::var_os("RUSTC").unwrap_or("rustc".into()))
            .current_dir(path)
            .args([
                "--edition=2021",
                "-O",
                "-Cpanic=abort",
                "-Crelocation-model=static",
                "-Clink-arg=-nostdlib",
                "-Clink-arg=-static",
                "--emit=llvm-ir,link",
                "root.rs",
            ])
            .status()?;
        assert!(status.success());
        let ir = fs::read_to_string(path.join("root.ll"))?;
        let mut seen = BTreeSet::<u16>::new();
        for line in ir
            .lines()
            .filter(|line| line.contains(" asm ") && line.contains("syscall"))
        {
            assert!(line.contains("asm sideeffect"), "{line}");
            let (_, args) = line
                .split_once("~{memory}\"(i64 ")
                .unwrap_or_else(|| panic!("{line}"));
            let (number, _) = args.split_once(',').unwrap();
            seen.insert(number.parse().unwrap());
        }
        assert_eq!(seen, BTreeSet::from([0, 1, 3, 7, 13, 231, 293]));
        let output = Command::new("readelf")
            .current_dir(path)
            .args(["-lWs", "root"])
            .output()?;
        assert!(output.status.success());
        let elf = String::from_utf8(output.stdout).unwrap();
        assert!(elf.contains(" _start") && !elf.contains("INTERP") && !elf.contains("DYNAMIC"));
        assert!(!elf
            .lines()
            .any(|line| line.contains(" UND ") && !line.trim_start().starts_with("0:")));
        eprintln!(
            "private root {} static no execution {seen:?}",
            hash(&("llmlang-pipe-freestanding/v1", source))?
        );
        Ok(())
    }
}
