//! Private comparison for an already refused whole-pair caller. The generated
//! items never enter the publication, build or native executable paths.
use super::{
    hash, native, pinned_native_import, pinned_package_requirement, publication, validation,
    Package, Program, RequiredPins, Result, Server,
};
use crate::{
    changes::application_abi, dependent_syscall, native_resource::affine::checked_release,
    read_prefix::native_transfer::check_wrapper,
};
use llmlang_spg::canonical_ast::file_transfer::Mode;
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, File, Ident, Item, ItemFn};

const VERSION: &str = "e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d";
const BUILTIN: &str = "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc";
const RAW: &str = "7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037";
const ROLES: [&str; 3] = ["syscalls.read", "syscalls.write", "syscalls.close"];

pub(super) fn requirements(package: &Package) -> Result<Value> {
    let mut refs = json!({"version":pinned_native_import(package,"syscalls")?.version});
    for role in ROLES {
        refs[role] = json!(pinned_package_requirement(package, "syscalls", role)?);
    }
    Ok(refs)
}

fn unique<'a>(file: &'a File, name: &str) -> Result<&'a ItemFn> {
    let mut items = file.items.iter().filter_map(|item| match item {
        Item::Fn(f) if f.sig.ident == name => Some(f),
        _ => None,
    });
    let first = items
        .next()
        .ok_or_else(|| validation("missing emitted function"))?;
    if items.next().is_some() {
        return Err(validation("ambiguous emitted function"));
    }
    Ok(first)
}

fn same(actual: &ItemFn, expected: &ItemFn) -> Result<()> {
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "different ABI lowering for {}",
            actual.sig.ident
        )));
    }
    Ok(())
}

// Check the actual source selected by native_output. In particular a
// readonly/nomem/pure option or an unlisted clobber is a mismatch.
fn trap(file: &File) -> Result<[&ItemFn; 3]> {
    let raw = native::source_symbol(RAW);
    let entry = unique(file, &raw.to_string())?;
    let invoke = unique(file, "invoke_syscall")?;
    let asm = unique(file, "raw_syscall")?;
    same(
        entry,
        &parse_quote! {
            unsafe fn #raw(number: Usize,arg0: Usize,arg1: Usize,arg2: Usize,arg3: Usize,arg4: Usize,arg5: Usize)->i64{
                (unsafe{invoke_syscall(number,[arg0,arg1,arg2,arg3,arg4,arg5])}) as i64
            }
        },
    )?;
    same(
        invoke,
        &parse_quote! {
            #[cfg(all(target_os="linux",target_arch="x86_64"))]
            unsafe fn invoke_syscall(number: Usize, words:[Usize;6])->AbiResult{
                if matches!(number,15|58|335){return -38;}
                unsafe{raw_syscall(number,words)}
            }
        },
    )?;
    same(
        asm,
        &parse_quote! {
            #[cfg(all(target_os="linux",target_arch="x86_64"))]
            unsafe fn raw_syscall(number:usize,args:[usize;6])->isize{
                let mut result=number as isize;
                unsafe{asm!("syscall",inlateout("rax") result,
                    in("rdi") args[0],in("rsi") args[1],in("rdx") args[2],
                    in("r10") args[3],in("r8") args[4],in("r9") args[5],
                    lateout("rcx") _,lateout("r11") _,options(nostack),);}
                result
            }
        },
    )?;
    Ok([entry, invoke, asm])
}

// Only these two checked tail grammars can introduce address adaptations.
// Both take a whole typed exclusive reference, never a raw numeric address.
fn wrapper(role: &str, signature: &str, source: &str) -> Result<(Value, ItemFn)> {
    let bad = || validation("invalid whole-loan wrapper");
    let plan = application_abi::project(role, signature, source).ok_or_else(bad)?;
    let words = plan["words"].as_array().ok_or_else(bad)?;
    let number = u16::try_from(words[0].as_u64().ok_or_else(bad)?).map_err(validation)?;
    let mut args = Vec::<syn::Expr>::new();
    let mut parameters = Vec::<syn::FnArg>::new();
    for word in &words[1..] {
        if word == 0 {
            args.push(parse_quote!(0usize));
            continue;
        }
        let name =
            syn::parse_str::<Ident>(word[0].as_str().ok_or_else(bad)?).map_err(validation)?;
        let (ty, value): (syn::Type, syn::Expr) = match (number, word[1].as_str(), word[2].as_str())
        {
            (293, Some("MutPtr<I32>"), Some("require_valid_address")) => (
                parse_quote!(&mut [i32; 2]),
                parse_quote!(core::ptr::from_mut(#name) as usize),
            ),
            (7, Some("MutPtr<pollfd>"), Some("require_valid_address")) => (
                parse_quote!(&mut PollFrame),
                parse_quote!(core::ptr::from_mut(#name) as usize),
            ),
            (_, Some("I32"), Some("sign_extend_i32")) => {
                (parse_quote!(i32), parse_quote!(#name as isize as usize))
            }
            (7, Some("U32"), Some("zero_extend_u32")) => {
                (parse_quote!(u32), parse_quote!(#name as usize))
            }
            _ => return Err(bad()),
        };
        parameters.push(parse_quote!(#name:#ty));
        args.push(value);
    }
    let ident = syn::parse_str::<Ident>(role).map_err(validation)?;
    let raw = native::source_symbol(RAW);
    let item = parse_quote! {
        unsafe fn #ident(#(#parameters),*)->i64{
            unsafe{#raw(#number as usize,#(#args),*)}
        }
    };
    check_wrapper_item(number, &item)?;
    Ok((plan, item))
}

fn check_wrapper_item(number: u16, item: &ItemFn) -> Result<()> {
    let raw = native::source_symbol(RAW);
    let expected = match number {
        293 => parse_quote! {
            unsafe fn pipe2(fildes:&mut [i32;2],flags:i32)->i64{
                unsafe{#raw(293u16 as usize,core::ptr::from_mut(fildes) as usize,
                    flags as isize as usize,0usize,0usize,0usize,0usize)}
            }
        },
        7 => parse_quote! {
            unsafe fn poll(ufds:&mut PollFrame,nfds:u32,timeout_msecs:i32)->i64{
                unsafe{#raw(7u16 as usize,core::ptr::from_mut(ufds) as usize,
                    nfds as usize,timeout_msecs as isize as usize,0usize,0usize,0usize)}
            }
        },
        _ => return Err(validation("unexpected application syscall number")),
    };
    same(item, &expected)
}

// Model the D success arm with two private non-Copy values. Only the
// complete comparison calls issue. It has no safe entry point. The premise
// includes authentic issuance; zero alone does not prove that premise.
fn caller([read, write, close]: [Ident; 3]) -> File {
    parse_quote! {
        #[repr(C)]
        struct PollFrame{fd:i32,events:i16,revents:i16}
        const _:()={
            assert!(core::mem::size_of::<[i32;2]>()==8);
            assert!(core::mem::align_of::<[i32;2]>()==4);
            assert!(core::mem::size_of::<PollFrame>()==8);
            assert!(core::mem::align_of::<PollFrame>()==4);
            assert!(core::mem::offset_of!(PollFrame,fd)==0);
            assert!(core::mem::offset_of!(PollFrame,events)==4);
            assert!(core::mem::offset_of!(PollFrame,revents)==6);
        };
        mod owners {
            use super::*;
            struct Reader(i32);
            struct Writer(i32);
            unsafe fn issue()->Option<(Reader,Writer)>{
                let mut fds=[-1i32;2];
                if unsafe{pipe2(&mut fds,524288)}!=0{return None;}
                let [reader,writer]=fds;
                if reader<0 || writer<0 || reader==writer{return None;}
                Some((Reader(reader),Writer(writer)))
            }
            unsafe fn exchange(reader:&Reader,writer:&Writer)->bool{
                let mut entry=PollFrame{fd:reader.0,events:1,revents:0};
                let mut byte=[0u8;1];
                (unsafe{poll(&mut entry,1,10)})==0
                    && matches!(#write(writer.0 as u32,b"x",1),Ok(1))
                    && {entry.revents=0;unsafe{poll(&mut entry,1,1000)}}==1
                    && entry.revents&1!=0
                    && matches!(#read(reader.0 as u32,&mut byte,1),Ok(1))
                    && byte[0]==b'x'
            }
            fn finish(Reader(reader):Reader,Writer(writer):Writer)->bool{
                let output=#close(writer as u32);
                let input=#close(reader as u32);
                matches!(output,Ok(0)) && matches!(input,Ok(0))
            }
            pub(super) unsafe fn run()->i32{
                let Some((reader,writer))=(unsafe{issue()}) else{return 1;};
                let passed=unsafe{exchange(&reader,&writer)};
                let closed=finish(reader,writer);
                if passed && closed {0}else{1}
            }
        }
    }
}

fn comparison(file: &File, symbols: [Ident; 3]) -> Result<(Value, String)> {
    let (pipe_plan, pipe) = wrapper(
        "pipe2",
        "(fildes: MutPtr<I32>, flags: I32) -> I64",
        "{ builtin::syscall(293, fildes, flags) }",
    )?;
    let (poll_plan, poll) = wrapper(
        "poll",
        "(ufds: MutPtr<pollfd>, nfds: U32, timeout_msecs: I32) -> I64",
        "{ builtin::syscall(7, ufds, nfds, timeout_msecs) }",
    )?;
    let runtime = trap(file)?;
    let [read, write, close] = symbols.each_ref().map(|s| unique(file, &s.to_string()));
    let (read, write, close) = (read?, write?, close?);
    let checks = [
        check_wrapper(Mode::Read, &read.block, RAW)?,
        check_wrapper(Mode::Write, &write.block, RAW)?,
        checked_release::check_close_status(&close.block, RAW)?,
    ];
    let body = caller(symbols);
    // The comparison unit is closed over just these private functions.
    // Only the separately checked runtime contains assembly. No link or
    // deployment, callbacks, user imports or externally supplied code.
    let source = quote! {
        #![no_std]
        #![allow(dead_code)]
        use core::arch::asm;
        type Usize=usize;
        type AbiResult=isize;
        pub enum LlmlangError { ArithmeticOverflow,DivisionByZero,InvalidInput }
        #(#runtime)*
        #read #write #close
        #pipe #poll #body
    }
    .to_string();
    let facts = json!({"wrappers":[pipe_plan,poll_plan],"selected_body_checks":checks,
        "comparison_hash":hash(&("llmlang-private-pipe-rust/v1",&source))?,
        "primitive_runtime_hash":hash(&("llmlang-private-pipe-trap/v1",quote!(#(#runtime)*).to_string()))?,
        "wrapper_items":[pipe.to_token_stream().to_string(),poll.to_token_stream().to_string()]});
    Ok((facts, source))
}

#[path = "pipe_lowering/root.rs"]
mod root;

pub(super) fn review(server: &Server, owner: &Program, report: &Value, operations: &Value) -> Result<(Value, Value)> {
    let package = owner.package();
    let requirements = requirements(&package)?;
    let memory = &report["pipe_memory"];
    let source = &report["linux_frame"]["source_hash"];
    if requirements != report["pipe_requirements"]
        || requirements["version"] != VERSION
        || source != &memory["query"]["source_hash"]
        || source != &report["descriptor_ownership"]["source_hash"]
        || report["descriptor_ownership"]["conditional_paths"] != 21
        || &super::pipe_memory::review(&report["linux_frame"])? != memory
    {
        return Err(validation("changed pipe frame or requirement"));
    }
    let slot = pinned_native_import(&package, "syscalls")?;
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins
        .select(server, owner, &slot)?
        .ok_or_else(|| validation("missing selected syscalls"))?;
    let provider_package = provider.package();
    let builtin = pinned_native_import(&provider_package, "builtin")?;
    pins.path.push(provider.name.clone());
    let (_, primitive) = pins
        .select(server, provider, &builtin)?
        .ok_or_else(|| validation("missing selected primitive"))?;
    let reference = pinned_package_requirement(&provider_package, "builtin", "builtin.syscall")?;
    let edge = dependent_syscall::resolve_builtin(primitive, &reference)?;
    if Server::unified_version_hash(provider)? != VERSION
        || Server::unified_version_hash(primitive)? != BUILTIN
        || edge.callee_impl_hash != RAW
    {
        return Err(validation("wrong current pipe primitive"));
    }
    let target = native::LINUX_X86_64;
    let mut linked = server.validate(provider)?;
    let output = server.native_output(provider, &mut linked, target)?;
    if output.executable
        || !output.imports.is_empty()
        || !output.calls.get(RAW).is_some_and(|calls| calls.is_empty())
    {
        return Err(validation("unexpected native primitive closure"));
    }
    let mut selected = json!({});
    let mut symbols = Vec::new();
    for role in ROLES {
        let required = pinned_package_requirement(&package, "syscalls", role)?;
        let binding = publication::select_package_binding(provider, &required, role, target)?;
        let implementation = binding.implementation_hash;
        let actual = binding.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
        let symbol = native::source_symbol(implementation);
        if binding.interface_hash != required.required_interface_hash
            || actual.interface.required_contract_hash != required.required_contract_hash
            || provider.tables["functions"][implementation]["function_signature_hash"]
                != required.function_signature_hash
            || output.exports[role] != symbol.to_string()
            || !output
                .calls
                .get(implementation)
                .is_some_and(|calls| calls.len() == 1 && calls.contains(&edge))
        {
            return Err(validation("changed selected pipe transfer or cleanup"));
        }
        selected[role] = json!({"implementation":implementation,"binding":actual});
        symbols.push(symbol);
    }
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let (facts, unit) = comparison(
        &file,
        symbols
            .try_into()
            .map_err(|_| validation("incomplete pipe graph"))?,
    )?;
    let query = json!({"status":"PRIVATE_COMPARISON","requirements":requirements,"target":target,
        "caller_source_hash":source,"memory_query":memory["query_hash"],"ownership":report["descriptor_ownership"],
        "primitive":edge,"selected":selected,"native_source":facts,
        "explicit_syscalls_in_comparison":[0,1,3,7,293],"process_restart_exclusion_checked":false,
        "kernel_memory":"ASSUMED","dispatch_result_effects_approved":true,
        "conditional_dispatch":{
            "status":"ASSUMED","scope":"ADR-059/0006","kernel":"adc218676eef25575469234709c2d87185ca223a",
            "abi":"native-x86_64-linux-LP64","noninterposed_final_return_only":true,
            "errno":[-4095,-1],"error_output":"discard","requires_exclusive_table_and_loans":true,
            "requires_process_restart_exclusion":true,
            "pipe2":{"number":293,"flags":524288,"pair":"initialized-I32x2",
                "zero":["fresh_blocking_cloexec_reader","fresh_blocking_cloexec_writer"],
                "errno_installs":[],"effects":["allocate_descriptor","create_pipe","modify_user_buffer"]},
            "poll":{"number":7,"nfds":1,"fd":"live_reader","events":1,"revents_in":0,
                "timeouts_ms":[10,1000],"zero":"zero_revents","one":"nonzero_revents",
                "ownership_change":false,"effects":["modify_user_buffer","suspend_calling_thread"]}
        },
        "selected_dispatch_providers":[],"dispatch_preconditions_established":false,
        "native_binary_verified":false,"application_admitted":false});
    let lowering = json!({"query_hash":hash(&("llmlang-pipe-lowering/v1",&query))?,"query":query});
    let root = root::review(server, owner, provider, operations, &lowering, &unit)
        .unwrap_or_else(|e|json!({"status":"REJECTED","message":e.message}));
    Ok((lowering, root))
}

#[cfg(test)]
#[path = "pipe_lowering/tests.rs"]
mod tests;
