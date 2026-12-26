//! Refusal-only closure for one proposed entry and the freestanding translation
//! unit. There is no arbitrary main, pre-existing code or provider callback.
use super::*;
use crate::{native_static, primitive_contracts, syscall_contracts};
use std::collections::{BTreeMap, BTreeSet};

const PLAIN: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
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
        || !owner.tables["contracts"].contains_key(PLAIN)
    {
        return Err(validation(
            "pipe root requires only the three selected requirements and empty contract",
        ));
    }
    let name = format!("{}.main", owner.name);
    let body = operations[0]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing pipe source"))?;
    let expected = json!([
        {"op":"put_function","id":"main","signature":SIGNATURE,"canonical_body":body,
            "provided_contract":PLAIN,"arch":"x86_64","os":"linux"},
        {"op":"put_interface","id":"entry","name":name,"signature":SIGNATURE,"public_contract":PLAIN},
        {"op":"bind","interface":{"local":"entry"},"implementation":{"local":"main"},
            "arch":"x86_64","os":"linux","expected_implementation":null},
        {"op":"set_entry_point","implementation":{"local":"main"},"expected_implementation":null}
    ]);
    if operations != &expected
        || source_hash != &hash(&("llmlang-linux-frame-source/v1", body))?
        || !super::super::pipe_memory::matches(&syn::parse_str(body).map_err(validation)?)
    {
        return Err(validation(
            "expected only the whole-pair entry, signature, binding and root",
        ));
    }
    Ok(
        json!({"role":name,"signature":SIGNATURE,"contract":PLAIN,"target":native::LINUX_X86_64,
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
    let mut reachable = BTreeSet::from([RAW]);
    for role in ROLES {
        let implementation = roles[role]["implementation"]
            .as_str()
            .ok_or_else(|| validation("missing selected role"))?;
        if !reachable.insert(implementation) {
            return Err(validation("aliased pipe role"));
        }
        edges.insert(implementation, vec![RAW]);
    }
    let package = server.combined_package(provider)?;
    let boundary =
        primitive_contracts::resolve(&package, &reachable, &edges, native::LINUX_X86_64)?;
    let mut checked =
        server.review_scoped_transfers(provider, &package, &reachable, &boundary.rows)?;
    let mut evidence = json!({});
    for (role, number) in ROLES.into_iter().zip([0, 1, 3]) {
        let implementation = roles[role]["implementation"].as_str().unwrap();
        let proof = checked
            .remove(implementation)
            .ok_or_else(|| validation("missing selected conditional evidence"))?;
        let id = proof["obligation_hash"]
            .as_str()
            .ok_or_else(|| validation("missing selected compatibility"))?;
        let correspondence = &proof["correspondence"];
        if number != 3 {
            let transfer: dependent_syscall::OrdinaryTransfer =
                serde_json::from_value(correspondence["conditional_transfer"].clone())?;
            if (transfer.buffer_parameter, transfer.count_parameter) != (1, 2)
                || transfer.requires_writable_buffer != (number == 0)
                || transfer.successful_read_frame.is_some() != (number == 0)
            {
                return Err(validation(
                    "expected exact reader and writer operands and prefix",
                ));
            }
        }
        if !provider.tables["verification_obligations"].contains_key(id)
            || (number == 3
                && !syscall_contracts::is_recorded_close_effect(
                    &correspondence["conditional_descriptor"],
                )?)
            || correspondence["primitive_obligation_hash"] != id
            || correspondence["ordinary_implementation_hash"] != implementation
        {
            return Err(validation("incorrect pipe transfer or cleanup boundary"));
        }
        evidence[role] = json!({"number":number,"obligation":id,"conditional_query":proof["query_hash"],
            "implementation":implementation,"primitive":RAW});
    }
    Ok(evidence)
}

// Exact reviewed closed source templates. The first contains only
// _start -> entry -> empty init / sigaction(13) / llmlang_main / exit_group(231),
// panic/personality -> exit, and the freestanding memory routines. The second
// is the entire previously reviewed private unit, including non-copy owners,
// selected read/write/close bodies, trap and whole loans. Reject any changed
// item, even an extra private helper or a change inside a macro.
const START: &str = "1af47e5abaa51ef5bbabec8f2bcd4448a7fdaa110a4e932f07fe154ca303bb90";
const UNIT: &str = "3a4af93545707def8dcf6a2ff818b8891d6d70bd21ed428cc36ff52127690832";

fn freestanding(start: &str, unit: &str) -> Result<String> {
    if hash(&("llmlang-pipe-start/v1", start))? != START
        || hash(&("llmlang-private-pipe-rust/v1", unit))? != UNIT
    {
        return Err(validation(
            "unreviewed pipe startup, caller, cleanup or trap",
        ));
    }
    let bridge = quote! {
        type ExitStatus=i32;
        fn llmlang_initialize_runtime(){}
        fn llmlang_main()->ExitStatus{unsafe{owners::run()}}
    };
    let source = format!("#![no_main]\n{unit}\n{bridge}\n{start}");
    // Bind the bridge too. This pin covers the complete reviewed unit from
    // the freestanding static-link test, including the empty initializer.
    if hash(&("llmlang-pipe-freestanding/v1", &source))?
        != "b46902a8ce7418eb6237d049213f4ffb143fd1cb9148111e2f2d851eb21a4a7a"
    {
        return Err(validation("unreviewed freestanding bridge"));
    }
    syn::parse_file(&source).map_err(validation)?;
    Ok(source)
}

pub(super) fn review(
    server: &Server,
    owner: &Program,
    provider: &Program,
    operations: &Value,
    lowering: &Value,
    unit: &str,
) -> Result<Value> {
    let q = &lowering["query"];
    let entry = entry(owner, operations, &q["caller_source_hash"])?;
    let edges = selected(server, provider, &q["selected"])?;
    let startup = native_static::Plan::default()
        .startup(include_str!("../native_start.rs"), "llmlang_entry")?;
    let source = freestanding(&startup, unit)?;
    let query = json!({"status":"PRIVATE_ROOT_COMPARISON","entry":entry,"selected":edges,
        "lowering":lowering["query_hash"],"startup":START,"unit":UNIT,
        "freestanding_source":hash(&("llmlang-pipe-freestanding/v1",source))?,
        "private_entry":"_start","explicit_syscalls":[0,1,3,7,13,231,293],
        "explicit_restart_excluded_in_private_source":true,
        "process_environment_checked":false,"deployed_process_checked":false,
        "selected_issuers":[],"missing_typed_providers":["pipe2","poll"],
        "kernel_issuance_checked":false,"application_admitted":false,"native_binary_verified":false});
    Ok(json!({"query_hash":hash(&("llmlang-pipe-root/v1",&query))?,"query":query}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, process::Command};

    #[test]
    fn current_selected_graph_requires_each_exact_compatibility_row() -> Result<()> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/profiles/linux-framing");
        let directory = crate::tests::private_state_directory();
        let mut server = Server::open_with_store(directory.path(), crate::StateStore::File)?;
        for name in ["builtin", "syscalls"] {
            server.call("import_package", json!({"path":root.join(name)}))?;
        }
        let (_, provider) = server.active_unified("syscalls")?.unwrap();
        let catalog = Server::native_catalog(provider)?;
        let mut roles = json!({});
        for role in ROLES {
            let (_, implementation) =
                catalog[role].select(native::LINUX_X86_64, &provider.tables["functions"])?;
            roles[role] = json!({"implementation":implementation});
        }
        let checked = selected(&server, provider, &roles)?;
        for role in ROLES {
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
        let read = roles[ROLES[0]].clone();
        roles[ROLES[0]] = roles[ROLES[1]].clone();
        roles[ROLES[1]] = read;
        assert!(selected(&server, provider, &roles).is_err());
        Ok(())
    }

    fn fixture() -> Result<String> {
        let (file, names) = super::super::tests::selected()?;
        Ok(comparison(&file, names)?.1)
    }
    #[test]
    fn changes_anywhere_in_the_closed_unit_invalidate_review() -> Result<()> {
        let start = include_str!("../native_start.rs");
        let unit = fixture()?;
        freestanding(start, &unit)?;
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
