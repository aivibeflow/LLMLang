use super::*;
use std::{fs, path::Path, process::Command};

pub(super) fn selected() -> Result<(File, [Ident; 3], ProviderPlans)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let directory = crate::tests::private_state_directory();
    let mut server = Server::open_with_store(directory.path(), crate::StateStore::Memory)?;
    for name in ["builtin", "syscalls"] {
        server.call("import_package", json!({"path":root.join(name)}))?;
    }
    let (_, program) = server.active_unified("syscalls")?.unwrap();
    let mut package = server.validate(program)?;
    let output = server.native_output(program, &mut package, native::LINUX_X86_64)?;
    let names = interfaces()?.map(|role| syn::parse_str(output.exports[&role].as_str().unwrap()).unwrap());
    let mut selected = json!({});
    for role in interfaces()? {
        let id = program.tables["functions"].keys()
            .find(|id| native::source_symbol(id).to_string() == output.exports[&role]).unwrap();
        selected[&role] = json!({"implementation": id});
    }
    Ok((syn::parse_file(&output.source).map_err(validation)?, names, providers(&package, &selected)?))
}

#[test]
fn projected_frames_allow_new_bindings_but_preserve_loan_places() -> Result<()> {
    let plan = application_abi::project(
        "pipe2", "(region: MutPtr<I32>, options: I32) -> I64",
        "{ builtin::syscall(293, region, options) }",
    ).unwrap();
    let item = wrapper(&plan)?;
    let source = item.to_token_stream().to_string();
    for (path, value) in [
        ("/source", json!("{ other::syscall(293, region, options) }")),
        ("/role", json!("poll")),
        ("/words/1/2", json!("zero_extend_u32")),
        ("/proposed_effects", json!([])),
        ("/registers/1", json!("rsi")),
    ] {
        let mut changed = plan.clone();
        *changed.pointer_mut(path).unwrap() = value;
        assert!(wrapper(&changed).is_err(), "{path}");
        assert!(check_wrapper_item(&changed, &item).is_err(), "{path}");
    }
    for (before, after) in [
        ("region", "other"), ("i32 ; 2", "i32 ; 1"), ("unsafe fn", "pub unsafe fn"),
        ("from_mut", "from_ref"), ("options as isize", "options as usize"),
    ] {
        let changed = source.replace(before, after);
        assert_ne!(changed, source);
        assert!(check_wrapper_item(&plan, &syn::parse_str(&changed).unwrap()).is_err());
    }
    Ok(())
}

#[test]
fn emitted_operands_and_runtime_have_no_substitutions() -> Result<()> {
    let (file, names, providers) = selected()?;
    let Comparison { facts, .. } = comparison(&file, names.clone(), &providers)?;
    for plan in facts["wrappers"].as_array().unwrap() {
        assert!(plan.get("source").is_none() && plan.get("signature").is_none());
    }
    assert!(application_abi::comparison_plan("socket").is_none());
    let text = file.into_token_stream().to_string();
    for (old, new) in [
        ("inlateout", "inout"),
        ("rdi", "rsi"),
        ("rcx", "r12"),
        ("r11", "r13"),
        ("nostack", "nostack , nomem"),
        ("nostack", "nostack , readonly"),
        ("raw_syscall (number , words)", "raw_syscall (219 , words)"),
        ("arg0 , arg1 , arg2", "arg1 , arg0 , arg2"),
    ] {
        let changed = text.replace(old, new);
        assert_ne!(changed, text, "{old}");
        assert!(trap(&syn::parse_file(&changed).unwrap()).is_err(), "{new}");
    }
    for (idx, number, old, new) in [
        (0, 293, "293u16", "219u16"),
        (0, 293, "flags as isize", "flags as u32"),
        (0, 293, "from_mut (fildes)", "from_mut (& mut fildes [0])"),
        (1, 7, "nfds as usize", "nfds as i32 as isize as usize"),
        (1, 7, "timeout_msecs as isize", "timeout_msecs as u32"),
        (1, 7, "0usize", "1usize"),
    ] {
        let body = facts["wrapper_items"][idx].as_str().unwrap();
        let altered = body.replace(old, new);
        assert_ne!(altered, body);
        let plan = &facts["wrappers"][idx];
        assert_eq!(plan["words"][0], number);
        assert!(check_wrapper_item(plan, &syn::parse_str(&altered).unwrap()).is_err());
    }
    let mut swapped = names;
    swapped.swap(0, 1);
    assert!(comparison(&syn::parse_file(&text).unwrap(), swapped, &providers).is_err());
    Ok(())
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn private_lowering_compiles_and_mock_exercises_paths() -> Result<()> {
    let (file, names, providers) = selected()?;
    let Comparison { facts, unit: source, syscalls, dispatch, missing } =
        comparison(&file, names, &providers)?;
    assert_eq!(missing, ["pipe2", "poll"]);
    assert_eq!(syscalls, std::collections::BTreeSet::from([0, 1, 3, 7, 293]));
    assert_eq!(dispatch["pipe2"]["number"], 293);
    assert_eq!(dispatch["pipe2"]["flags"], 524288);
    assert_eq!(dispatch["poll"]["number"], 7);
    assert_eq!(dispatch["poll"]["nfds"], 1);
    assert_eq!(dispatch["poll"]["events"], 1);
    assert_eq!(dispatch["poll"]["revents_in"], 0);
    assert_eq!(dispatch["poll"]["timeouts_ms"], json!([10, 1000]));
    eprintln!("private comparison {}", facts["comparison_hash"]);
    let directory = crate::tests::private_state_directory();
    let path = directory.path();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    // No machine code with the real trap is executed.
    let probe =
        format!("{source}\n#[no_mangle] pub unsafe fn witness()->i32{{unsafe{{owners::run()}}}}");
    fs::write(path.join("probe.rs"), probe)?;
    let status = Command::new(&rustc)
        .current_dir(path)
        .args([
            "--edition=2021",
            "--crate-type=lib",
            "-O",
            "-Cpanic=abort",
            "--emit=llvm-ir",
            "probe.rs",
        ])
        .status()?;
    assert!(status.success());
    let ir = fs::read_to_string(path.join("probe.ll"))?;
    check_ir(&ir);
    let mut isolated = syn::parse_file(&source).unwrap();
    isolated.attrs.clear();
    isolated.items.retain(|item| {
        !matches!(item,Item::Fn(f) if f.sig.ident=="raw_syscall") && !matches!(item, Item::Use(_))
    });
    let isolated = isolated.into_token_stream().to_string();
    assert!(!isolated.contains("asm !"));
    fs::write(
        path.join("mock.rs"),
        format!("{isolated}\n{}", include_str!("mock.rs.txt")),
    )?;
    for opt in ["0", "3"] {
        assert!(Command::new(&rustc)
            .current_dir(path)
            .args([
                "--edition=2021",
                "-C",
                &format!("opt-level={opt}"),
                "mock.rs"
            ])
            .status()?
            .success());
        assert!(Command::new(path.join("mock"))
            .current_dir(path)
            .status()?
            .success());
    }
    Ok(())
}

// Inspect all assembly in this isolated optimized translation unit. Require
// static numbers even if helper functions survive optimization. A dynamic
// RAX argument or an additional trap prevents the closed-set conclusion.
fn check_ir(ir: &str) {
    let mut numbers = std::collections::BTreeSet::<u16>::new();
    for line in ir.lines().filter(|s| s.contains(" asm ")) {
        eprintln!("{line}");
        assert!(
            line.contains("asm sideeffect")
                && line.contains(
                    "\"syscall\", \"={ax},={cx},={r11},{ax},{di},{si},{dx},{r10},{r8},{r9},"
                )
        );
        let (_, args) = line.split_once("~{memory}\"(i64 ").unwrap();
        let (n, _) = args.split_once(',').unwrap();
        numbers.insert(n.parse().unwrap());
    }
    assert_eq!(numbers, std::collections::BTreeSet::from([0, 1, 3, 7, 293]));
}
