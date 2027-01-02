//! Inspect the complete Rust unit returned by native::lower. The provider
//! emitters also check their own wrappers before the unit leaves lower().
use super::*;
use crate::{
    hash,
    startup_frame::{
        ordinary_output::check_drop,
        reserved_output::{linked_item, linked_scope},
    },
};
use llmlang_spg::canonical_ast::file_open_active as open;
use quote::{format_ident, ToTokens};
use syn::{
    visit_mut::{self, VisitMut},
    File, Item, ItemFn,
};

fn tokens(n: &impl ToTokens) -> String {
    n.to_token_stream().to_string()
}

fn application(
    file: &File,
    buffer: scoped_read::Storage,
    path: &[u8],
    helper: &str,
    acquire: &str,
    reader: &str,
    wrapper: &str,
    inputs: &open::Inputs,
    types: &scoped_read::Types,
) -> Result<Value> {
    let main = linked_item(file, &format_ident!("main"))?;
    let entry = linked_item(file, &format_ident!("llmlang_main"))?;
    let name = native::source_symbol(helper);
    let body = linked_item(file, &name)?;
    let literal = syn::LitByteStr::new(path, proc_macro2::Span::call_site());
    let expected: ItemFn = parse_quote!(fn llmlang_main()->ExitStatus{
        match #name(#literal).unwrap(){Ok(())=>0,Err(_)=>1}
    });
    if tokens(main) != wrapper || tokens(entry) != tokens(&expected) {
        return Err(validation("changed hosted wrapper or owned match"));
    }
    let transfer = native_record::symbol(&types.transfer);
    let sig: syn::Signature = parse_quote!(fn #name(path:&[u8])->core::result::Result<core::result::Result<(),#transfer>,LlmlangError>);
    if tokens(&body.sig) != tokens(&sig) || !matches!(body.vis, syn::Visibility::Inherited) {
        return Err(validation("wrong scoped Rust ABI"));
    }
    // Independently check every emitted statement, including the two
    // outer checked-error exits and absence of an early move/drop.
    let make = native::source_symbol(acquire);
    let read = native::source_symbol(reader);
    let options = native_record::symbol(&inputs.options);
    let access = native_constant::symbol(&inputs.access);
    let creation = native_constant::symbol(&inputs.creation);
    let outcome = native_constant::symbol(&types.outcome);
    let error = native_constant::symbol(&inputs.error);
    let byte = syn::LitInt::new(&format!("{}u8", buffer.byte), proc_macro2::Span::call_site());
    let count = proc_macro2::Literal::u64_unsuffixed(buffer.extent);
    let expected: Block = parse_quote!({
        let options=#options{access:#access::ReadOnly,creation:#creation::OpenExisting,truncate:false,append:false};
        let mut input=match #make(path,options)?{
            Ok(opened)=>opened,
            Err(cause)=>return Ok(Err(#transfer{cause,transferred:0u64}))
        };
        let mut storage=[#byte;#count];
        let dst=&mut storage[..];
        let file=&mut input;
        let mut transferred=0u64;
        let length=dst.len() as u64;
        while transferred<length{
            match #read(file,&mut dst[transferred as usize..])?{
                Ok(#outcome::Bytes(count))=>transferred+=count,
                Ok(#outcome::Eof|#outcome::EmptyRequest)=>return Ok(Err(#transfer{cause:#error::UnexpectedEof,transferred})),
                Err(#error::Interrupted)=>continue,
                Err(cause)=>return Ok(Err(#transfer{cause,transferred})),
            }
        }
        Ok(Ok(()))
    });
    if tokens(&body.block) != tokens(&expected) {
        return Err(validation(
            "wrong emitted acquisition, suffix, retry or exit",
        ));
    }
    Ok(json!({"main":tokens(main),"entry":tokens(entry),"helper":tokens(body)}))
}

fn disposal(file: &File, cleanup: &str, pin: &str, field: &str) -> Result<Value> {
    check_drop(file, cleanup, pin)?;
    let record = native_record::symbol(pin);
    let owner = linked_scope(file, &record)?;
    let module = format_ident!("llmlang_resource_{}", pin);
    let mut methods = owner
        .iter()
        .filter_map(|item| match item {
            Item::Mod(m) if m.ident == module => m.content.as_ref(),
            _ => None,
        })
        .flat_map(|(_, items)| items)
        .filter_map(|item| match item {
            Item::Impl(i) if i.trait_.is_none() && tokens(&i.self_ty) == record.to_string() => {
                Some(&i.items)
            }
            _ => None,
        })
        .flatten()
        .filter_map(|item| match item {
            syn::ImplItem::Fn(f) if f.sig.ident == "__llmlang_resource_release_checked" => Some(f),
            _ => None,
        });
    let method = methods
        .next()
        .ok_or_else(|| validation("missing emitted release"))?;
    if methods.next().is_some()
        || tokens(method)
            != tokens(&native_record::checked_resource_release_method(
                &native_record::field_ident(field)?,
            ))
    {
        return Err(validation("wrong emitted fd consumption"));
    }
    Ok(
        json!({"drop":cleanup,"release":tokens(method),"dispose":tokens(linked_item(file,&native::source_symbol(cleanup))?)}),
    )
}

#[derive(Default)]
struct Audit {
    record: String,
    outcome: String,
    pins: BTreeSet<String>,
    runtime: BTreeSet<String>,
    opaque: bool,
    scoped_open: bool,
    typed_leaf: bool,
}
impl VisitMut for Audit {
    fn visit_expr_call_mut(&mut self, e: &mut syn::ExprCall) {
        if let syn::Expr::Path(path) = &*e.func {
            let name = tokens(path).replace(' ', "");
            if let Some(id) = name.strip_prefix("llmlang_source_") {
                self.pins.insert(id.into());
            } else if (self.typed_leaf && matches!(name.as_str(),
                "usize::try_from" | "core::option::Option::Some" | "core::result::Result::Err"))
                || (self.scoped_open && name == "core::ffi::CStr::from_bytes_with_nul")
                || [
                    "Ok",
                    "Err",
                    "Some",
                    "core::result::Result::Ok",
                    "other",
                    "std::process::abort",
                    "invoke_syscall",
                    "llmlang_allocate_values_or_abort",
                    "llmlang_allocation_capacity",
                    "llmlang_allocation_len",
                    "llmlang_allocation_push",
                    "llmlang_c_string_from_terminated",
                    "llmlang_c_string_nul_error",
                ]
                .contains(&name.as_str())
                || name == format!("Record_{}::__llmlang_resource_acquire", self.record)
                || name == format!("Constant_{}::Bytes", self.outcome)
            {
                self.runtime.insert(name);
            } else {
                self.opaque = true
            }
        } else {
            self.opaque = true
        }
        visit_mut::visit_expr_call_mut(self, e)
    }
    fn visit_expr_method_call_mut(&mut self, e: &mut syn::ExprMethodCall) {
        let name = e.method.to_string();
        if !(self.scoped_open && name == "as_bytes_with_nul")
            && !(self.typed_leaf && matches!(name.as_str(),
                "get" | "map_err" | "ok_or" | "checked_add" | "checked_sub" | "checked_mul" | "checked_div"))
            && ![
                "__llmlang_resource_get",
                "__llmlang_resource_release_checked",
                "as_mut_ptr",
                "cast",
                "as_ptr",
                "is_err",
                "iter",
                "len",
                "map",
                "position",
                "unwrap",
            ]
            .contains(&name.as_str())
        {
            self.opaque = true
        }
        self.runtime.insert(format!(".{name}"));
        visit_mut::visit_expr_method_call_mut(self, e)
    }
    fn visit_macro_mut(&mut self, m: &mut syn::Macro) {
        if m.path.is_ident("assert")
            && m.tokens.to_string() == quote::quote!(count <= buf.len() as u64).to_string()
        {
            self.runtime.insert("assert_extent".into());
        } else {
            self.opaque = true
        }
    }
}

// Identify the real hosted prelude and reject additional startup
// participants. Presence of these exact bytes cannot establish the
// effects of Rust std, the loader, allocation or termination handlers.
fn runtime(source: &str, wrapper: &str) -> Result<Value> {
    let mut remaining = source;
    let mut units = BTreeMap::new();
    for (name, unit) in [
        ("native", include_str!("../../native_runtime.rs")),
        ("simd", include_str!("../../native_simd.rs")),
        ("atomic", include_str!("../../native_atomic_runtime.rs")),
        ("small_float", include_str!("../../native_small_float.rs")),
        ("f80", include_str!("../../native_f80.rs")),
        ("std", include_str!("../../native_runtime_std.rs")),
    ] {
        remaining = remaining
            .strip_prefix(unit)
            .ok_or_else(|| validation("unexpected scoped runtime or startup participant"))?;
        units.insert(name, hash(&unit)?);
    }
    if !remaining.starts_with(wrapper) {
        return Err(validation("unexpected scoped startup before main"));
    }
    Ok(json!({"included_units":units,"verified":false,
        "unresolved":["hosted process initialization","pre-acquisition allocation and CString conversion/destruction","panic and abort paths","std::process::exit handlers"]}))
}

// A closed typed leaf may use checked indexing and arithmetic. Authorize
// those runtime operations only on exact replay of the selected typed body.
// This is an emission check, independent of the provider proof verdict.
fn typed_leaf_matches(provider: &Package, pin: &str, block: &Block) -> bool {
    let Some(row) = provider.tables["functions"].get(pin) else { return false };
    let Ok(ast) = crate::unified_source::decode_row(provider, row) else { return false };
    let Ok(signature) = provider.function_signature(row) else { return false };
    crate::typed_native::emit_body(&ast.body, &signature.typed, None)
        .is_ok_and(|expected| tokens(&expected) == tokens(block))
}

pub(super) fn check(
    source: &str,
    provider: &Package,
    buffer: scoped_read::Storage,
    path: &[u8],
    site: &str,
    helper: &str,
    cleanup: &str,
    record: &str,
    field: &str,
    wrapper: &str,
    calls: &CallsByCaller,
    [acquire, read]: [&str; 2],
    inputs: &open::Inputs,
    types: &scoped_read::Types,
) -> Result<Value> {
    let prelude = runtime(source, wrapper)?;
    let file = syn::parse_file(source).map_err(validation)?;
    // Use the canonical acquisition and loop operands resolved by the catalog.
    // The emitted call graph has already been compared with the selected graph.
    let app = application(&file, buffer, path, helper, acquire, read, wrapper, inputs, types)?;
    let drop = disposal(&file, cleanup, record, field)?;
    let mut observed = BTreeMap::new();
    for (pin, edges) in calls {
        let name = if pin == site {
            format_ident!("llmlang_main")
        } else {
            native::source_symbol(pin)
        };
        let item = linked_item(&file, &name)?;
        let mut audit = Audit {
            record: record.into(),
            outcome: types.outcome.clone(),
            scoped_open: pin == acquire,
            typed_leaf: edges.is_empty() && typed_leaf_matches(provider, pin, &item.block),
            ..Default::default()
        };
        audit.visit_block_mut(&mut item.block.clone());
        let expected: BTreeSet<_> = edges.iter().map(|c| c.callee_impl_hash.clone()).collect();
        if audit.opaque || audit.pins != expected {
            return Err(validation(format!(
                "unmatched emitted call in {pin}: {:?} {:?}, runtime {:?}",
                audit.pins, expected, audit.runtime
            )));
        }
        observed.insert(
            pin,
            json!({"calls":audit.pins,"runtime_sites":audit.runtime,"item":hash(&tokens(item))?}),
        );
    }
    Ok(
        json!({"runtime":prelude,"source_digest":hash(&source)?,"application":app,"disposal":drop,"participants":observed}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // Only negative/control inputs. The ordinary paired replay reconstructs
    // the full unit from Git and never consumes this receipt as evidence.
    fn packet() -> Value {
        serde_json::from_str(include_str!(
            "../../../../build/server/tests/fixtures/unified/scoped_lowering.json"
        ))
        .unwrap()
    }

    #[test]
    fn scoped_lowering_changed_emitted_application() {
        let p = packet();
        let text = &p["application"];
        let helper = p["helper"].as_str().unwrap();
        let open = p["open"].as_str().unwrap();
        let read = p["read"].as_str().unwrap();
        let wrapper = text["main"].as_str().unwrap();
        let unit = ["main", "entry", "helper"]
            .map(|k| text[k].as_str().unwrap())
            .join("\n");
        let types = scoped_read::Types {
            transfer: "352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd".into(),
            outcome: "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47".into(),
            error: "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7".into(),
        };
        let inputs = open::Inputs {
            options: "2a72ee77f894887df7b026e17b95d70c14a0e456b1bff0b4c8f8a1b051832f5d".into(),
            access: "04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b".into(),
            creation: "62b29fe74322e8e1c75efe95e0a318ce30f47e23fdf1b5c3fd91433506903f5b".into(),
            error: types.error.clone(),
            path: llmlang_spg::canonical_ast::DirectCall {
                impl_hash: open.into(),
                required_contract_hash: ast::PLAIN.into(),
            },
        };
        let replay = |s: &str| {
            application(
                &syn::parse_file(s).unwrap(),
                scoped_read::Storage { byte: 0, extent: 6 },
                b"input",
                helper,
                open,
                read,
                wrapper,
                &inputs,
                &types,
            )
        };
        assert_eq!(&replay(&unit).unwrap(), text);
        for (old, new) in [
            (r#"b"input""#, r#"b"inpux""#),
            ("[0u8 ; 6]", "[0u8 ; 7]"),
            ("[0u8 ; 6]", "[255u8 ; 6]"),
            (read, open),
            (helper, read),
            ("path : & [u8]", "path : & [u32]"),
            ("transferred as usize ..", "0 .."),
            ("transferred += count", "transferred += 1"),
            ("continue", "{drop(input);continue}"),
            ("continue", "{opaque();continue}"),
            ("continue", "{transferred=0;continue}"),
            ("Err (_) => 1", "Err (_) => 0"),
            ("llmlang_main ()", "other ()"),
        ] {
            let changed = unit.replacen(old, new, 1);
            assert_ne!(changed, unit);
            assert!(replay(&changed).is_err(), "{old}");
        }
    }

    #[test]
    fn scoped_lowering_requires_consuming_drop() {
        let p = packet();
        let d = &p["disposal"];
        let cleanup = d["drop"].as_str().unwrap();
        let owner = "ab".repeat(32);
        let pin = owner.as_str();
        let record = native_record::symbol(pin);
        let module = format_ident!("llmlang_resource_{}", pin);
        let symbol = native::source_symbol(cleanup);
        let release = d["release"].as_str().unwrap();
        let dispose = d["dispose"].as_str().unwrap();
        // Isolate the emitted release and dispose from unrelated records.
        let unit=format!("mod {module} {{impl {record} {{{release}}} impl core::ops::Drop for {record} {{fn drop(&mut self){{{symbol}(self);}}}} }} {dispose}");
        let replay = |s: &str| disposal(&syn::parse_file(s).unwrap(), cleanup, pin, "fd");
        assert_eq!(&replay(&unit).unwrap(), d);
        for (old, new) in [
            ("release (acquired)", "release (0)"),
            ("self . fd", "self . other"),
            ("(self);", "(self); opaque();"),
            (cleanup, "stale"),
        ] {
            let changed = unit.replacen(old, new, 1);
            assert_ne!(unit, changed);
            assert!(replay(&changed).is_err(), "{old}");
        }
    }

    #[test]
    fn closed_leaf_runtime_calls_require_the_selected_operations() -> Result<()> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib");
        let provider = llmlang_spg::load(&root, crate::VERSIONS, Default::default()).map_err(validation)?;
        let mut checked = 0;
        for (pin, row) in &provider.tables["functions"] {
            let Ok(signature) = provider.function_signature(row) else { continue };
            if !crate::byte_search::covers(&signature.typed) {
                continue;
            }
            let Ok(body) = crate::byte_search::check_row(&provider, row, &signature.typed) else { continue };
            let block = crate::typed_native::emit_body(&body, &signature.typed, None)?;
            assert!(typed_leaf_matches(&provider, pin, &block));
            let mut audit = Audit { typed_leaf: true, ..Default::default() };
            audit.visit_block_mut(&mut block.clone());
            assert!(!audit.opaque && audit.pins.is_empty());
            // Both operators are legal in isolation. The changed arithmetic
            // has the same signature and call graph as the selected block.
            let source = tokens(&block);
            let changed = source.replacen("checked_add", "checked_sub", 1);
            assert_ne!(changed, source);
            assert!(!typed_leaf_matches(&provider, pin, &syn::parse_str(&changed).unwrap()));
            checked += 1;
        }
        assert!(checked > 0);
        Ok(())
    }

    #[test]
    fn scoped_lowering_rejects_opaque_participants() {
        for source in [
            "{callback();}",
            "{x.get(index).ok_or(error);}",
            "{usize::try_from(value);}",
            "{x.checked_add(1);}",
            "{unsafe { opaque(); }}",
            "{let _ = thread::spawn(f);}",
            "{x.clone();}",
            "{invoke!();}",
        ] {
            let mut a = Audit::default();
            a.visit_block_mut(&mut syn::parse_str::<Block>(source).unwrap());
            assert!(a.opaque, "{source}");
        }
    }
}
