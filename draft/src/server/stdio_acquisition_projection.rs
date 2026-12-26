//! Compare historical standard stream acquisition and its generated File ownership boundary.

#[path = "stdio_acquisition_projection/darwin_close.rs"]
pub(super) mod darwin_close;

use super::{
    current_requirement, emitted, native, owner_function, require_edge, require_edge_contract,
    three_word_wrapper, validation, NamedFunctionText, Package, Result, Server, ACCESS,
    AST_ENCODING_VERSION, CONTRACT, ERROR, FILE, RAW, STDLIB,
};
use crate::stdlib_projection::require_item;
use llmlang_spg::{
    canonical_ast::{
        file_release::{self, FileRelease},
        PackageCall,
    },
    semantic_identity::{body_hash, SemanticFunction},
    CImportEffect, CImportLinkage, MACOS_AARCH64_C_ABI,
};
use quote::{format_ident, quote, ToTokens};
use serde_json::json;
use std::collections::BTreeMap;
use syn::{parse_quote, File, Ident, Item, ItemFn};

pub(super) const ROOTS: [(&str, &str); 3] = [
    (
        "stdlib.io.stdin",
        "ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1",
    ),
    (
        "stdlib.io.stdout",
        "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb",
    ),
    (
        "stdlib.io.stderr",
        "82b274493d26bc975456543af8c457404b456a1e6054abe95207c58a263c9e65",
    ),
];
pub(super) const EXPLICIT_CLOSE: (&str, &str) = (
    "stdlib.io.close",
    "8508c0c6631f9b02a4a33a85454599b44b3a0a0ba69659b1b937af95b7609dc8",
);
const FCNTL: &str = "c930fee5b24eff685fac413254799c9a87339c1d349b5158a92ec136194830ed";
const CLOSE: &str = "f110cded299a0c02ce07b3155baa9b8967a466786208f8aa0d16841fbf6b1fdd";
const DISPOSE: &str = "c5a8150dd3cedc57b118bd05ccf800ddfbe32a73f5aff0b76f18ae68eb35d7ac";
pub(super) const DARWIN_DISPOSE: &str =
    "55445ce133c451692b8e997a79b497b2353478414c7d87454aca3772a3c1a67a";
const DARWIN_CLOSE: &str = "d6c5773a7cca17eb39305f3f0b1d499536cd74d728726c27e701a0492c09fcb4";
const DARWIN_PROVIDER: &str = "ac4c18045c2193d6b5c91ae20c185424366a75f65809edc398011fcc0147e8a7";
const DARWIN_IMPORT: &str = "4871ea7f8c1947fcce8a5c9845f3cbaf84aeb7a9dbab0d2ce74eff310201f5ad";
const DARWIN_CONTRACT: &str = "a1f5ae672fc23062b8f4fa05074d8b2d983160fca0c8214647e5e33433ef1842";
const DARWIN_RELEASE_SIGNATURE: &str =
    "f25b79c419e29b69ed5d66b6fc13e2caaaa8446a65bf8d286a40d04e83fa5cf6";
const DARWIN_OBLIGATION: &str = "365dc80f8f02847116a2965f4a42e4f94ae644420539291f83766b588b7a945b";

/// Resolve Darwin destruction through the archived File type and compare its static emission.
pub(super) fn compare_darwin_dispose(
    package: &Package,
    server: &Server,
) -> Result<(String, String)> {
    let owner = &server.state.snapshots[STDLIB];
    let provider = &server.state.snapshots[DARWIN_PROVIDER];
    let catalog = Server::native_catalog(owner)?;
    let provider_catalog = Server::native_catalog(provider)?;
    let binding = &provider_catalog["darwin_io.close"];
    let target = native::MACOS_AARCH64;
    let linked = server.validate(owner)?;
    let row = &package.tables["functions"][DARWIN_DISPOSE];
    let callee = &provider.tables["functions"][DARWIN_CLOSE];
    if package.manifest != owner.manifest
        || package.tables != owner.tables
        || !catalog["stdlib.File.dispose"].associated
        || catalog["stdlib.File.dispose"].select(target, &linked.tables["functions"])?
            != (target, DARWIN_DISPOSE)
        || row["function_signature_hash"] != DARWIN_RELEASE_SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || catalog["stdlib.File.dispose"].pin.required_contract_hash != CONTRACT
        || callee["provided_contract_hash"] != DARWIN_CONTRACT
        || callee["canonical_body"]["foreign"]
            != json!({"import_hash": DARWIN_IMPORT, "symbol": "close"})
        || !package.tables["verification_obligations"].contains_key(DARWIN_OBLIGATION)
    {
        return Err(validation("changed Darwin File release archive pins"));
    }

    // The read loop's exclusive File parameter makes the archived cleanup reachable.
    // Selecting it as an ordinary export would bypass implicit resource destruction.
    let root = super::read_exact::DARWIN_IMPLEMENTATION;
    let root_name = super::read_exact::NAME;
    if catalog[root_name].select(target, &linked.tables["functions"])? != (target, root) {
        return Err(validation("changed Darwin File release source root"));
    }
    let output = native::lower(
        "stdlib",
        &linked,
        &BTreeMap::from([(root_name.into(), root.into())]),
        &server.native_catalogs(owner)?,
        &server.native_owners(owner, &linked)?,
        target,
        None,
        None,
        None,
    )?;
    require_edge_contract(
        package,
        &linked,
        &output,
        DARWIN_DISPOSE,
        DARWIN_CLOSE,
        binding,
        DARWIN_CONTRACT,
        target,
    )?;
    let import = output
        .imports
        .get(DARWIN_CLOSE)
        .ok_or_else(|| validation("missing Darwin File release C import"))?;
    if import.target().map_err(validation)? != target
        || import.abi != MACOS_AARCH64_C_ABI
        || import.symbol != "close"
        || import.library != "System"
        || import.linkage != CImportLinkage::SystemLibrary
        || import.effect != Some(CImportEffect::CloseDescriptor)
        || import.call_abi.is_some()
    {
        return Err(validation("changed Darwin File release import"));
    }
    let reference = PackageCall {
        package_slot: "darwin_io".into(),
        qualified_interface: binding.pin.name.clone(),
        required_interface_hash: binding.pin.interface_hash.clone(),
        required_contract_hash: binding.pin.required_contract_hash.clone(),
        function_signature_hash: callee["function_signature_hash"]
            .as_str()
            .ok_or_else(|| validation("missing Darwin close function signature"))?
            .into(),
    };
    let file = syn::parse_file(&output.source).map_err(validation)?;
    check_darwin_owner(&file)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived Darwin release source"))?;
    for (original, change) in [
        ("close(fd)", "close(0i32)"),
        ("darwin_io::close", "syscalls::close"),
        ("release(self,", "release(&self,"),
        ("let _ =", "let status ="),
    ] {
        let changed = source.replacen(original, change, 1);
        if changed == source
            || file_release::project_archived_darwin(&changed, &signature, &reference).is_ok()
        {
            return Err(validation(format!(
                "Darwin File release accepted changed source: {original}"
            )));
        }
    }
    let historical =
        file_release::archived_darwin_comparison_body(&reference).map_err(validation)?;
    let named = file_release::project_archived_darwin(source, &signature, &reference)
        .map_err(validation)?;
    Ok((
        body_hash(&historical).map_err(validation)?,
        body_hash(&named).map_err(validation)?,
    ))
}

/// Compare all three archived acquisitions with the current named projection.
pub(super) fn compare(
    package: &Package,
    linked: &Package,
    provider: &Package,
    providers: &native::Catalog,
    output: &native::Output,
    file: &File,
) -> Result<BTreeMap<String, (String, String)>> {
    require_edge(
        package,
        linked,
        output,
        DISPOSE,
        CLOSE,
        &providers["syscalls.close"],
    )?;
    check_file_owner(file)?;
    let wrapper = three_word_wrapper(file, "fcntl", FCNTL, 72)?;
    let reference = current_requirement(
        provider,
        FCNTL,
        "syscalls.fcntl",
        "(fd: U32, cmd: U32, arg: U64) -> AbiResult",
        "(fd: U32, cmd: U32, arg: U64) -> I64",
        "d79452bcc02c739b17ea6de435850793746267196333f495129f68a29f2bdec9",
    )?;
    let close = current_requirement(
        provider,
        CLOSE,
        "syscalls.close",
        "(fd: U32) -> AbiResult",
        "(fd: U32) -> I64",
        "c5854ed57c954c5a997b5eb6b63af44ce0a7657cbadcd9569b1a2bf15f941b2c",
    )?;
    require_edge(
        package,
        linked,
        output,
        EXPLICIT_CLOSE.1,
        CLOSE,
        &providers["syscalls.close"],
    )?;
    let mut pairs = BTreeMap::from([
        (DISPOSE.into(), compare_dispose(package, close.clone())?),
        (
            EXPLICIT_CLOSE.1.into(),
            compare_close(package, file, close)?,
        ),
    ]);

    for ((_, implementation), descriptor) in ROOTS.into_iter().zip(0u32..) {
        require_edge(
            package,
            linked,
            output,
            implementation,
            FCNTL,
            &providers["syscalls.fcntl"],
        )?;
        check_acquisition(file, implementation, &wrapper, descriptor)?;
        let historical = json!({"encoding_version": AST_ENCODING_VERSION, "body": {
            "kind": "file_acquisition", "record": {"struct_impl_hash": FILE},
            "access": {"constant_hash": ACCESS}, "error": {"constant_hash": ERROR},
            "fcntl": {"kind": "package_call", "reference": reference},
            "duplicate": {"descriptor": descriptor, "command": 1030, "minimum": 3},
            "flags": {"descriptor": "shared_duplicate", "command": 3, "argument": 0},
            "required_access": u32::from(descriptor != 0),
            "exits": ["duplicate_errno", "dispose_after_flags_errno", "dispose_after_access_rejection", "return_owner"],
        }});
        let row = &package.tables["functions"][implementation];
        let signature = package.function_signature(row).map_err(validation)?;
        let source = row["canonical_body"]
            .as_str()
            .ok_or_else(|| validation("missing archived acquisition source"))?;
        let altered = source.replace("0x200000i64", "0x100000i64");
        if altered == source
            || NamedFunctionText::from_file_acquisition(&altered, &signature, reference.clone())
                .is_ok()
        {
            return Err(validation(
                "the named acquisition accepted a different flag mask",
            ));
        }
        let (_, named) =
            NamedFunctionText::from_file_acquisition(source, &signature, reference.clone())
                .map_err(validation)?;
        pairs.insert(
            implementation.into(),
            (
                body_hash(&historical).map_err(validation)?,
                body_hash(&named).map_err(validation)?,
            ),
        );
    }
    Ok(pairs)
}

/// Check the historical owned close independently against the named comparison form.
fn compare_close(package: &Package, file: &File, close: PackageCall) -> Result<(String, String)> {
    let implementation = EXPLICIT_CLOSE.1;
    let name = native::source_symbol(implementation);
    let record = format_ident!("Record_{FILE}");
    let error = format_ident!("Constant_{ERROR}");
    let wrapper = format_ident!("llmlang_syscall_close__{CLOSE}");
    let expected: ItemFn = parse_quote! {
        pub fn #name(file: #record) -> core::result::Result<(), #error> {
            let mut file = file;
            let status = (&mut file).__llmlang_resource_release(|fd| unsafe { unsafe { #wrapper((fd) as usize) } });
            if status < 0i64 {
                return Err(match status {
                    -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                    -4i64 => #error::Interrupted,
                    -28i64 | -122i64 => #error::StorageFull,
                    -38i64 | -95i64 => #error::Unsupported,
                    _ => #error::Other,
                });
            }
            Ok(())
        }
    };
    let emitted = owner_function(file, &name)?.to_token_stream().to_string();
    if emitted != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed archived explicit File close: {emitted}"
        )));
    }
    let historical = json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": "file_close",
        "receiver": {"parameter": 0, "mode": "owned", "record_impl_hash": FILE},
        "error": {"constant_hash": ERROR},
        "close": {"kind": "package_call", "reference": close},
        "field": "fd",
        "release": "vacate_before_close",
        "status": ["negative_errno", "nonnegative_unit"],
        "errno": [
            {"values": [-1, -13, -30], "variant": "PermissionDenied"},
            {"values": [-4], "variant": "Interrupted"},
            {"values": [-28, -122], "variant": "StorageFull"},
            {"values": [-38, -95], "variant": "Unsupported"},
        ],
        "otherwise": "Other",
    }});
    let row = &package.tables["functions"][implementation];
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived explicit File close text"))?;
    for altered in [
        source.replace("close (fd)", "close (0u32)"),
        source.replace("PermissionDenied", "Interrupted"),
        source.replace("< 0i64", "<= 0i64"),
    ] {
        if altered == source
            || NamedFunctionText::from_file_close(&altered, &signature, close.clone()).is_ok()
        {
            return Err(validation(
                "the named comparison accepted an altered close operand or result",
            ));
        }
    }
    let (named, body) =
        NamedFunctionText::from_file_close(source, &signature, close).map_err(validation)?;
    let mut function = SemanticFunction::new(
        row["function_signature_hash"]
            .as_str()
            .expect("archived close signature"),
        body,
        CONTRACT,
        "x86_64",
        "linux",
    )
    .map_err(validation)?;
    function.named_text = Some(named);
    let mut unnamed = function.clone();
    unnamed.named_text = None;
    let candidate = unnamed.to_row().map_err(validation)?;
    let refused = llmlang_spg::unified_record_proto_json(
        &package.manifest,
        "functions",
        &unnamed.impl_hash,
        &candidate,
    )
    .expect_err("explicit close without exact named source must be refused");
    if !refused.to_string().contains("owned File close requires exact named Linux x86-64 source") {
        return Err(validation(refused));
    }
    Ok((
        body_hash(&historical).map_err(validation)?,
        function.body_hash,
    ))
}

/// Compare the previously checked Drop target with the named exclusive release.
fn compare_dispose(package: &Package, close: PackageCall) -> Result<(String, String)> {
    let historical = json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": "file_release",
        "receiver": {"parameter": 0, "mode": "exclusive", "record_impl_hash": FILE},
        "field": "fd", "close": close, "close_result": "discard",
    }});
    let operation = FileRelease {
        record_impl_hash: FILE.into(),
        field: "fd".into(),
        close,
    };
    let row = &package.tables["functions"][DISPOSE];
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived File cleanup text"))?;
    let altered = source.replace("close(fd)", "close(0u32)");
    if altered == source
        || NamedFunctionText::from_file_release(&altered, &signature, &operation)
            .map_or(false, |text| text.is_some())
    {
        return Err(validation(
            "the named cleanup accepted a different close operand",
        ));
    }
    let named = NamedFunctionText::from_file_release(source, &signature, &operation)
        .map_err(validation)?
        .ok_or_else(|| validation("archived File cleanup lost its named projection"))?;
    let mut function = SemanticFunction::new(
        row["function_signature_hash"]
            .as_str()
            .ok_or_else(|| validation("missing archived cleanup signature"))?,
        operation.canonical_body().map_err(validation)?,
        CONTRACT,
        "x86_64",
        "linux",
    )
    .map_err(validation)?;
    function.named_text = Some(named);
    function.validate().map_err(validation)?;
    Ok((
        body_hash(&historical).map_err(validation)?,
        function.body_hash,
    ))
}

/// Check the complete emitted allocation, shared flag query, and error and ownership exits.
fn check_acquisition(
    file: &File,
    implementation: &str,
    wrapper: &Ident,
    descriptor: u32,
) -> Result<()> {
    let name = native::source_symbol(implementation);
    let record = format_ident!("Record_{FILE}");
    let access = format_ident!("Constant_{ACCESS}");
    let error = format_ident!("Constant_{ERROR}");
    let (variant, mode) = if descriptor == 0 {
        ("ReadOnly", 0i64)
    } else {
        ("WriteOnly", 1i64)
    };
    let variant = format_ident!("{variant}");
    let arms = quote! {
        -9i64 => #error::InvalidAccess,
        -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
        -4i64 => #error::Interrupted,
        -28i64 | -122i64 => #error::StorageFull,
        -38i64 | -95i64 => #error::Unsupported,
        _ => #error::Other,
    };
    let expected: ItemFn = parse_quote! {
        pub fn #name() -> core::result::Result<#record, #error> {
            let stream = match #record::__llmlang_resource_acquire(#access::#variant,
                unsafe { unsafe { #wrapper((#descriptor) as usize, (1030u32) as usize, (3u64) as usize) } }) {
                Ok(stream) => stream,
                Err(error) => return Err(match error { #arms }),
            };
            let flags = unsafe { unsafe {
                #wrapper(((&stream).__llmlang_resource_get() as u32) as usize, (3u32) as usize, (0u64) as usize)
            } } as i64;
            if flags < 0i64 { return Err(match flags { #arms }); }
            let mode = flags & 3i64;
            if flags & 0x200000i64 != 0i64 || (mode != #mode && mode != 2i64) {
                return Err(#error::InvalidAccess);
            }
            Ok(stream)
        }
    };
    let actual = owner_function(file, &name)?.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed archived stdio acquisition: {actual}"
        )));
    }
    Ok(())
}

/// Check the generated owner, its shared getter and its exact single-release cleanup.
pub(super) fn check_file_owner(file: &File) -> Result<()> {
    check_resource_owner(file, FILE, DISPOSE)?;
    let record = format_ident!("Record_{FILE}");
    let dispose = native::source_symbol(DISPOSE);
    let close = format_ident!("llmlang_syscall_close__{CLOSE}");
    let raw = native::source_symbol(RAW);
    let expected_dispose: ItemFn = parse_quote! {
        pub(crate) fn #dispose(__llmlang_self: &mut #record) -> () {
            let _ = (__llmlang_self).__llmlang_resource_release(|fd| unsafe { unsafe { #close((fd) as usize) } });
        }
    };
    let actual = owner_function(file, &dispose)?
        .to_token_stream()
        .to_string();
    if actual != expected_dispose.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed archived File cleanup: {actual}"
        )));
    }
    let expected_close: ItemFn = parse_quote! {
        pub unsafe fn #close(word_0: usize) -> isize {
            unsafe { #raw(3u16 as usize, word_0, 0, 0, 0, 0, 0) }
        }
    };
    if emitted(file, close)?.to_token_stream().to_string()
        != expected_close.to_token_stream().to_string()
    {
        return Err(validation("changed archived File close ABI wrapper"));
    }
    Ok(())
}

/// Check the emitted record geometry, Drop target and guarded single-release implementation.
fn check_resource_owner(file: &File, record_pin: &str, dispose_pin: &str) -> Result<()> {
    let resource_name = format_ident!("llmlang_resource_{record_pin}");
    let record = format_ident!("Record_{record_pin}");
    let access = format_ident!("Constant_{ACCESS}");
    let dispose = native::source_symbol(dispose_pin);
    let mut resources = file
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Mod(module) => module.content.as_ref().map(|(_, items)| items),
            _ => None,
        })
        .flatten()
        .chain(file.items.iter())
        .filter_map(|item| match item {
            Item::Mod(module) if module.ident == resource_name => {
                module.content.as_ref().map(|(_, items)| items)
            }
            _ => None,
        });
    let (Some(resource), None) = (resources.next(), resources.next()) else {
        return Err(validation(
            "missing or duplicated archived File resource module",
        ));
    };
    require_item(
        resource,
        quote! {
            #[repr(C)]
            pub struct #record { fd: I32, pub(super) access: #access, }
        },
    )?;
    require_item(
        resource,
        quote! {
            impl core::ops::Drop for #record { fn drop(&mut self) { #dispose(self); } }
        },
    )?;
    require_item(
        resource,
        quote! {
            const _: () = {
                assert!(core::mem::size_of::<#record>() == 8);
                assert!(core::mem::align_of::<#record>() == 4);
                assert!(core::mem::offset_of!(#record, fd) == 0);
                assert!(core::mem::offset_of!(#record, access) == 4);
            };
        },
    )?;
    require_item(
        resource,
        quote! {
            impl #record {
                pub(super) fn __llmlang_resource_acquire(value_1: #access, raw: isize,) -> Result<Self, i64> {
                    if raw < 0 { return Err(raw as i64); }
                    assert!(raw <= i32::MAX as isize);
                    Ok(Self { fd: raw as i32, access: value_1, })
                }
                pub fn __llmlang_resource_get(&self) -> i32 { self.fd }
                pub(super) fn __llmlang_resource_release(&mut self, release: impl FnOnce(i32) -> isize,) -> i64 {
                    let acquired = core::mem::replace(&mut self.fd, -1);
                    if acquired == -1 { return 0; }
                    release(acquired) as i64
                }
            }
        },
    )?;
    Ok(())
}

/// Match the complete Darwin cleanup and exact signed System close adapter.
pub(super) fn check_darwin_owner(file: &File) -> Result<()> {
    let record_pin = file_release::ARCHIVED_DARWIN_RECORD;
    check_resource_owner(file, record_pin, DARWIN_DISPOSE)?;
    require_item(
        &file.items,
        quote!(
            type I32 = i32;
        ),
    )?;
    require_item(
        &file.items,
        quote!(
            type AbiResult = isize;
        ),
    )?;
    let record = format_ident!("Record_{record_pin}");
    let dispose = native::source_symbol(DARWIN_DISPOSE);
    let close = native::source_symbol(DARWIN_CLOSE);
    let expected_dispose: ItemFn = parse_quote! {
        pub(crate) fn #dispose(__llmlang_self: &mut #record) -> () {
            let _ = (__llmlang_self).__llmlang_resource_release(|fd| (unsafe { #close(fd) }) as AbiResult);
        }
    };
    let actual = owner_function(file, &dispose)?
        .to_token_stream()
        .to_string();
    if actual != expected_dispose.to_token_stream().to_string() {
        return Err(validation(format!("changed Darwin File cleanup: {actual}")));
    }
    check_darwin_system_adapter(file, DARWIN_CLOSE, "close", &[parse_quote!(I32)], parse_quote!(I32))
}

/// Match the checked loader, signed errno preservation and exact nonvariadic System C call.
pub(super) fn check_darwin_system_adapter(
    file: &File,
    implementation: &str,
    foreign_symbol: &str,
    parameters: &[syn::Type],
    result: syn::Type,
) -> Result<()> {
    let symbol = native::source_symbol(implementation);
    let arguments: Vec<_> = (0..parameters.len()).map(|i| format_ident!("arg_{i}")).collect();
    let name = format!("{foreign_symbol}\0");
    let diagnostic = format!("unable to resolve C import System:{foreign_symbol}");
    let expected: ItemFn = parse_quote! {
        unsafe fn #symbol(#(#arguments: #parameters),*) -> #result {
            type Foreign = unsafe extern "C" fn(#(#parameters),*) -> #result;
            static FUNCTION: std::sync::OnceLock<Foreign> = std::sync::OnceLock::new();
            let function = if let Some(function) = FUNCTION.get() {
                function
            } else {
                use std::ffi::{c_char, c_int, c_void};
                extern "C" {
                    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
                    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
                    #[link_name = "__error"]
                    fn errno_location() -> *mut c_int;
                }
                let errno = unsafe { errno_location() };
                let saved_errno = unsafe { *errno };
                let function = FUNCTION.get_or_init(|| {
                    let path = concat!(env!("LLMLANG_DARWIN_LIBRARY_System"), "\0");
                    let handle = unsafe {
                        dlopen(path.as_ptr().cast(), {
                            const RTLD_FIRST: c_int = 0x100;
                            const RTLD_LAZY: c_int = 0x1;
                            const RTLD_LOCAL: c_int = 0x4;
                            RTLD_FIRST | RTLD_LAZY | RTLD_LOCAL
                        })
                    };
                    let address = if handle.is_null() {
                        std::ptr::null_mut()
                    } else {
                        unsafe { dlsym(handle, #name.as_ptr().cast()) }
                    };
                    if address.is_null() {
                        eprintln!("{}", #diagnostic);
                        std::process::abort();
                    }
                    unsafe { std::mem::transmute::<*mut c_void, Foreign>(address) }
                });
                unsafe { *errno = saved_errno; }
                function
            };
            unsafe { function(#(#arguments),*) }
        }
    };
    let actual = emitted(file, symbol)?.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed Darwin System:{foreign_symbol} ABI adapter: {actual}"
        )));
    }
    Ok(())
}
