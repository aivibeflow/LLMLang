//! Compare historical standard stream acquisition and its generated File ownership boundary.
use super::{
    current_requirement, emitted, native, owner_function, require_edge, three_word_wrapper,
    validation, NamedFunctionText, Package, Result, ACCESS, AST_ENCODING_VERSION, CONTRACT, ERROR,
    FILE, RAW,
};
use crate::stdlib_projection::require_item;
use llmlang_spg::{
    canonical_ast::{file_release::FileRelease, PackageCall},
    semantic_identity::{body_hash, SemanticFunction},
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
fn check_file_owner(file: &File) -> Result<()> {
    let resource_name = format_ident!("llmlang_resource_{FILE}");
    let record = format_ident!("Record_{FILE}");
    let access = format_ident!("Constant_{ACCESS}");
    let dispose = native::source_symbol(DISPOSE);
    let close = format_ident!("llmlang_syscall_close__{CLOSE}");
    let raw = native::source_symbol(RAW);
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
