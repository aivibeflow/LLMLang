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
        if !executable && self.1.is_empty() {
            return Err(validation("direct image requires checked static layouts"));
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
    use serde_json::{json, Value};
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
            json!({"op":"put_structure","id":"inner","name":format!("{name}.Count"),"parents":[],"copy_policy":"copyable",
                "fields":[{"name":"n","type":"I8"},{"name":"min","type":"I64"},{"name":"max","type":"U64"}]}),
            json!({"op":"put_structure","id":"state","name":format!("{name}.State"),"parents":[],"copy_policy":"copyable",
                "fields":[{"name":"ready","type":"Bool"},{"name":"count","type":{"struct_impl_hash":{"local":"inner"}}}]}),
        ];
        use crate::changes::initializer_fixture as init;
        for (key, record, fields) in [
            ("inner", "Count", json!([])),
            ("state", "State", json!([{"name":"count","options":[{"layout_hash":{"local":"inner_layout"}}]}])),
        ] {
            prepare.extend([
                json!({"op":"put_structure_layout","id":format!("{key}_layout"),"structure":{"local":key},
                    "target_abi_profile":{"abi":"linux-x86_64-sysv","version":1},"fields":fields}),
                json!({"op":"put_structure_type","id":format!("{key}_type"),"layout":{"local":format!("{key}_layout")}}),
                json!({"op":"bind_structure","name":format!("{name}.{record}"),"structure":{"local":key},
                    "expected_structure":null,"arch":"x86_64","os":"linux"}),
            ]);
        }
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
        let pin = first["identities"]["state"].as_str().unwrap();
        let contract = plain.as_str().unwrap();
        let inner = first["identities"]["inner"].as_str().unwrap();
        let mut make = init::constructor(pin, "", contract);
        make["canonical_body"] = json!(format!(
            "{{ Record_{pin} {{ ready: true, count: Record_{inner} {{ n: {value}i8, min: -9223372036854775808i64, max: 18446744073709551615u64 }} }} }}"
        ));
        let function = server.call("apply_change_set", json!({"workspace_id":id,"expected_revision":first["revision"],
            "idempotency_key":"initializer","operations":[make]}))?;
        let mut ops = vec![init::slot(pin,function["identities"]["init"].as_str().unwrap(),contract)];

        let mut add = |method: &str, sig: &str, body: String| {
            let api = format!("api_{method}");
            ops.extend([
                json!({"op":"put_function","id":method,"arch":"x86_64","os":"linux","signature":sig,"canonical_body":body,"provided_contract":plain}),
                json!({"op":"put_interface","id":api,"name":format!("{name}.{method}"),"signature":sig,"public_contract":plain}),
                json!({"op":"bind","interface":{"local":api},"implementation":{"local":method},"expected_implementation":null,"arch":"x86_64","os":"linux"}),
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
            json!({"workspace_id":id,"expected_revision":function["revision"],
            "idempotency_key":"bindings","operations":ops}),
        )?;
        let snapshot = server.call(
            "commit_workspace",
            json!({"workspace_id":id,"expected_revision":staged["revision"]}),
        )?;
        Ok((
            snapshot["version_hash"].as_str().unwrap().into(),
            llmlang_spg::semantic_identity::static_revision(staged["identities"]["slot"].as_str().unwrap()).unwrap().1.content_hash,
        ))
    }

    #[test]
    fn native_static_closed_arithmetic_matches_checked_projection() -> Result<()> {
        probe_closed_constructor(Probe::Arithmetic)
    }

    #[test]
    fn native_static_checked_helper_matches_checked_projection() -> Result<()> {
        probe_closed_constructor(Probe::Leaf)
    }

    #[test]
    fn native_static_helper_chain_matches_checked_projection() -> Result<()> {
        probe_closed_constructor(Probe::Chain)
    }

    #[test]
    fn native_static_signed_image_matches_checked_projection() -> Result<()> {
        probe_closed_constructor(Probe::Signed)
    }

    enum Probe { Arithmetic, Leaf, Chain, Signed }

    fn probe_closed_constructor(probe: Probe) -> Result<()> {
        use crate::changes::initializer_fixture as init;
        let with_helper = matches!(probe, Probe::Leaf | Probe::Chain);
        let (members, predicate, check) = match probe {
            Probe::Chain => (
                json!([{"name":"n","type":"U8"},{"name":"other","type":"I8"}]),
                "record_result(n = 42, other = -1)",
                "assert_eq!((s.0, s.1), (42u8, -1i8));",
            ),
            Probe::Signed => (
                json!([{"name":"n","type":"I8"}]), "record_result(n = -42)", "assert_eq!(s.0, -42i8);",
            ),
            _ => (
                json!([{"name":"n","type":"U8"}]), "record_result(n = 42)", "assert_eq!(s.0, 42u8);",
            ),
        };
        let dir = crate::tests::private_state_directory();
        let source = {
            let mut server = Server::open_with_store(dir.path(), crate::StateStore::Memory)?;
            let workspace = server.call("create_package", json!({
                "name":"arithmetic", "unified":true,
                "language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            }))?;
            let mut stage = |key: &str, revision: Value, operations: Value| {
                server.call("apply_change_set", json!({"workspace_id":workspace["workspace_id"],
                    "expected_revision":revision,"idempotency_key":key,"operations":operations}))
            };
            let mut ops = init::declarations();
            ops.extend([
                json!({"op":"put_structure","id":"state","name":"arithmetic.State","parents":[],
                    "copy_policy":"copyable","fields":members}),
                json!({"op":"put_contract","id":"claim","rules":[{"kind":"ensures",
                    "predicate":predicate}]}),
                json!({"op":"put_function","id":"main","signature":"() -> ExitStatus",
                    "arch":"x86_64","os":"linux","provided_contract":{"local":"empty"},
                    "canonical_body":"{ return 9i32; }"}),
                json!({"op":"put_interface","id":"entry","name":"arithmetic.main",
                    "signature":"() -> ExitStatus","public_contract":{"local":"empty"}}),
                json!({"op":"bind","interface":{"local":"entry"},"implementation":{"local":"main"},
                    "arch":"x86_64","os":"linux","expected_implementation":null}),
                json!({"op":"set_entry_point","implementation":{"local":"main"},"expected_implementation":null}),
            ]);
            if with_helper {
                ops.extend([
                    json!({"op":"put_contract","id":"requires","rules":[
                        {"kind":"requires","predicate":"x <= 41"},
                        {"kind":"ensures","predicate":"result == x + 1"}]}),
                    json!({"op":"put_function","id":"helper","signature":"(x: U8) -> U8",
                        "provided_contract":{"local":"requires"},
                        "canonical_body":"{ return x + 1u8; }"}),
                ]);
            }
            let types = stage("types", json!(0), json!(ops))?;
            let pin = types["identities"]["state"].as_str().unwrap();
            let claim = types["identities"]["claim"].as_str().unwrap();
            let mut revision = types["revision"].clone();
            let fields = if matches!(probe, Probe::Signed) {
                "n: (-6i8 * 8i8) + 6i8".into()
            } else if matches!(probe, Probe::Chain) {
                let helper = &types["identities"]["helper"];
                let required = &types["identities"]["requires"];
                let inner = format!("call({helper}, {required}, seed + seed)");
                let wrapper = format!("{{ return call({helper}, {required}, {inner}); }}");
                let chain = stage("wrapper", revision, json!([
                    {"op":"put_contract","id":"twice","rules":[
                        {"kind":"requires","predicate":"seed <= 20"},
                        {"kind":"ensures","predicate":"result == 2 * (seed + 1)"}]},
                    {"op":"put_function","id":"wrapper","signature":"(seed: U8) -> U8",
                        "provided_contract":{"local":"twice"},"canonical_body":wrapper}
                ]))?;
                revision = chain["revision"].clone();
                // The signed sibling selects the typed proof. The unsigned
                // intermediate fits U16 but would overflow the result's U8.
                let call = format!("call({}, {}, 5u8 * 4u8)", chain["identities"]["wrapper"], chain["identities"]["twice"]);
                format!("n: ((({call} as U16) * 16u16) / 16u16) as U8, other: -4i8 + 3i8")
            } else if with_helper {
                let helper = &types["identities"]["helper"];
                let required = &types["identities"]["requires"];
                format!("n: call({helper}, {required}, call({helper}, {required}, 5u8 * 8u8))")
            } else {
                "n: (6u8 * 8u8) - 6u8".into()
            };
            let body = stage("body", revision,
                json!([init::constructor(pin, &fields, claim)]))?;
            let selected = stage("slot", body["revision"].clone(),
                json!([init::slot(pin, body["identities"]["init"].as_str().unwrap(), claim)]))?;
            server.call("commit_workspace", json!({"workspace_id":workspace["workspace_id"],
                "expected_revision":selected["revision"]}))?;
            let program = server.active_unified("arithmetic")?.unwrap().1;
            let plan = publication::target_members(&server, program, native::LINUX_X86_64, false)?.static_plan_for(native::LINUX_X86_64)?;
            assert_eq!(plan.0.len(), 1);
            let symbol = format!("llmlang_slot_{}", plan.0[0].0);
            let startup = plan.definitions(true)? + &plan.startup("fn main(){ hook(); }", "main")?;
            if matches!(probe, Probe::Signed) {
                let mut missing = plan.clone();
                missing.1.clear();
                assert!(missing.definitions(false).is_err());
                let image = plan.definitions(false)?;
                assert!(!image.contains("llmlang_initialize_statics"));
                format!("{image} fn main(){{unsafe {{let s=&*core::ptr::addr_of!({symbol}); {check}}}}}")
            } else {
                startup + &format!("fn hook(){{unsafe {{let s=(&*core::ptr::addr_of!({symbol})).assume_init_ref(); {check}}}}}")
            }
        };
        let path = dir.path().join("arithmetic.rs");
        let exe = dir.path().join("probe");
        fs::write(&path, source)?;
        for level in ["opt-level=0", "opt-level=3"] {
            let build = Command::new("rustc").args(["--edition=2021", "-C", level])
                .arg(&path).arg("-o").arg(&exe).output()?;
            assert!(build.status.success(), "{}", String::from_utf8_lossy(&build.stderr));
            assert!(Command::new(&exe).status()?.success());
        }
        Ok(())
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
