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
    helper: &str,
    acquire: &str,
    reader: &str,
    wrapper: &str,
) -> Result<Value> {
    let main = linked_item(file, &format_ident!("main"))?;
    let entry = linked_item(file, &format_ident!("llmlang_main"))?;
    let name = native::source_symbol(helper);
    let body = linked_item(file, &name)?;
    let expected: ItemFn = parse_quote!(fn llmlang_main()->ExitStatus{
        match #name(b"input").unwrap(){Ok(())=>0,Err(_)=>1}
    });
    if tokens(main) != wrapper || tokens(entry) != tokens(&expected) {
        return Err(validation("changed hosted wrapper or owned match"));
    }
    let transfer = native_record::symbol(ast::TRANSFER);
    let sig: syn::Signature = parse_quote!(fn #name(path:&[u8])->core::result::Result<core::result::Result<(),#transfer>,LlmlangError>);
    if tokens(&body.sig) != tokens(&sig) || !matches!(body.vis, syn::Visibility::Inherited) {
        return Err(validation("wrong scoped Rust ABI"));
    }
    // Independently check every emitted statement, including the two
    // outer checked-error exits and absence of an early move/drop.
    let make = native::source_symbol(acquire);
    let read = native::source_symbol(reader);
    let options = native_record::symbol(open::OPTIONS);
    let access = native_constant::symbol(open::ACCESS);
    let creation = native_constant::symbol(open::CREATION);
    let outcome = native_constant::symbol(frame::READ_OUTCOME);
    let error = native_constant::symbol(open::ERROR);
    let expected: Block = parse_quote!({
        let options=#options{access:#access::ReadOnly,creation:#creation::OpenExisting,truncate:false,append:false};
        let mut input=match #make(path,options)?{
            Ok(opened)=>opened,
            Err(cause)=>return Ok(Err(#transfer{cause,transferred:0u64}))
        };
        let mut storage=[0u8;6];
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

fn disposal(file: &File, cleanup: &str) -> Result<Value> {
    check_drop(file, cleanup)?;
    let record = native_record::symbol(open::FILE);
    let owner = linked_scope(file, &record)?;
    let module = format_ident!("llmlang_resource_{}", open::FILE);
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
                &format_ident!("fd"),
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
    pins: BTreeSet<String>,
    runtime: BTreeSet<String>,
    opaque: bool,
    scoped_open: bool,
}
impl VisitMut for Audit {
    fn visit_expr_call_mut(&mut self, e: &mut syn::ExprCall) {
        if let syn::Expr::Path(path) = &*e.func {
            let name = tokens(path).replace(' ', "");
            if let Some(id) = name.strip_prefix("llmlang_source_") {
                self.pins.insert(id.into());
            } else if (self.scoped_open && name == "core::ffi::CStr::from_bytes_with_nul")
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
                || name == format!("Record_{}::__llmlang_resource_acquire", open::FILE)
                || name == format!("Constant_{}::Bytes", frame::READ_OUTCOME)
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

pub(super) fn check(
    source: &str,
    site: &str,
    helper: &str,
    cleanup: &str,
    wrapper: &str,
    calls: &CallsByCaller,
) -> Result<Value> {
    let prelude = runtime(source, wrapper)?;
    let file = syn::parse_file(source).map_err(validation)?;
    let role = |name: &str| {
        calls
            .get(helper)
            .and_then(|edges| {
                edges.iter().find(|edge| {
                    edge.binding
                        .as_ref()
                        .is_some_and(|b| b.interface.name == name)
                })
            })
            .map(|edge| edge.callee_impl_hash.as_str())
            .ok_or_else(|| validation("missing scoped role"))
    };
    let app = application(
        &file,
        helper,
        role("stdlib.io.open")?,
        role("stdlib.io.read")?,
        wrapper,
    )?;
    let drop = disposal(&file, cleanup)?;
    let mut observed = BTreeMap::new();
    for (pin, edges) in calls {
        let name = if pin == site {
            format_ident!("llmlang_main")
        } else {
            native::source_symbol(pin)
        };
        let item = linked_item(&file, &name)?;
        let mut audit = Audit {
            scoped_open: pin == role("stdlib.io.open")?,
            ..Default::default()
        };
        audit.visit_block_mut(&mut item.block.clone());
        let expected: BTreeSet<_> = edges.iter().map(|c| c.callee_impl_hash.clone()).collect();
        if audit.opaque || audit.pins != expected {
            return Err(validation(format!(
                "unmatched emitted call in {pin}: {:?} {:?}",
                audit.pins, expected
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
        serde_json::from_str::<Value>(include_str!(
            "../../../../reports/implementation-074-scoped-lowering.json"
        ))
        .unwrap()["proposal"]
            .clone()
    }

    #[test]
    fn scoped_lowering_changed_emitted_application() {
        let p = packet();
        let text = &p["startup"]["lowering"]["source"]["application"];
        let helper = p["direct_call"][1].as_str().unwrap();
        let role = |name: &str| {
            p["links"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r[0] == helper && r[1] == name)
                .unwrap()[2]
                .as_str()
                .unwrap()
        };
        let open = role("stdlib.io.open");
        let read = role("stdlib.io.read");
        let wrapper = text["main"].as_str().unwrap();
        let unit = ["main", "entry", "helper"]
            .map(|k| text[k].as_str().unwrap())
            .join("\n");
        let replay =
            |s: &str| application(&syn::parse_file(s).unwrap(), helper, open, read, wrapper);
        assert_eq!(&replay(&unit).unwrap(), text);
        for (old, new) in [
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
        let d = &p["startup"]["lowering"]["source"]["disposal"];
        let pin = d["drop"].as_str().unwrap();
        let record = native_record::symbol(open::FILE);
        let module = format_ident!("llmlang_resource_{}", open::FILE);
        let symbol = native::source_symbol(pin);
        let release = d["release"].as_str().unwrap();
        let dispose = d["dispose"].as_str().unwrap();
        // Isolate the emitted release and dispose from unrelated records.
        let unit=format!("mod {module} {{impl {record} {{{release}}} impl core::ops::Drop for {record} {{fn drop(&mut self){{{symbol}(self);}}}} }} {dispose}");
        let replay = |s: &str| disposal(&syn::parse_file(s).unwrap(), pin);
        assert_eq!(&replay(&unit).unwrap(), d);
        for (old, new) in [
            ("release (acquired)", "release (0)"),
            ("self . fd", "self . other"),
            ("(self);", "(self); opaque();"),
            (pin, "stale"),
        ] {
            let changed = unit.replacen(old, new, 1);
            assert_ne!(unit, changed);
            assert!(replay(&changed).is_err(), "{old}");
        }
    }

    #[test]
    fn scoped_lowering_rejects_opaque_participants() {
        for source in [
            "{callback();}",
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
