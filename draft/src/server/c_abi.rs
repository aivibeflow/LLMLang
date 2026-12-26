//! Emit hosted adapters and C declarations from the same selected signatures.

use super::{native, native_record, scalar_source, validation, Package, Result, ServerError};
use llmlang_spg::{
    structure::{CopyPolicy, MemberType, ReceiverMode},
    structure_layout::{ByteOrder, ExactLayout},
    CExport, CImport, CImportLinkage, CTypeAlias, Graph, RecordLayout, Row, EXACT_LAYOUTS_LANGUAGE_VERSION,
};
use quote::{format_ident, quote};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

const ERRNO_SYMBOL: &str = "llmlang_c_errno_location";

const HEADER: &str = "/* A checked LLMLang error terminates the process. */\n#include <stdbool.h>\n#include <stddef.h>\n#include <stdint.h>\n\n";
const SYSV_C_ATTRIBUTE: &str = "__attribute__((__sysv_abi__)) ";
const SYSV_TARGET: &str = r#"#if !defined(__linux__) || !defined(__ELF__) || !defined(__x86_64__) || !defined(__LP64__)
#error "LLMLang C exports require the Linux x86-64 System V LP64 target"
#endif
#if !defined(__has_attribute)
#error "LLMLang C exports require a compiler with the sysv_abi attribute"
#elif !__has_attribute(__sysv_abi__)
#error "LLMLang C exports require a compiler with the sysv_abi attribute"
#endif

"#;

struct Record {
    hash: String,
    members: Vec<(String, String, ByteOrder)>,
    exact_geometry: Option<RecordLayout>,
}

struct Provider {
    signature: Value,
    parameters: Vec<String>,
    result: String,
    checked_scalar: bool,
}

struct Records<'a> {
    package: &'a Package,
    checked: BTreeSet<String>,
    definitions: Vec<Record>,
    callbacks: BTreeMap<String, (Vec<String>, String)>,
    exact_graph: Option<Graph>,
}

fn tag(hash: &str) -> String {
    format!("llmlang_record_{hash}")
}

fn scalar_type(name: &str) -> Result<&'static str> {
    llmlang_spg::c_scalar_type(name)
        .map(|(spelling, _, _)| spelling)
        .ok_or_else(|| validation(format!("type {name} has no supported C ABI representation")))
}

impl<'a> Records<'a> {
    fn new(package: &'a Package) -> Self {
        Self {
            package,
            checked: BTreeSet::new(),
            definitions: Vec::new(),
            callbacks: BTreeMap::new(),
            exact_graph: None,
        }
    }

    fn require(&mut self, hash: &str) -> Result<()> {
        enum Work {
            Visit(String),
            Finish(Record),
        }
        if self.checked.contains(hash) {
            return Ok(());
        }
        // Nested records use the enclosing layout's exact pins.
        let layouts = if self.package.is_unified_profile() {
            let kind = json!({"struct_impl_hash":hash});
            Some(llmlang_spg::abi_contract::foreign_layouts(
                &self.package.tables, llmlang_spg::LINUX_X86_64_C_ABI, std::iter::once(&kind),
            ).map_err(validation)?)
        } else {
            None
        };
        let mut work = vec![Work::Visit(hash.into())];
        while let Some(step) = work.pop() {
            let hash = match step {
                Work::Finish(record) => {
                    self.definitions.push(record);
                    continue;
                }
                Work::Visit(hash) if self.checked.insert(hash.clone()) => hash,
                Work::Visit(_) => continue,
            };
            let declaration = native_record::load(self.package, &hash)?;
            if declaration.copy_policy != CopyPolicy::Copyable {
                return Err(validation(format!(
                    "C record {} requires copy policy copyable",
                    declaration.name
                )));
            }

            let mut members = Vec::new();
            let mut nested = Vec::new();
            for parent in declaration.parents {
                members.push((
                    parent.name,
                    format!("struct {}", tag(&parent.struct_impl_hash)),
                    ByteOrder::Host,
                ));
                nested.push(parent.struct_impl_hash);
            }
            for field in declaration.fields {
                let spelling = match field.kind {
                    MemberType::Scalar(name) => scalar_type(&name)?.into(),
                    MemberType::Structure { struct_impl_hash } => {
                        let spelling = format!("struct {}", tag(&struct_impl_hash));
                        nested.push(struct_impl_hash);
                        spelling
                    }
                    MemberType::FixedArray { .. } => {
                        return Err(validation("fixed array fields are unsupported in C record signatures"));
                    }
                    MemberType::Constant { .. } => {
                        return Err(validation("C records do not support enum-typed fields"));
                    }
                };
                members.push((field.name, spelling, ByteOrder::Host));
            }
            let exact_geometry = layouts.as_ref().map(|selected| {
                selected.exact.get(&hash).map(|layout| layout.geometry().clone())
                    .ok_or_else(|| validation("missing exact C record geometry"))
            }).transpose()?;
            work.push(Work::Finish(Record { hash, members, exact_geometry }));
            work.extend(nested.into_iter().rev().map(Work::Visit));
        }
        Ok(())
    }

    fn require_exact(&mut self, type_hash: &str) -> Result<()> {
        if self.exact_graph.is_none() {
            let mut combined = self.package.clone();
            combined.manifest.dependencies.clear();
            self.exact_graph = Some(Graph::from_package(&combined).map_err(validation)?);
        }
        let graph = self.exact_graph.as_ref().expect("loaded exact structure graph");
        let (_, root) = graph.exact_structure_type(type_hash)
            .ok_or_else(|| validation(format!("missing exact C structure type {type_hash}")))?;
        enum Work<'a> {
            Visit(&'a ExactLayout),
            Finish(Record),
        }
        let mut work = vec![Work::Visit(root)];
        while let Some(step) = work.pop() {
            let layout = match step {
                Work::Finish(record) => {
                    self.definitions.push(record);
                    continue;
                }
                Work::Visit(layout) => layout,
            };
            let hash = layout.type_hash().map_err(validation)?;
            if !self.checked.insert(hash.clone()) {
                continue;
            }
            let node = graph.get("structures", &[layout.declaration_hash()])
                .expect("admitted exact layout declaration");
            let Row::ExactStructure(row) = &node.object().row else {
                unreachable!("exact structure row");
            };
            let declaration: llmlang_spg::structure::Declaration =
                serde_json::from_value(row.canonical_declaration.clone())?;
            if declaration.copy_policy != CopyPolicy::Copyable {
                return Err(validation(format!("C record {} requires copy policy copyable", declaration.name)));
            }
            let fields = declaration.parents.into_iter().map(|parent| {
                (parent.name, MemberType::Structure { struct_impl_hash: parent.struct_impl_hash })
            }).chain(declaration.fields.into_iter().map(|field| (field.name, field.kind)));
            let mut members = Vec::new();
            let mut nested = Vec::new();
            for (name, kind) in fields {
                let spelling = match kind {
                    MemberType::Scalar(name) => scalar_type(&name)?.into(),
                    MemberType::Structure { .. } => {
                        let member = layout.nested_layout_hash(&name).and_then(|pin| graph.exact_structure_layout(pin))
                            .ok_or_else(|| validation("missing admitted inline C record layout"))?;
                        nested.push(member);
                        format!("struct {}", tag(&member.type_hash().map_err(validation)?))
                    }
                    MemberType::Constant { .. } => return Err(validation("C records do not support enum-typed fields")),
                    MemberType::FixedArray { .. } => return Err(validation("fixed array fields are unsupported in C record signatures")),
                };
                let byte_order = layout.field_byte_order(&name);
                members.push((name, spelling, byte_order));
            }
            work.push(Work::Finish(Record { hash, members, exact_geometry: Some(layout.geometry().clone()) }));
            work.extend(nested.into_iter().rev().map(Work::Visit));
        }
        Ok(())
    }

    fn check_type(&mut self, kind: &Value, alias: Option<CTypeAlias>) -> Result<String> {
        if let Some(alias) = alias {
            let (spelling, expected) = alias.linux_x86_64();
            if kind.as_str() != Some(expected) {
                return Err(validation(format!(
                    "C type {spelling} requires LLMLang {expected} for Linux x86-64 System V"
                )));
            }
            return Ok(spelling.into());
        }
        if let Some(spelling) = kind.as_str() {
            if let Some((parameters, result)) =
                llmlang_spg::c_function_type(&self.package.manifest.language_version, spelling)
            {
                for (record, _) in llmlang_spg::callback_records(kind) {
                    self.require(record)?;
                }
                let name = format!("llmlang_c_fn_{}", spelling.replace(['<', '>', ',', ':'], "_"));
                let parameters = parameters
                    .into_iter()
                    .map(callback_operand)
                    .collect::<Result<_>>()?;
                let result = if result == "Unit" {
                    "void".into()
                } else {
                    callback_operand(result)?
                };
                self.callbacks.insert(name.clone(), (parameters, result));
                return Ok(name);
            }
        }
        if let Some(hash) = kind.get("struct_impl_hash").and_then(Value::as_str) {
            self.require(hash)?;
        }
        if self.package.manifest.language_version == EXACT_LAYOUTS_LANGUAGE_VERSION {
            if let Some((hash, mode)) = llmlang_spg::structure::exact_receiver_type(kind) {
                self.require_exact(hash)?;
                let name = tag(hash);
                return Ok(match mode {
                    ReceiverMode::Owned => format!("struct {name}"),
                    ReceiverMode::Shared => format!("const struct {name} *"),
                    ReceiverMode::Exclusive => format!("struct {name} *"),
                });
            }
        }
        boundary_type(kind)
    }

    fn provider(&mut self, function: &Value, export: &CExport) -> Result<Provider> {
        let signature = self
            .package
            .function_signature(function)
            .map_err(validation)?;
        if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous {
            return Err(validation(
                "C exports require an ordinary synchronous signature",
            ));
        }
        let typed = signature.typed;
        if typed.get("type_parameters").is_some() {
            return Err(validation("C exports require a concrete signature"));
        }
        let parameters = typed["parameters"].as_array().expect("parsed signature");
        if export.symbol == ERRNO_SYMBOL
            && (!parameters.is_empty() || typed["result"] != "CMutPtr<I32>")
        {
            return Err(validation("C errno accessor requires () -> CMutPtr<I32>"));
        }
        let aliases = export.signature.as_ref();
        if aliases.is_some_and(|aliases| aliases.parameters.len() != parameters.len()) {
            return Err(validation(
                "C export signature parameter count does not match the provider",
            ));
        }
        let c_parameters: Vec<String> = parameters
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                if super::foreign_tail::covers(function) && parameter["type"].get("borrow").is_some() {
                    if aliases.and_then(|a| a.parameters[index].alias()).is_some() {
                        return Err(validation("record borrows cannot use scalar C aliases"));
                    }
                    let (hash, mode) = llmlang_spg::structure::receiver_type(&parameter["type"])
                        .ok_or_else(|| validation("missing borrowed record pin"))?;
                    self.require(hash)?;
                    let qualifier = if mode == ReceiverMode::Shared { "const " } else { "" };
                    return Ok(format!("{qualifier}struct {} *", tag(hash)));
                }
                self.check_type(
                    &parameter["type"],
                    aliases.and_then(|aliases| aliases.parameters[index].alias()),
                )
            })
            .collect::<Result<_>>()?;
        if let Some(aliases) = aliases {
            let mut later_type_names = BTreeSet::new();
            for (parameter, spelling) in aliases.parameters.iter().zip(&c_parameters).rev() {
                if let Some(name) = parameter.name() {
                    if later_type_names.contains(name) {
                        return Err(validation(format!(
                            "C export parameter {name:?} shadows a typedef used by a later parameter"
                        )));
                    }
                }
                let spelling = spelling.trim_end_matches([' ', '*']);
                let spelling = spelling.strip_prefix("const ").unwrap_or(spelling);
                // Structure tags use a separate C namespace from parameter names.
                if !spelling.starts_with("struct ") {
                    later_type_names.insert(spelling);
                }
            }
        }
        let result = &typed["result"];
        let alias = aliases.and_then(|aliases| aliases.result);
        let c_result = if self.package.manifest.language_version == EXACT_LAYOUTS_LANGUAGE_VERSION
            && result == "Unit" && alias.is_none()
        {
            "void".into()
        } else {
            self.check_type(result, alias)?
        };
        let pointer_forward = llmlang_spg::checked_callback::pointer_shape(&typed)
            && matches!(function["canonical_body"]["body"]["kind"].as_str(), Some("pointer_identity" | "checked_apply"));
        let checked_scalar = pointer_forward || (self.package.manifest.language_version != EXACT_LAYOUTS_LANGUAGE_VERSION
            // The structural managed lowerer returns the publication
            // decision directly. It has no scalar error channel.
            && !super::native_region::unified(function)
            && scalar_source::supported_signature(self.package, function)
            && !scalar_source::is_total_source(self.package, function));
        if function["canonical_body"]
            .as_str()
            .is_some_and(super::builtin::uses_source_primitive)
        {
            return Err(validation(
                "source primitive wrappers cannot be exported as C functions",
            ));
        }
        Ok(Provider {
            signature: typed,
            parameters: c_parameters,
            result: c_result,
            checked_scalar,
        })
    }

    fn write_header(self, header: &mut String) -> Result<()> {
        // A record introduced only inside a parameter list would have prototype scope.
        if self.callbacks.values().any(|(params, ret)| params.iter().chain([ret]).any(|s| s.starts_with("struct "))) {
            for record in &self.definitions {
                writeln!(header, "struct {};", tag(&record.hash)).unwrap();
            }
        }
        for (name, (parameters, result)) in self.callbacks {
            let guard = name.to_ascii_uppercase();
            let parameters = if parameters.is_empty() {
                "void".into()
            } else {
                parameters.join(", ")
            };
            writeln!(
                header,
                "#ifndef {guard}\n#define {guard}\ntypedef {result} ({SYSV_C_ATTRIBUTE}*{name})({parameters});\n\
                 _Static_assert(sizeof({name}) == 8 && _Alignof({name}) == 8, \"LLMLang C function pointer ABI mismatch\");\n#endif\n"
            ).unwrap();
        }
        if self.definitions.is_empty() {
            return Ok(());
        }
        let graph = if self.definitions.iter().any(|record| record.exact_geometry.is_none()) {
            let mut combined = self.package.clone();
            combined.manifest.dependencies.clear();
            Some(Graph::from_package(&combined).map_err(validation)?)
        } else {
            None
        };
        for record in self.definitions {
            let tag = tag(&record.hash);
            let guard = tag.to_ascii_uppercase();
            let layout = if let Some(layout) = &record.exact_geometry {
                layout
            } else {
                let type_hash = self.package.tables["structures"][&record.hash]["type_hash"]
                    .as_str().expect("admitted structure type");
                graph.as_ref().and_then(|graph| graph.c_structure_layout(type_hash))
                    .ok_or_else(|| validation("missing target layout for C export record"))?
            };
            writeln!(header, "#ifndef {guard}\n#define {guard}\nstruct {tag} {{").unwrap();
            for (name, kind, byte_order) in &record.members {
                let encoding = match byte_order {
                    ByteOrder::Host => "",
                    ByteOrder::Le => " /* little-endian bytes */",
                    ByteOrder::Be => " /* big-endian bytes */",
                    ByteOrder::Net => " /* network byte order */",
                };
                writeln!(header, "    {kind} llmlang_field_{name};{encoding}").unwrap();
            }
            writeln!(header, "}};").unwrap();
            for (expression, expected) in [
                (format!("sizeof(struct {tag})"), layout.size),
                (format!("_Alignof(struct {tag})"), layout.alignment),
            ] {
                writeln!(header, "_Static_assert({expression} == {expected}, \"LLMLang {tag} layout mismatch\");").unwrap();
            }
            for ((name, _, _), offset) in record.members.iter().zip(&layout.field_offsets) {
                writeln!(header,
                    "_Static_assert(offsetof(struct {tag}, llmlang_field_{name}) == {offset}, \"LLMLang {tag}.{name} layout mismatch\");"
                ).unwrap();
            }
            writeln!(header, "#endif\n").unwrap();
        }
        Ok(())
    }
}

fn callback_operand(kind: &str) -> Result<String> {
    if let Some((record, _)) = llmlang_spg::c_callback_record(kind) {
        return Ok(format!("struct {}", tag(record)));
    }
    if let Some((pointee, mutable)) =
        llmlang_spg::c_pointer_type(llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION, kind)
    {
        let c_type = if pointee == "Void" {
            "void".into()
        } else {
            callback_operand(pointee)?
        };
        return Ok(if mutable {
            format!("{c_type} *")
        } else {
            format!("const {c_type} *")
        });
    }
    Ok(scalar_type(kind)?.into())
}

fn boundary_type(kind: &Value) -> Result<String> {
    if let Some(kind) = kind.as_str().filter(|spelling| {
        llmlang_spg::c_pointer_type(llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION, spelling)
            .is_some()
    }) {
        return callback_operand(kind);
    }
    if let Some(hash) = kind.get("struct_impl_hash").and_then(Value::as_str) {
        return Ok(format!("struct {}", tag(hash)));
    }
    let name = kind
        .as_str()
        .filter(|kind| *kind == "Bool" || llmlang_spg::scalar_integer_kind(kind).is_some())
        .ok_or_else(|| {
            validation(format!(
                "type {kind} has no supported C export representation"
            ))
        })?;
    Ok(scalar_type(name)?.into())
}

pub(super) fn import_declaration(package: &Package, row: &Value) -> Result<Option<CImport>> {
    let Some(import) = package.c_import(row).map_err(validation)? else {
        return Ok(None);
    };
    let signature = package.function_signature(row).map_err(validation)?;
    import.check_signature(&signature).map_err(validation)?;
    let parameters = signature.typed["parameters"]
        .as_array()
        .expect("parsed signature");
    let mut records = Records::new(package);
    for kind in parameters
        .iter()
        .map(|parameter| &parameter["type"])
        .chain([&signature.typed["result"]])
    {
        if let Some(hash) = kind.get("struct_impl_hash").and_then(Value::as_str) {
            records.require(hash)?;
        }
    }
    Ok(Some(import))
}

fn archive_namespace(name: &str) -> String {
    let identity = Sha256::digest(format!("llmlang-archive-library/v1:{name}").as_bytes());
    format!("{identity:x}")
}

fn linked_symbol(import: &CImport) -> String {
    if import.linkage == CImportLinkage::StaticArchive && import.abi == llmlang_spg::LINUX_X86_64_C_ABI {
        format!("llmlang_import_{}_{}", archive_namespace(&import.library), import.symbol)
    } else {
        import.symbol.clone()
    }
}

pub(super) fn emit_import(
    package: &Package,
    row: &Value,
    import: &CImport,
    public: bool,
) -> Result<proc_macro2::TokenStream> {
    let signature = package.function_signature(row).map_err(validation)?.typed;
    let version = &package.manifest.language_version;
    let parameters = signature["parameters"]
        .as_array()
        .expect("parsed signature");
    let mut args = Vec::new();
    let mut declarations = Vec::new();
    let mut native_parameters = Vec::new();
    let mut native_types = Vec::new();
    let variadic_after = import.call_abi.as_ref().and_then(|abi| abi.variadic_after);
    for (index, parameter) in parameters.iter().enumerate() {
        let name = format_ident!("arg_{index}");
        let kind = &parameter["type"];
        if let Some((element, mutable)) = llmlang_spg::c_import_slice(kind) {
            let element = native::library_type(version, &json!(element), false)?;
            let borrow = if mutable { quote!(&mut [#element]) } else { quote!(&[#element]) };
            declarations.push(quote!(#name: #borrow));
            let length = format_ident!("len_{index}");
            let access = if mutable { quote!(*mut #element) } else { quote!(*const #element) };
            let pointer = if mutable { format_ident!("as_mut_ptr") } else { format_ident!("as_ptr") };
            native_parameters.push(quote!(#name: #access));
            native_types.push(access);
            args.push(quote!(#name.#pointer()));
            if import.call_abi.as_ref().is_none_or(|abi| !abi.pointer_only.contains(&index)) {
                native_parameters.push(quote!(#length: usize));
                native_types.push(quote!(usize));
                args.push(quote!(#name.len()));
            }
        } else {
            let ty = native::library_type(version, kind, true)?;
            declarations.push(quote!(#name: #ty));
            if variadic_after.is_none_or(|after| index < after) {
                native_parameters.push(quote!(#name: #ty));
                native_types.push(quote!(#ty));
            }
            args.push(quote!(#name));
        }
    }
    if variadic_after.is_some() {
        native_parameters.push(quote!(...));
        native_types.push(quote!(...));
    }
    let result = native::library_type(version, &signature["result"], false)?;
    let implementation = row["impl_hash"].as_str().expect("implementation hash");
    let wrapper = native::source_symbol(implementation);
    let native = format_ident!("foreign_{implementation}");
    let symbol = linked_symbol(import);
    let public = public.then(|| quote!(pub));
    let safety = native::requires_unsafe_call(version, &signature, row).then(|| quote!(unsafe));
    if matches!(import.linkage, CImportLinkage::SystemLibrary | CImportLinkage::StagedShared) {
        let library = &import.library;
        let (variable, loader, errno_symbol, mode) = if import.linkage == CImportLinkage::StagedShared {
            // Linux resolves the selected file and all relocations on first use.
            let mode = quote!({
                const RTLD_NOW: c_int = 0x2;
                const RTLD_LOCAL: c_int = 0;
                RTLD_NOW | RTLD_LOCAL
            });
            (linux_library_variable(library), quote!(#[link(name = "dl")]), "__errno_location", mode)
        } else {
            // RTLD_FIRST limits Darwin lookup to the chosen dylib and its reexports.
            let mode = quote!({
                const RTLD_FIRST: c_int = 0x100;
                const RTLD_LAZY: c_int = 0x1;
                const RTLD_LOCAL: c_int = 0x4;
                RTLD_FIRST | RTLD_LAZY | RTLD_LOCAL
            });
            (darwin_library_variable(library), quote!(), "__error", mode)
        };
        let name = format!("{symbol}\0");
        let diagnostic = format!("unable to resolve C import {library}:{symbol}");
        return Ok(quote! {
            #public #safety fn #wrapper(#(#declarations),*) -> #result {
                type Foreign = unsafe extern "C" fn(#(#native_types),*) -> #result;
                static FUNCTION: std::sync::OnceLock<Foreign> = std::sync::OnceLock::new();
                let function = if let Some(function) = FUNCTION.get() {
                    function
                } else {
                    use std::ffi::{c_char, c_int, c_void};
                    #loader
                    extern "C" {
                        fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
                        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
                        #[link_name = #errno_symbol]
                        fn errno_location() -> *mut c_int;
                    }
                    // Resolve an import without changing the caller's thread-local errno.
                    let errno = unsafe { errno_location() };
                    let saved_errno = unsafe { *errno };
                    let function = FUNCTION.get_or_init(|| {
                        let path = concat!(env!(#variable), "\0");
                        let handle = unsafe { dlopen(path.as_ptr().cast(), #mode) };
                        let address = if handle.is_null() {
                            std::ptr::null_mut()
                        } else {
                            unsafe { dlsym(handle, #name.as_ptr().cast()) }
                        };
                        if address.is_null() {
                            eprintln!("{}", #diagnostic);
                            std::process::abort();
                        }
                        // Keep the library loaded for the lifetime of the cached address.
                        unsafe { std::mem::transmute::<*mut c_void, Foreign>(address) }
                    });
                    unsafe { *errno = saved_errno; }
                    function
                };
                unsafe { function(#(#args),*) }
            }
        });
    }
    Ok(quote! {
        #public #safety fn #wrapper(#(#declarations),*) -> #result {
            extern "C" {
                #[link_name = #symbol]
                fn #native(#(#native_parameters),*) -> #result;
            }
            unsafe { #native(#(#args),*) }
        }
    })
}

#[derive(Default)]
pub(super) struct LinkInputs {
    pub static_libraries: Vec<String>,
    pub environment: BTreeMap<String, String>,
}

#[derive(Clone, Copy)]
struct SelectedArtifact<'a> {
    path: &'a Path,
    identity: &'a str,
}

fn linux_library_variable(library: &str) -> String {
    format!("LLMLANG_LINUX_LIBRARY_{library}")
}

/// Bind the generated loader to the exact digest-named file published next
/// to the artifact. Never consult a search path or retry an archive here.
fn bind_linux_shared(
    environment: &mut BTreeMap<String, String>,
    target: native::Target<'_>,
    key: &str,
    import: &CImport,
    resolution: Option<&super::unified_native::ResolvedNativeImport>,
) -> Result<()> {
    use llmlang_spg::native_candidates::ArtifactProvenance;
    use llmlang_spg::unified_imports::ImportType;
    if target != native::LINUX_X86_64
        || !cfg!(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))
    {
        return Err(ServerError::new("BuildFailed",
            "staged shared C imports require a native Linux x86-64 GNU build"));
    }
    let selected = resolution.filter(|selected| {
        selected.impl_hash == key && selected.library == import.library
            && selected.symbol == import.symbol && selected.abi == import.abi
            && selected.abi == llmlang_spg::LINUX_X86_64_C_ABI
            && selected.contract.target_abi == selected.abi
            && matches!(selected.kind, ImportType::SharedLibraryOnly
                | ImportType::SharedLibraryFirst | ImportType::StaticLibraryFirst)
            && selected.linkage == "shared" && selected.provenance == ArtifactProvenance::Staged
            && selected.identity.len() == 64
            && selected.identity.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }).ok_or_else(|| ServerError::new("BuildFailed",
        format!("missing or inconsistent selected staged shared library for {}:{}",
            import.library, import.symbol)))?;
    let variable = linux_library_variable(&import.library);
    let path = format!("$ORIGIN/{}", super::unified_native::shared_filename(&selected.identity));
    if environment.get(&variable).is_some_and(|prior| prior != &path) {
        return Err(ServerError::new("BuildFailed",
            format!("conflicting selected shared libraries for {}", import.library)));
    }
    environment.insert(variable, path);
    Ok(())
}

#[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
#[test]
fn linux_shared_imports_require_one_selected_identity_per_library() {
    use super::unified_native::ResolvedNativeImport;
    use llmlang_spg::{abi_contract::function_abi_contract, native_candidates::ArtifactProvenance,
        unified_imports::ImportType, LINUX_X86_64_C_ABI};
    let mut import = CImport {
        abi: LINUX_X86_64_C_ABI.into(), symbol: "probe".into(),
        linkage: CImportLinkage::StagedShared, library: "probe-1.0".into(),
        effect: None, call_abi: None, signature: None,
    };
    let key = "aa".repeat(32);
    let mut selected = ResolvedNativeImport {
        watches_metadata: false, metadata_sha256: None, shared_inventory: None,
        record_reads: BTreeMap::new(),
        record_callbacks: BTreeMap::new(),
        pointer_callbacks: BTreeMap::new(),
        owners: BTreeMap::new(), impl_hash: key.clone(), assumed_contract_hash: "ab".repeat(32),
        symbol: import.symbol.clone(), library: import.library.clone(), kind: ImportType::SharedLibraryFirst,
        abi: LINUX_X86_64_C_ABI, linkage: "shared", identity: "ef".repeat(32),
        path: "libprobe-1.0.so".into(), provenance: ArtifactProvenance::Staged, version: None,
        contract: function_abi_contract(LINUX_X86_64_C_ABI, "C", llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            &[], &json!("I32"), &BTreeMap::new(), &Default::default()).unwrap(),
        layouts: BTreeMap::new(),
        classified: BTreeMap::new(),
    };
    let mut env = BTreeMap::new();
    let target = native::LINUX_X86_64;
    assert_eq!(linked_symbol(&import), "probe");
    assert!(bind_linux_shared(&mut env, target, &key, &import, None).is_err());
    assert!(bind_linux_shared(&mut env, native::MACOS_AARCH64, &key, &import, Some(&selected)).is_err());
    assert!(env.is_empty());
    bind_linux_shared(&mut env, target, &key, &import, Some(&selected)).unwrap();
    let path = format!("$ORIGIN/libllmlang_native_{}.so", selected.identity);
    assert_eq!(env[&linux_library_variable(&import.library)], path);

    import.symbol = "another".into();
    selected.symbol = import.symbol.clone();
    selected.impl_hash = "bb".repeat(32);
    let key = &selected.impl_hash;
    bind_linux_shared(&mut env, target, key, &import, Some(&selected)).unwrap();
    selected.identity = "fe".repeat(32);
    let error = bind_linux_shared(&mut env, target, key, &import, Some(&selected)).unwrap_err();
    assert!(error.message.contains("conflicting selected shared libraries"));
    assert_eq!(env.len(), 1);
    assert_eq!(env[&linux_library_variable(&import.library)], path);
    import.linkage = CImportLinkage::StaticArchive;
    assert_ne!(linked_symbol(&import), "another");
}

pub(super) fn stage_archives(
    output: &native::Output,
    state_root: Option<&Path>,
    directory: &Path,
    target: native::Target<'_>,
) -> Result<LinkInputs> {
    super::unified_native::check_slots(output, Some(target))?;
    stage_imports(&output.imports, &output.native_resolutions, state_root, directory, target)
}

/// Verification and compilation must inspect the same selected symbols,
/// machine headers and provider identities.
pub(super) fn stage_imports(
    imports: &BTreeMap<String, CImport>,
    resolutions: &BTreeMap<String, super::unified_native::ResolvedNativeImport>,
    state_root: Option<&Path>,
    directory: &Path,
    target: native::Target<'_>,
) -> Result<LinkInputs> {
    // A library can have separate static and shared imports. Each group
    // must agree on its selected provider before staging or probing.
    let mut archives = BTreeMap::new();
    let mut providers = BTreeMap::new();
    let mut environment = BTreeMap::new();
    for (key, import) in imports {
        let resolution = resolutions.get(key);
        let (selected, kind) = match import.linkage {
            CImportLinkage::StaticArchive => (&mut archives, "archives"),
            CImportLinkage::SystemLibrary if target == native::MACOS_AARCH64 => {
                (&mut providers, "SDK providers")
            }
            CImportLinkage::SystemLibrary => return Err(ServerError::new(
                "BuildFailed", "system C imports require the macOS aarch64 SDK")),
            CImportLinkage::StagedShared => {
                bind_linux_shared(&mut environment, target, key, import, resolution)?;
                continue;
            }
        };
        if let Some(resolution) = resolution {
            super::unified_native::inventory::recheck_metadata(resolution)?;
            let artifact = SelectedArtifact { path: &resolution.path, identity: &resolution.identity };
            if selected.insert(import.library.as_str(), artifact)
                .is_some_and(|prior| prior.identity != artifact.identity
                    || (import.linkage == CImportLinkage::SystemLibrary && prior.path != artifact.path))
            {
                return Err(ServerError::new("BuildFailed",
                    format!("conflicting selected {kind} for {}", import.library)));
            }
        }
    }
    if target == native::MACOS_AARCH64 {
        return stage_darwin_archives(imports, &archives, &providers, state_root, directory);
    }
    let mut needed = BTreeMap::<_, BTreeMap<_, _>>::new();
    for import in imports.values().filter(|import| import.linkage == CImportLinkage::StaticArchive) {
        needed.entry(import.library.as_str()).or_default()
            .insert(&import.symbol, linked_symbol(import));
    }
    let mut libraries = Vec::new();
    for (name, symbols) in needed {
        let namespace = archive_namespace(name);
        let original = directory.join(format!("provider_{namespace}.a"));
        stage_archive(name, archives.get(name).copied(), state_root, target, &original)?;
        let headers = inspect_archive(
            Command::new("readelf")
                .args(["--file-header", "--syms", "--wide"])
                .arg(&original),
        )?;
        let machines: Vec<_> = headers
            .lines()
            .filter_map(|line| line.trim().strip_prefix("Machine:"))
            .collect();
        // Use the numeric e_ident bytes from the same readelf headers as
        // Machine, avoiding tool-specific names for the GNU OS ABI.
        let mut identifiers = headers.lines()
            .filter_map(|line| line.trim().strip_prefix("Magic:"));
        if identifiers.clone().count() != machines.len() || !identifiers.all(|ident| {
            ident.split_whitespace().nth(7)
                .and_then(|byte| u8::from_str_radix(byte, 16).ok())
                .is_some_and(linux_elf_osabi)
        }) {
            return Err(ServerError::new(
                "BuildFailed", format!("C import archive {name} requires Linux-compatible ELF OS ABI"),
            ));
        }
        if machines.is_empty()
            || machines
                .iter()
                .any(|machine| machine.trim() != "Advanced Micro Devices X86-64")
            || headers.lines().any(|line| {
                let line = line.trim();
                line.strip_prefix("Type:")
                    .is_some_and(|kind| !kind.trim_start().starts_with("REL "))
                    || line
                        .strip_prefix("Class:")
                        .is_some_and(|class| class.trim() != "ELF64")
                    || line
                        .strip_prefix("Data:")
                        .is_some_and(|data| !data.contains("little endian"))
            })
        {
            return Err(ServerError::new(
                "BuildFailed",
                "C import archive requires x86-64 ELF relocatable members",
            ));
        }
        let mut definitions = BTreeMap::<_, Vec<_>>::new();
        for line in headers.lines() {
            let columns: Vec<_> = line.split_whitespace().collect();
            if let [number, _, _, kind, "GLOBAL" | "WEAK", _, section, name, ..] =
                columns.as_slice()
            {
                if number.ends_with(':') && *section != "UND" {
                    definitions
                        .entry(*name)
                        .or_default()
                        .push((*kind, columns[4]));
                }
            }
        }
        let mut rename = String::new();
        // Pull the selected symbols and their archive dependencies before
        // linking Rust. The Rust runtime must not select unrelated members.
        let mut collect = Command::new("ld");
        collect.args(["-m", "elf_x86_64", "-r"]);
        for (symbol, linked) in symbols {
            if definitions.get(symbol.as_str()).map(Vec::as_slice)
                != Some(&[("FUNC", "GLOBAL")][..])
            {
                return Err(ServerError::new(
                    "BuildFailed",
                    format!(
                    "C import archive {name} must define function symbol {symbol} exactly once"
                ),
                ));
            }
            writeln!(rename, "{symbol} {linked}").unwrap();
            collect.arg("-u").arg(linked);
        }
        let mapping = directory.join(format!("provider_{namespace}.symbols"));
        fs::write(&mapping, rename)?;
        let renamed = directory.join(format!("renamed_{namespace}.a"));
        let objcopy = std::env::var_os("OBJCOPY").unwrap_or_else(|| "objcopy".into());
        inspect_archive(
            Command::new(objcopy)
                .arg("--redefine-syms")
                .arg(mapping)
                .arg(original)
                .arg(&renamed),
        )?;
        let members = directory.join(format!("provider_{namespace}.o"));
        inspect_archive(collect.arg(renamed).arg("-o").arg(&members))?;
        // Versioned staging has no authority to select additional archives
        // or a host DSO implicitly. Check the actual extracted member closure.
        if resolutions.values().any(|r| r.library == name && r.linkage == "static" && r.version.is_some()) {
            let undefined = inspect_archive(Command::new("nm").args(["-u", "-P"]).arg(&members))?;
            if !undefined.trim().is_empty() {
                return Err(ServerError::new("BuildFailed",
                    format!("unresolved versioned archive requirements for {name}: {undefined}")));
            }
        }
        let library = format!("llmlang_import_{namespace}");
        let staged = directory.join(format!("lib{library}.a"));
        inspect_archive(Command::new("ar").arg("rcs").arg(staged).arg(members))?;
        libraries.push(library);
    }
    Ok(LinkInputs {
        static_libraries: libraries,
        environment,
    })
}

fn resolve_archive(filename: &str, state_root: Option<&Path>, target: native::Target<'_>) -> Result<PathBuf> {
    let (arch, os) = target;
    let local = state_root.map(|root| {
        root.join("native-libraries").join(format!("{os}-{arch}")).join(filename)
    });
    let configured = std::env::var_os("LIBRARY_PATH");
    let paths = configured.as_ref().into_iter().flat_map(std::env::split_paths)
        .filter(|path| path.is_absolute()).map(|path| path.join(filename));
    if let Some(path) = local.into_iter().chain(paths).find(|path| path.is_file()) {
        return Ok(path);
    }

    // The default C compiler supplies the system archive paths on native Linux.
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) && target == native::LINUX_X86_64 {
        if let Ok(output) = inspect_archive(Command::new("cc").env_remove("LIBRARY_PATH")
            .arg(format!("-print-file-name={filename}"))) {
            let path = PathBuf::from(output.trim());
            if path.is_absolute() && path.is_file() {
                return Ok(path);
            }
        }
    }
    Err(ServerError::new("BuildFailed", format!("missing C import archive {filename} for {os}-{arch}")))
}

fn stage_archive(
    name: &str, selected: Option<SelectedArtifact<'_>>,
    state_root: Option<&Path>, target: native::Target<'_>, original: &Path,
) -> Result<()> {
    let path = match selected {
        Some(archive) => archive.path.to_owned(),
        None => resolve_archive(&format!("lib{name}.a"), state_root, target)?,
    };
    fs::copy(&path, original).map_err(|error| {
        ServerError::new("BuildFailed", format!("cannot read C import archive {}: {error}", path.display()))
    })?;
    // Check the actual staged bytes before any platform-specific rewriting.
    if let Some(archive) = selected {
        if super::verification_runs::file_digest(original)? != archive.identity {
            return Err(ServerError::new("BuildFailed",
                format!("selected C import archive for {name} changed after resolution")));
        }
    }
    let mut magic = Vec::with_capacity(8);
    fs::File::open(original)?.take(8).read_to_end(&mut magic)?;
    if magic != b"!<arch>\n" {
        return Err(ServerError::new(
            "BuildFailed",
            "C import requires a regular static archive",
        ));
    }
    Ok(())
}

#[test]
fn unified_archive_changes_after_resolution_are_terminal() {
    let root = tempfile::tempdir().unwrap();
    let local = root.path().join("native-libraries/linux-x86_64");
    fs::create_dir_all(&local).unwrap();
    let path = root.path().join("selected.a");
    fs::write(&path, b"!<arch>\n").unwrap();
    fs::copy(&path, local.join("libprobe.a")).unwrap();
    let identity = super::verification_runs::file_digest(&path).unwrap();
    let selected = SelectedArtifact { path: &path, identity: &identity };
    fs::write(&path, b"!<arch>\nchanged").unwrap();
    let staged = root.path().join("staged.a");
    let error = stage_archive("probe", Some(selected), Some(root.path()), native::LINUX_X86_64, &staged)
        .unwrap_err();
    assert_eq!(error.code, "BuildFailed");
    assert!(error.message.contains("changed after resolution"), "{error}");

    // Historical imports still use the ordinary lookup order.
    stage_archive("probe", None, Some(root.path()), native::LINUX_X86_64, &staged).unwrap();
    assert_eq!(fs::read(&staged).unwrap(), b"!<arch>\n");
}

fn stage_darwin_archives(
    imports: &BTreeMap<String, CImport>,
    archives: &BTreeMap<&str, SelectedArtifact<'_>>,
    providers: &BTreeMap<&str, SelectedArtifact<'_>>,
    state_root: Option<&Path>,
    directory: &Path,
) -> Result<LinkInputs> {
    let mut needed = BTreeMap::<_, BTreeSet<_>>::new();
    let mut system = BTreeMap::<_, BTreeSet<_>>::new();
    for import in imports.values() {
        let libraries = match import.linkage {
            CImportLinkage::StaticArchive => &mut needed,
            CImportLinkage::SystemLibrary => &mut system,
            CImportLinkage::StagedShared => return Err(ServerError::new(
                "BuildFailed", "staged shared C imports require a native Linux x86-64 GNU build")),
        };
        libraries.entry(import.library.as_str()).or_default().insert(import.symbol.as_str());
    }
    let system_symbols: BTreeSet<_> = system.values().flatten().copied().collect();
    let mut selected = BTreeMap::new();
    for (&name, symbols) in &needed {
        for &symbol in symbols {
            if system_symbols.contains(symbol) || selected.insert(symbol, name).is_some() {
                return Err(ServerError::new("BuildFailed", format!("ambiguous C import symbol {symbol}")));
            }
        }
    }
    let mut staged_imports = LinkInputs::default();
    let mut definitions_by_symbol = BTreeMap::<String, BTreeSet<&str>>::new();
    let mut references = BTreeSet::new();
    for (name, symbols) in needed {
        let namespace = archive_namespace(name);
        let library = format!("llmlang_import_{namespace}");
        let staged = directory.join(format!("lib{library}.a"));
        stage_archive(name, archives.get(name).copied(), state_root, native::MACOS_AARCH64, &staged)?;
        let headers = inspect_archive(Command::new("otool").arg("-hv").arg(&staged))?;
        let mut headers = headers.lines().filter(|line| line.trim_start().starts_with("MH_")).peekable();
        if headers.peek().is_none() || headers.any(|line| {
            let columns: Vec<_> = line.split_ascii_whitespace().collect();
            !matches!(columns.as_slice(), ["MH_MAGIC_64", "ARM64", "ALL", _, "OBJECT", ..])
        }) {
            return Err(ServerError::new("BuildFailed", "C import archive requires arm64 Mach-O relocatable members"));
        }
        let names = inspect_archive(Command::new("nm").args(["-g", "-P"]).arg(&staged))?;
        let mut definitions = BTreeMap::<_, Vec<_>>::new();
        for line in names.lines() {
            let mut columns = line.split_ascii_whitespace();
            let (Some(raw), Some(kind)) = (columns.next(), columns.next()) else { continue };
            if kind.len() != 1 {
                continue;
            }
            if kind == "U" {
                references.insert((name, raw.to_owned()));
                continue;
            }
            definitions_by_symbol.entry(raw.to_owned()).or_default().insert(name);
            if let Some(symbol) = raw.strip_prefix('_') {
                if system_symbols.contains(symbol) || selected.get(symbol).is_some_and(|owner| *owner != name) {
                    return Err(ServerError::new("BuildFailed", format!("C import symbol {symbol} is also defined by archive {name}")));
                }
                definitions.entry(symbol).or_default().push(kind);
            }
        }
        for symbol in symbols {
            if definitions.get(symbol).map(Vec::as_slice) != Some(&["T"][..]) {
                return Err(ServerError::new("BuildFailed", format!(
                    "C import archive {name} must define function symbol {symbol} exactly once"
                )));
            }
        }
        staged_imports.static_libraries.push(library);
    }
    for (consumer, symbol) in references {
        if let Some(provider) = definitions_by_symbol.get(&symbol)
            .and_then(|providers| providers.iter().copied().find(|provider| *provider != consumer))
        {
            return Err(ServerError::new("BuildFailed", format!(
                "C import archive {consumer} references {symbol}, which is also defined by archive {provider}"
            )));
        }
    }
    staged_imports.environment = check_darwin_system_libraries(system, providers, directory)?;
    Ok(staged_imports)
}

fn darwin_library_variable(library: &str) -> String {
    format!("LLMLANG_DARWIN_LIBRARY_{library}")
}

fn darwin_probe_input(
    sdk: &Path, library: &str, selected: Option<SelectedArtifact<'_>>, directory: &Path,
) -> Result<PathBuf> {
    let sdk_library = sdk.join("usr/lib");
    let stub = sdk_library.join(format!("lib{library}.tbd"));
    let dylib = sdk_library.join(format!("lib{library}.dylib"));
    let Some(provider) = selected else {
        return Ok(if stub.is_file() { stub } else { dylib });
    };
    if provider.path != stub && provider.path != dylib {
        return Err(ServerError::new("BuildFailed",
            format!("selected macOS system library {library} is outside the current SDK")));
    }

    // Probe a private copy outside the static linker search path so a
    // later SDK change cannot alter the checked input.
    let probes = directory.join("system_imports");
    fs::create_dir_all(&probes)?;
    let staged = probes.join(provider.path.file_name().expect("checked SDK library path"));
    fs::copy(provider.path, &staged).map_err(|error| {
        ServerError::new("BuildFailed",
            format!("cannot read selected macOS system library {library}: {error}"))
    })?;
    if super::verification_runs::file_digest(&staged)? != provider.identity {
        return Err(ServerError::new("BuildFailed",
            format!("selected macOS system library {library} changed after resolution")));
    }
    Ok(staged)
}

#[test]
fn unified_darwin_probe_uses_only_the_selected_sdk_file() {
    let sdk = tempfile::tempdir().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let root = sdk.path().join("usr/lib");
    fs::create_dir_all(&root).unwrap();
    let stub = root.join("libprobe.tbd");
    let dylib = root.join("libprobe.dylib");
    fs::write(&dylib, b"library").unwrap();
    let digest = super::verification_runs::file_digest(&dylib).unwrap();
    let selected = SelectedArtifact { path: &dylib, identity: &digest };
    let input = |provider| darwin_probe_input(sdk.path(), "probe", provider, directory.path());
    assert_eq!(input(None).unwrap(), dylib);

    // A late stub changes historical lookup only.
    fs::write(&stub, b"stub").unwrap();
    assert_eq!(input(None).unwrap(), stub);
    let staged = input(Some(selected)).unwrap();
    assert_eq!(staged, directory.path().join("system_imports/libprobe.dylib"));
    fs::write(&dylib, b"replacement").unwrap();
    assert_eq!(fs::read(staged).unwrap(), b"library");
    assert_eq!(input(Some(selected)).unwrap_err().code, "BuildFailed");

    // A missing selected stub cannot fall back to a dylib or another SDK.
    let digest = super::verification_runs::file_digest(&stub).unwrap();
    let selected = SelectedArtifact { path: &stub, identity: &digest };
    assert_eq!(fs::read(input(Some(selected)).unwrap()).unwrap(), b"stub");
    let other = tempfile::tempdir().unwrap();
    let error = darwin_probe_input(other.path(), "probe", Some(selected), directory.path()).unwrap_err();
    assert_eq!(error.code, "BuildFailed");
    fs::remove_file(&stub).unwrap();
    assert_eq!(input(None).unwrap(), dylib);
    assert_eq!(input(Some(selected)).unwrap_err().code, "BuildFailed");
}

fn check_darwin_system_libraries(
    libraries: BTreeMap<&str, BTreeSet<&str>>,
    providers: &BTreeMap<&str, SelectedArtifact<'_>>,
    directory: &Path,
) -> Result<BTreeMap<String, String>> {
    if libraries.is_empty() {
        return Ok(BTreeMap::new());
    }
    let sdk = inspect_archive(Command::new("xcrun").args(["--sdk", "macosx", "--show-sdk-path"]))?;
    let sdk = Path::new(sdk.trim());
    let source_path = directory.join("system_import_probe.c");
    let output_path = directory.join("system_import_probe.dylib");
    let mut environment = BTreeMap::new();
    for (library, symbols) in libraries {
        let mut source = String::new();
        for (index, symbol) in symbols.iter().enumerate() {
            writeln!(source, "extern const char probe_{index} __asm__(\"_{symbol}\");").unwrap();
        }
        source.push_str("const void *llmlang_probe[] = {\n");
        for index in 0..symbols.len() {
            writeln!(source, "    &probe_{index},").unwrap();
        }
        source.push_str("};\n");
        fs::write(&source_path, source)?;

        // Link only the requested SDK dylib, so implicitly linked libSystem cannot
        // satisfy a symbol missing from this provider.
        let input = darwin_probe_input(sdk, library, providers.get(library).copied(), directory)?;
        let probe_name = "llmlang-system-import-probe";
        inspect_archive(Command::new("xcrun")
            .args(["--sdk", "macosx", "clang", "-arch", "arm64", "-dynamiclib", "-nostdlib"])
            .arg("-isysroot").arg(sdk)
            .args(["-Wl,-undefined,error,-no_implicit_dylibs", "-install_name", probe_name])
            .arg(&source_path).arg(&input).arg("-o").arg(&output_path))
            .map_err(|error| ServerError::new("BuildFailed", format!(
                "cannot resolve C imports from macOS system library {library}: {error}"
            )))?;
        let dependencies = inspect_archive(Command::new("otool").arg("-L").arg(&output_path))?;
        let mut install_names = dependencies.lines().skip(1)
            .filter_map(|line| line.trim().split_once(" (compatibility version "))
            .map(|(name, _)| name)
            .filter(|name| *name != probe_name);
        let install_name = install_names.next().filter(|name| Path::new(name).is_absolute());
        match (install_name, install_names.next()) {
            (Some(install_name), None) => {
                environment.insert(darwin_library_variable(library), install_name.to_owned());
            }
            _ => return Err(ServerError::new("BuildFailed", format!(
                "cannot identify the install name of macOS system library {library}"
            ))),
        }
    }
    Ok(environment)
}

// EI_OSABI is independent of the ELF class, byte order and machine.
// The GNU/Linux target accepts generic System V and GNU/Linux objects.
pub(super) fn linux_elf_osabi(tag: u8) -> bool {
    matches!(tag, 0 | 3) // ELFOSABI_NONE, ELFOSABI_GNU
}

fn inspect_archive(command: &mut Command) -> Result<String> {
    let tool = command.get_program().to_string_lossy().into_owned();
    let result = command
        .env("LC_ALL", "C")
        .output()
        .map_err(|error| ServerError::new("BuildFailed", format!("{tool}: {error}")))?;
    if !result.status.success() {
        return Err(ServerError::new(
            "BuildFailed",
            format!("{tool}: {}", String::from_utf8_lossy(&result.stderr).trim()),
        ));
    }
    Ok(String::from_utf8_lossy(&result.stdout).into_owned())
}

pub(super) fn check_provider(
    package: &Package,
    function: &Value,
    declaration: &Value,
) -> Result<()> {
    let export = CExport::from_value(&package.manifest, declaration).map_err(validation)?;
    Records::new(package).provider(function, &export).map(drop)
}

pub(super) fn wrap(
    package: &Package,
    exports: &BTreeMap<String, String>,
    declarations: &BTreeMap<String, CExport>,
    output: &mut native::Output,
) -> Result<String> {
    let exact = package.manifest.language_version == EXACT_LAYOUTS_LANGUAGE_VERSION;
    let calling_convention = syn::LitStr::new(
        if exact { "sysv64" } else { "C" },
        proc_macro2::Span::call_site(),
    );
    let mut names = BTreeSet::new();
    let mut records = Records::new(package);
    let mut prototypes = String::new();
    let mut has_pointers = false;
    let mut has_exact_borrows = false;
    let mut has_record_reads = false;
    for (index, (name, implementation)) in exports.iter().enumerate() {
        let declaration = &declarations[name];
        if !names.insert(&declaration.symbol) {
            return Err(validation(format!(
                "duplicate C export symbol {}",
                declaration.symbol
            )));
        }
        let row = &package.tables["functions"][implementation];
        let provider = records.provider(row, declaration)?;
        let signature = provider.signature;
        let mut rust_parameters = Vec::new();
        let mut c_parameters = Vec::new();
        let mut arguments = Vec::new();
        let mut pointer_checks = Vec::new();
        let reads = super::foreign_tail::export_reads(package, implementation, output)?;
        let mut ranges = Vec::new();
        let mut copies = Vec::new();
        for (index, parameter) in signature["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            let argument = format_ident!("arg_{index}");
            let kind = &parameter["type"];
            let record_borrow = exact
                .then(|| llmlang_spg::structure::exact_receiver_type(kind)).flatten()
                .filter(|(_, mode)| *mode != ReceiverMode::Owned);
            if let Some(read) = reads.iter().find(|read| read.parameter == index) {
                let record = native_record::symbol(&read.record);
                let exclusive = read.mode == ReceiverMode::Exclusive;
                let snapshot = format_ident!("snapshot_{index}");
                let mutable = exclusive.then(|| quote!(mut));
                let raw = if exclusive { quote!(*mut #record) } else { quote!(*const #record) };
                let size = read.size;
                let alignment = read.alignment;
                rust_parameters.push(quote!(#argument: #raw));
                arguments.push(quote!(&#mutable #snapshot));
                pointer_checks.push(quote! {
                    const _: () = {
                        assert!(core::mem::size_of::<#record>() as u64 == #size);
                        assert!(core::mem::align_of::<#record>() as u64 == #alignment);
                    };
                    if #argument.is_null() || !#argument.is_aligned() { std::process::abort(); }
                });
                ranges.push(quote!({
                    let start = #argument as usize;
                    let end = start.checked_add(#size as usize).unwrap_or_else(|| std::process::abort());
                    (start, end, #exclusive)
                }));
                copies.push(quote!(let #mutable #snapshot = unsafe { core::ptr::read(#argument) };));
                has_record_reads = true;
                has_pointers = true;
            } else if let Some((hash, mode)) = record_borrow {
                let record = native_record::symbol(hash);
                let exclusive = mode == ReceiverMode::Exclusive;
                let (raw_type, value) = if exclusive {
                    (quote!(*mut #record), quote!(unsafe { &mut *#argument }))
                } else {
                    (quote!(*const #record), quote!(unsafe { &*#argument }))
                };
                rust_parameters.push(quote!(#argument: #raw_type));
                arguments.push(value);
                pointer_checks.push(quote! {
                    if #argument.is_null() || !#argument.is_aligned() {
                        std::process::abort();
                    }
                });
                has_exact_borrows = true;
                has_pointers = true;
            } else {
                let rust_type = native::library_type(&package.manifest.language_version, kind, true)?;
                rust_parameters.push(quote!(#argument: #rust_type));
                arguments.push(quote!(#argument));
            }
            let c_name = declaration.signature.as_ref()
                .and_then(|signature| signature.parameters[index].name())
                .map(str::to_owned)
                .unwrap_or_else(|| argument.to_string());
            c_parameters.push(format!("{} {c_name}", provider.parameters[index]));
        }
        if !ranges.is_empty() {
            pointer_checks.push(quote! {
                let ranges = [#(#ranges),*];
                for (index, &(start, end, exclusive)) in ranges.iter().enumerate() {
                    for &(other, limit, unique) in &ranges[..index] {
                        if (exclusive || unique) && start < limit && other < end {
                            std::process::abort();
                        }
                    }
                }
            });
        }
        let result = &signature["result"];
        let rust_result = native::library_type(&package.manifest.language_version, result, false)?;
        let symbol = &declaration.symbol;
        let wrapper = format_ident!("llmlang_c_adapter_{index}");
        let symbol_id = native::source_symbol(implementation);
        let version = &package.manifest.language_version;
        has_pointers |= llmlang_spg::c_pointer_signature(version, &signature);
        let unsafe_call = native::requires_unsafe_call(version, &signature, row);
        let safety = (unsafe_call || !pointer_checks.is_empty()).then(|| quote!(unsafe));
        let call = if unsafe_call {
            quote!(unsafe { #symbol_id(#(#arguments),*) })
        } else {
            quote!(#symbol_id(#(#arguments),*))
        };
        let body = if provider.checked_scalar {
            quote! {
                match #call {
                    Ok(value) => value,
                    Err(_) => std::process::abort(),
                }
            }
        } else {
            call
        };
        let foreign = output.local_tasks.then(|| {
            quote! {
                let _foreign = __llmlang_local_tasks::enter_foreign();
            }
        });
        output.source.push_str(
            &quote! {
                #[export_name = #symbol]
                pub #safety extern #calling_convention fn #wrapper(#(#rust_parameters),*) -> #rust_result {
                    #foreign
                    #(#pointer_checks)*
                    #(#copies)*
                    #body
                }
            }
            .to_string(),
        );
        let parameters = if c_parameters.is_empty() {
            "void".into()
        } else {
            c_parameters.join(", ")
        };
        writeln!(prototypes, "{} {symbol}({parameters});", provider.result).unwrap();
    }
    // A callback may be an export whose own signature contains only scalar types.
    let explicit_sysv = exact || !records.callbacks.is_empty();
    let mut header = String::new();
    if explicit_sysv {
        header.push_str(SYSV_TARGET);
    }
    header.push_str(HEADER);
    if has_pointers {
        header.push_str("_Static_assert(sizeof(void *) == 8 && _Alignof(void *) == 8, \"LLMLang C pointer ABI mismatch\");\n\n");
    }
    if has_record_reads {
        header.push_str(
            "/* Supply live, initialized, aligned records readable throughout the call.\n\
               Mutable record inputs require exclusive access. Const inputs permit shared reads.\n\
               The adapter copies records before calling C and retains no record address. */\n\n",
        );
    }
    if has_exact_borrows {
        header.push_str(
            "/* Record pointers must be aligned, non-null, and valid for the call.\n\
               Mutable record pointers must not alias other arguments during the call. */\n\n",
        );
    }
    if declarations
        .values()
        .any(|export| export.signature.is_some())
    {
        header.push_str(
            "#include <sys/types.h>\n\
             _Static_assert(sizeof(int) == 4 && _Alignof(int) == 4, \"LLMLang C int ABI mismatch\");\n\
             _Static_assert(sizeof(size_t) == 8 && _Alignof(size_t) == 8 && (size_t)-1 > 0, \"LLMLang C size_t ABI mismatch\");\n\
             _Static_assert(sizeof(ssize_t) == 8 && _Alignof(ssize_t) == 8 && (ssize_t)-1 < 0, \"LLMLang C ssize_t ABI mismatch\");\n\n"
        );
    }
    let c_aliases = declarations
        .values()
        .filter_map(|export| export.signature.as_ref())
        .flat_map(|signature| {
            signature.parameters.iter().filter_map(|parameter| parameter.alias())
                .chain(signature.result)
        });
    if c_aliases.clone().any(|alias| matches!(alias, CTypeAlias::OffT)) {
        header.push_str(
            "_Static_assert(sizeof(off_t) == 8 && _Alignof(off_t) == 8 && (off_t)-1 < 0, \"LLMLang C off_t ABI mismatch\");\n\n"
        );
    }
    if c_aliases.clone().any(|alias| matches!(alias, CTypeAlias::ModeT)) {
        header.push_str(
            "_Static_assert(sizeof(mode_t) == 4 && _Alignof(mode_t) == 4 && (mode_t)-1 > 0, \"LLMLang C mode_t ABI mismatch\");\n\n"
        );
    }
    records.write_header(&mut header)?;
    if explicit_sysv {
        for prototype in prototypes.lines() {
            writeln!(header, "{SYSV_C_ATTRIBUTE}{prototype}").unwrap();
        }
    } else {
        header.push_str(&prototypes);
    }
    if declarations
        .values()
        .any(|declaration| declaration.symbol == ERRNO_SYMBOL)
    {
        header.push_str(
            "\n#define LLMLANG_ERRNO (*llmlang_c_errno_location())\n\
             #ifdef LLMLANG_USE_LIBC_ERRNO\n\
             #undef errno\n\
             #define errno LLMLANG_ERRNO\n\
             #endif\n",
        );
    }
    output.exports = serde_json::json!(declarations
        .iter()
        .map(|(name, export)| (name, &export.symbol))
        .collect::<BTreeMap<_, _>>());
    Ok(header)
}
