//! ADR-062 private storage for the selected application. No user expression
//! or operation is evaluated at startup. Static identities include the owner.
use crate::{validation, Result};
use llmlang_spg::structure_layout::StaticPart;
use proc_macro2::TokenStream;
use quote::{format_ident, quote, ToTokens};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default)]
pub(super) struct Plan(
    pub Vec<(String, Vec<StaticPart>)>,
    pub BTreeMap<String, llmlang_spg::structure_layout::ExactLayout>,
);

impl Plan {
    pub(super) fn definitions(&self, executable: bool) -> Result<String> {
        if self.0.is_empty() {
            return Ok(String::new());
        }
        let mut definitions = TokenStream::new();
        let mut stores = TokenStream::new();
        let mut records = BTreeSet::new();
        let mut slots = BTreeSet::new();
        for (hash, parts) in &self.0 {
            if !slots.insert(hash) {
                return Err(validation("duplicate static identity"));
            }
            let slot = format_ident!("llmlang_slot_{hash}");
            let mut stack = Vec::<(TokenStream, TokenStream)>::new();
            for part in parts {
                match part {
                    StaticPart::Scalar { kind, literal } => {
                        let ty = format_ident!("{}", kind.to_ascii_lowercase());
                        let value: syn::Expr = syn::parse_str(literal).map_err(validation)?;
                        stack.push((quote!(#ty), quote!(#value)));
                    }
                    StaticPart::Record {
                        declaration,
                        members,
                    } => {
                        let ty = format_ident!("LlmlangStatic_{declaration}");
                        let base = stack
                            .len()
                            .checked_sub(*members)
                            .ok_or_else(|| validation("incomplete static record"))?;
                        let (types, values): (Vec<_>, Vec<_>) = stack.drain(base..).unzip();
                        if records.insert(declaration) {
                            definitions.extend(quote!(#[repr(C)] struct #ty(#(#types),*);));
                            if !self.1.is_empty() {
                                let layout = self
                                    .1
                                    .get(declaration)
                                    .ok_or_else(|| validation("missing checked static layout"))?;
                                let geometry = layout.geometry();
                                if layout.declaration_hash() != declaration
                                    || geometry.field_offsets.len() != types.len()
                                {
                                    return Err(validation(
                                        "static declaration and selected layout disagree",
                                    ));
                                }
                                let size = geometry.size;
                                let alignment = geometry.alignment;
                                let offsets = &geometry.field_offsets;
                                let indices = (0..types.len()).map(syn::Index::from);
                                definitions.extend(quote!(const _: () = {
                                    assert!(core::mem::size_of::<#ty>() as u64 == #size);
                                    assert!(core::mem::align_of::<#ty>() as u64 == #alignment);
                                    #(assert!(core::mem::offset_of!(#ty, #indices) as u64 == #offsets);)*
                                };));
                            }
                        }
                        stack.push((quote!(#ty), quote!(#ty(#(#values),*))));
                    }
                }
            }
            let [(ty, value)] = stack.as_slice() else {
                return Err(validation("invalid static image"));
            };
            if executable {
                definitions.extend(quote!(
                    static mut #slot: core::mem::MaybeUninit<#ty> = core::mem::MaybeUninit::uninit();
                ));
                // Keep a single observable store even for a slot whose first
                // reader is outside the optimizer's current compilation unit.
                stores.extend(quote!(unsafe {
                    core::ptr::write_volatile(core::ptr::addr_of_mut!(#slot),core::mem::MaybeUninit::new(#value));
                }));
            } else {
                definitions.extend(quote!(#[used] static mut #slot: #ty = #value;));
            }
        }
        if executable {
            definitions.extend(quote!(fn llmlang_initialize_statics(){ #stores }));
        }
        Ok(definitions.to_string())
    }

    pub(super) fn startup(&self, source: &str, entry: &str) -> Result<String> {
        if self.0.is_empty() {
            return Ok(source.to_owned());
        }
        let mut file = syn::parse_file(source).map_err(validation)?;
        let mut count = 0;
        for item in &mut file.items {
            if let syn::Item::Fn(function) = item {
                if function.sig.ident == entry {
                    count += 1;
                    function
                        .block
                        .stmts
                        .insert(0, syn::parse_quote!(llmlang_initialize_statics();));
                }
            }
        }
        if count != 1 {
            return Err(validation(
                "static initialization requires one native startup entry",
            ));
        }
        Ok(file.into_token_stream().to_string())
    }
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod tests {
    use super::*;
    use crate::{native, publication, RuntimeProfile, Server};
    use serde_json::json;
    use std::{fs, process::Command};

    fn publish(
        server: &mut Server,
        name: &str,
        providers: &[(&str, &str)],
        value: i8,
        app: bool,
    ) -> Result<(String, String)> {
        let workspace = server.call(
            "create_package",
            json!({"name":name,"unified":true,
            "language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION}),
        )?;
        let id = &workspace["workspace_id"];
        let mut prepare = vec![
            json!({"op":"put_contract","id":"plain","rules":[]}),
            json!({"op":"put_structure","id":"inner","name":format!("{name}.Count"),"parents":[],"copy_policy":"copyable","fields":[{"name":"n","type":"I8"},{"name":"min","type":"I64"},{"name":"max","type":"U64"}]}),
            json!({"op":"put_structure","id":"state","name":format!("{name}.State"),"parents":[],"copy_policy":"copyable",
                "fields":[{"name":"ready","type":"Bool"},{"name":"count","type":{"struct_impl_hash":{"local":"inner"}}}]}),
            json!({"op":"put_static_variable","id":"slot","name":"counter","structure":{"local":"state"},
                "canonical_initializer":format!("State {{ ready: true, count: Count {{ n: {value}, min: -9223372036854775808, max: 18446744073709551615 }} }}")}),
        ];
        for (provider, version) in providers {
            prepare.push(json!({"op":"put_import","type":"native_package","library":provider,"version":version}));
            prepare.push(json!({"op":"put_interface","id":format!("need_{provider}"),"name":format!("{provider}.value"),
                "signature":"() -> I32","public_contract":{"local":"plain"}}));
        }
        let first = server.call(
            "apply_change_set",
            json!({"workspace_id":id,"expected_revision":0,
            "idempotency_key":"statics","operations":prepare}),
        )?;
        let plain = &first["identities"]["plain"];
        let mut ops = Vec::new();
        let mut add = |method: &str, sig: &str, body: String| {
            let api = format!("api_{method}");
            ops.extend([
                json!({"op":"put_function","id":method,"signature":sig,"canonical_body":body,"provided_contract":plain}),
                json!({"op":"put_interface","id":api,"name":format!("{name}.{method}"),"signature":sig,"public_contract":plain}),
                json!({"op":"bind","interface":{"local":api},"implementation":{"local":method},"expected_implementation":null}),
            ]);
        };
        if providers.is_empty() {
            add("value", "() -> I32", "{ return 8i32; }".into());
        }
        for (i, (provider, _)) in providers.iter().enumerate() {
            add(
                if i == 0 { "value" } else { "other" },
                "() -> I32",
                format!("{{ return {provider}::value(); }}"),
            );
        }
        if app {
            add("main", "() -> ExitStatus", "{ return 17i32; }".into());
            ops.push(json!({"op":"set_entry_point","implementation":{"local":"main"},"expected_implementation":null}));
        }
        let staged = server.call(
            "apply_change_set",
            json!({"workspace_id":id,"expected_revision":first["revision"],
            "idempotency_key":"bindings","operations":ops}),
        )?;
        let snapshot = server.call(
            "commit_workspace",
            json!({"workspace_id":id,"expected_revision":staged["revision"]}),
        )?;
        Ok((
            snapshot["version_hash"].as_str().unwrap().into(),
            llmlang_spg::semantic_identity::static_revision(
                first["identities"]["slot"].as_str().unwrap(),
            )
            .unwrap()
            .1
            .content_hash,
        ))
    }

    #[test]
    fn native_static_mcp_diamond_once_before_runtime() -> Result<()> {
        let dir = crate::tests::private_state_directory();
        let mut server = Server::open(dir.path())?;
        let (base, a) = publish(&mut server, "base", &[], 1, false)?;
        let (left, b) = publish(&mut server, "left", &[("base", &base)], 2, false)?;
        let (right, c) = publish(&mut server, "right", &[("base", &base)], 3, false)?;
        let (_, d) = publish(
            &mut server,
            "application",
            &[("left", &left), ("right", &right)],
            -128,
            true,
        )?;
        let program = server.active_unified("application")?.unwrap().1;
        let target = native::LINUX_X86_64;
        let plan = publication::target_members(&server, program, target, false)?
            .static_plan_for(target)?;
        assert_eq!(plan.1.len(), 8);
        let mut stale = plan.clone();
        let first = stale.1.keys().next().unwrap().clone();
        stale.1.remove(&first);
        assert!(stale.definitions(true).is_err());
        assert_eq!(
            plan.0.iter().map(|(hash, _)| hash).collect::<Vec<_>>(),
            [&a, &b, &c, &d]
        );
        let (output, _) = server.native_output_for(
            program,
            &mut server.validate(program)?,
            target,
            false,
            RuntimeProfile::Auto,
            None,
            None,
        )?;
        let source = &output.source;
        assert_eq!(source.matches("llmlang_initialize_statics () ;").count(), 1);
        let start = source.find("llmlang_initialize_statics () ;").unwrap();
        let tail = &source[start..];
        assert!(
            tail.contains("llmlang_initialize_runtime () ;")
                || tail.contains("std :: process :: exit (llmlang_main")
        );
        let free = plan.startup(include_str!("native_start.rs"), "llmlang_entry")?;
        assert!(free.contains("{ llmlang_initialize_statics () ; llmlang_initialize_runtime () ;"));
        let hosted = plan.startup("fn main(){ std::process::exit(llmlang_main()); }", "main")?;
        assert!(hosted.contains("{ llmlang_initialize_statics () ; std :: process :: exit"));
        let built = server.call(
            "build_package",
            json!({"package_name":"application","target":"linux-x86_64"}),
        )?;
        assert_eq!(
            Command::new(built["artifact"].as_str().unwrap())
                .status()?
                .code(),
            Some(17)
        );

        // The language has no static read expression yet. Probe each slot in
        // a separate executable at the first instruction of the runtime hook.
        let mut checks = String::new();
        for (hash, value) in [(&a, 1), (&b, 2), (&c, 3), (&d, -128)] {
            checks.push_str(&format!("unsafe {{let s=(&*core::ptr::addr_of!(llmlang_slot_{hash})).assume_init_ref(); assert!(s.0); assert_eq!(s.1.0,{value}); assert_eq!(s.1.1,i64::MIN); assert_eq!(s.1.2,u64::MAX);}}"));
        }
        let src = plan.definitions(true)?
            + &plan.startup("fn main(){ hook(); }", "main")?
            + &format!("fn hook(){{ {checks} }}");
        let path = dir.path().join("probe.rs");
        fs::write(&path, src)?;
        let exe = dir.path().join("probe");
        for level in ["opt-level=0", "opt-level=3"] {
            let build = Command::new("rustc")
                .args(["--edition=2021", "-C", level])
                .arg(&path)
                .arg("-o")
                .arg(&exe)
                .output()?;
            assert!(
                build.status.success(),
                "{}",
                String::from_utf8_lossy(&build.stderr)
            );
            assert!(Command::new(&exe).status()?.success());
        }
        assert!(plan.startup("fn other(){}", "main").is_err());
        assert_eq!(
            Plan::default().startup("fn main(){}", "main")?,
            "fn main(){}"
        );
        Ok(())
    }

    /// The current native interface offers hosted C exports. The explicit
    /// host test symbol is a fixture, not an adopted ADR-032 machine profile.
    #[test]
    fn native_static_host_entry_image() -> Result<()> {
        let dir = crate::tests::private_state_directory();
        let mut server = Server::open(dir.path())?;
        let (_, hash) = publish(&mut server, "embedded", &[], 41, false)?;
        let reopened = server.call("open_workspace", json!({"package_name":"embedded"}))?;
        let api = server.active_unified("embedded")?.unwrap().1.tables["interfaces"]
            .keys()
            .next()
            .unwrap()
            .to_owned();
        let id = &reopened["workspace_id"];
        let staged=server.call("apply_change_set",json!({"workspace_id":id,"expected_revision":0,"idempotency_key":"export",
            "operations":[{"op":"put_export","interface":api,"declaration":{"abi":"linux-x86_64-sysv","symbol":"llmlang_c_entry"}}]}))?;
        server.call(
            "commit_workspace",
            json!({"workspace_id":id,"expected_revision":staged["revision"]}),
        )?;
        let program = server.active_unified("embedded")?.unwrap().1;
        let target = native::LINUX_X86_64;
        let storage = publication::target_members(&server, program, target, true)?
            .static_plan_for(target)?
            .definitions(false)?;
        let (output, _) = server.native_output_for(
            program,
            &mut server.validate(program)?,
            target,
            true,
            RuntimeProfile::Auto,
            None,
            None,
        )?;
        assert!(output.source.contains(&storage) && storage.contains(&hash));
        assert!(!output.source.contains("llmlang_initialize_statics"));
        let artifact = server.call(
            "build_package",
            json!({"package_name":"embedded","target":"linux-x86_64","artifact_kind":"c_shared"}),
        )?;
        // Use the exact same storage definitions to exercise the first read
        // before any LLMLang startup code, then mutate and read again.
        let path = dir.path().join("probe.rs");
        fs::write(
            &path,
            format!(
                r#"{storage}
            #[no_mangle] pub extern "C" fn _entry() -> i32 {{
                unsafe {{
                    let slot=core::ptr::addr_of_mut!(llmlang_slot_{hash});
                    if !(*slot).0 {{return -1;}}
                    let n=(*slot).1.0;
                    (*slot).1.0=n+1;
                    n as i32
                }}
            }}"#
            ),
        )?;
        let lib = dir.path().join("probe.so");
        let compile = Command::new("rustc")
            .args(["--edition=2021", "--crate-type=cdylib", "-O"])
            .arg(path)
            .arg("-o")
            .arg(&lib)
            .output()?;
        assert!(
            compile.status.success(),
            "{}",
            String::from_utf8_lossy(&compile.stderr)
        );
        let run = Command::new("python3")
            .args([
                "-c",
                r#"
from ctypes import CDLL
from sys import argv
entry = CDLL(argv[1])._entry
assert (entry(), entry()) == (41, 42)
assert CDLL(argv[2]).llmlang_c_entry() == 8
"#,
            ])
            .arg(lib)
            .arg(artifact["artifact"].as_str().unwrap())
            .output()?;
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        Ok(())
    }
}
