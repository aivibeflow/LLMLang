//! Private comparison for an already refused whole-pair caller. The generated
//! items never enter the publication, build or native executable paths.
use super::{
    hash, native, pinned_native_import, pinned_package_requirement, publication, validation,
    Package, Program, RequiredPins, Result, Server,
};
use crate::{
    changes::application_abi, dependent_syscall, native_resource::affine::checked_release,
    read_prefix::native_transfer::wrapper_hash,
};
use llmlang_spg::canonical_ast::file_transfer::Mode;
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, File, Ident, Item, ItemFn};

use crate::syscall_contracts::{
    descriptor_owner, descriptor_version, primitive_implementation, primitive_owner, primitive_version,
};

// The private caller needs one exclusive transfer, one shared transfer and
// one release. Declaration lookup is separate from binding and proof checks.
fn required_operations() -> Result<[(u16, &'static str); 3]> {
    use crate::syscall_contracts::DescriptorUse;
    use llmlang_spg::canonical_ast::BorrowRole;
    Ok([
        DescriptorUse::transfer(BorrowRole::Exclusive).operation().map_err(validation)?,
        DescriptorUse::transfer(BorrowRole::Shared).operation().map_err(validation)?,
        DescriptorUse::RELEASE.operation().map_err(validation)?,
    ])
}

fn interfaces() -> Result<[String; 3]> {
    let [read, write, close] = required_operations()?
        .map(|(_, role)| llmlang_spg::linux_review::interface(role).map_err(validation));
    Ok([read?, write?, close?])
}

pub(super) fn requirements(package: &Package) -> Result<Value> {
    let mut refs = json!({"version":pinned_native_import(package,descriptor_owner()?)?.version});
    for role in &interfaces()? {
        refs[role] = json!(pinned_package_requirement(package, descriptor_owner()?, role)?);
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
    let raw = native::source_symbol(primitive_implementation()?);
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

/// Lower a whole initialized frame in the private comparison unit.
fn wrapper(plan: &Value) -> Result<ItemFn> {
    let bad = || validation("invalid whole-loan wrapper");
    let role = plan["role"].as_str().ok_or_else(bad)?;
    let words = plan["words"].as_array().filter(|w| w.len() == 7).ok_or_else(bad)?;
    let number = u16::try_from(words[0].as_u64().ok_or_else(bad)?).map_err(validation)?;
    use application_abi::WholeFrame;
    let frame = application_abi::checked_frame(plan).ok_or_else(bad)?;
    let mut args = Vec::<syn::Expr>::new();
    let mut parameters = Vec::<syn::FnArg>::new();
    for word in &words[1..] {
        if word == 0 {
            args.push(parse_quote!(0usize));
            continue;
        }
        let name =
            syn::parse_str::<Ident>(word[0].as_str().ok_or_else(bad)?).map_err(validation)?;
        let (ty, value): (syn::Type, syn::Expr) = match (frame, word[1].as_str(), word[2].as_str())
        {
            (WholeFrame::DescriptorPair, Some("MutPtr<I32>"), Some("require_valid_address")) => (
                parse_quote!(&mut [i32; 2]),
                parse_quote!(core::ptr::from_mut(#name) as usize),
            ),
            (WholeFrame::PollEntry, Some("MutPtr<pollfd>"), Some("require_valid_address")) => (
                parse_quote!(&mut PollFrame),
                parse_quote!(core::ptr::from_mut(#name) as usize),
            ),
            (_, Some("I32"), Some("sign_extend_i32")) => {
                (parse_quote!(i32), parse_quote!(#name as isize as usize))
            }
            (_, Some("U32"), Some("zero_extend_u32")) => {
                (parse_quote!(u32), parse_quote!(#name as usize))
            }
            _ => return Err(bad()),
        };
        parameters.push(parse_quote!(#name:#ty));
        args.push(value);
    }
    let ident = syn::parse_str::<Ident>(role).map_err(validation)?;
    let raw = native::source_symbol(primitive_implementation()?);
    let item = parse_quote! {
        unsafe fn #ident(#(#parameters),*)->i64{
            unsafe{#raw(#number as usize,#(#args),*)}
        }
    };
    check_wrapper_item(plan, &item)?;
    Ok(item)
}

/// Decode the closed comparison independently of the lowering loop. Check
/// the exact declared places, extension widths, primitive and all padding.
fn check_wrapper_item(plan: &Value, item: &ItemFn) -> Result<()> {
    use application_abi::WholeFrame;
    use syn::{Expr, Stmt};
    let bad = || validation("changed whole-loan wrapper operands");
    let words = plan["words"].as_array().filter(|w| w.len() == 7).ok_or_else(bad)?;
    let number = u16::try_from(words[0].as_u64().ok_or_else(bad)?).map_err(validation)?;
    let frame = application_abi::checked_frame(plan).ok_or_else(bad)?;
    let role = syn::parse_str::<Ident>(plan["role"].as_str().ok_or_else(bad)?).map_err(validation)?;
    let [Stmt::Expr(Expr::Unsafe(boundary), None)] = item.block.stmts.as_slice() else {
        return Err(bad());
    };
    let [Stmt::Expr(Expr::Call(call), None)] = boundary.block.stmts.as_slice() else {
        return Err(bad());
    };
    let raw = native::source_symbol(primitive_implementation()?);
    if !item.attrs.is_empty() || !matches!(item.vis, syn::Visibility::Inherited)
        || !boundary.attrs.is_empty() || !call.attrs.is_empty()
        || call.func.to_token_stream().to_string() != raw.to_string()
        || call.args.len() != words.len() || call.args.trailing_punct()
    {
        return Err(bad());
    }
    let mut params = Vec::new();
    for (slot, (word, actual)) in words.iter().zip(&call.args).enumerate() {
        let expected = if slot == 0 {
            quote!(#number as usize)
        } else if word == 0 {
            quote!(0usize)
        } else {
            if slot != params.len() + 1 {
                return Err(bad());
            }
            let name = syn::parse_str::<Ident>(word[0].as_str().ok_or_else(bad)?).map_err(validation)?;
            let (ty, expression) = match (slot, word[1].as_str()) {
                (1, Some("MutPtr<I32>")) if frame == WholeFrame::DescriptorPair =>
                    (quote!(&mut [i32; 2]), quote!(core::ptr::from_mut(#name) as usize)),
                (1, Some("MutPtr<pollfd>")) if frame == WholeFrame::PollEntry =>
                    (quote!(&mut PollFrame), quote!(core::ptr::from_mut(#name) as usize)),
                (2..=6, Some("I32")) => (quote!(i32), quote!(#name as isize as usize)),
                (2..=6, Some("U32")) => (quote!(u32), quote!(#name as usize)),
                _ => return Err(bad()),
            };
            params.push(quote!(#name: #ty));
            expression
        };
        if actual.to_token_stream().to_string() != expected.to_string() {
            return Err(bad());
        }
    }
    let signature = quote!(unsafe fn #role(#(#params),*) -> i64);
    if params.is_empty() || item.sig.to_token_stream().to_string() != signature.to_string() {
        return Err(bad());
    }
    Ok(())
}

// Model the D success arm with two private non-Copy values. Only the
// complete comparison calls issue. It has no safe entry point. The premise
// includes authentic issuance; zero alone does not prove that premise.
fn caller(
    [read, write, close]: [Ident; 3],
    [issue_pair, wait_reader]: [&Ident; 2],
    [flags, count, before, after, events, initial]: [syn::LitInt; 6],
) -> File {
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
                if unsafe{#issue_pair(&mut fds,#flags)}!=0{return None;}
                let [reader,writer]=fds;
                if reader<0 || writer<0 || reader==writer{return None;}
                Some((Reader(reader),Writer(writer)))
            }
            unsafe fn exchange(reader:&Reader,writer:&Writer)->bool{
                let mut entry=PollFrame{fd:reader.0,events:#events,revents:#initial};
                let mut byte=[0u8;1];
                (unsafe{#wait_reader(&mut entry,#count,#before)})==0
                    && matches!(#write(writer.0 as u32,b"x",1),Ok(1))
                    && {entry.revents=#initial;unsafe{#wait_reader(&mut entry,#count,#after)}}==1
                    && entry.revents&#events!=0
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

type ProviderPlans = [crate::scoped_emission::Projection; 3];

fn providers(package: &Package, selected: &Value) -> Result<ProviderPlans> {
    let [reader, writer, release] = interfaces()?;
    let [(_, input), (_, output), _] = required_operations()?;
    let row = |interface: &str| {
        selected[interface]["implementation"].as_str()
            .and_then(|id| package.tables["functions"].get(id))
            .ok_or_else(|| validation("missing provider in pipe closure"))
    };
    let primitive = primitive_implementation()?;
    Ok([
        crate::scoped_emission::projection(package, row(&reader)?, input, primitive)?,
        crate::scoped_emission::projection(package, row(&writer)?, output, primitive)?,
        crate::scoped_emission::release_projection(package, row(&release)?, &release, primitive)?,
    ])
}

struct Comparison {
    facts: Value,
    unit: String,
    dispatch: Value,
    syscalls: std::collections::BTreeSet<u16>,
    missing: [&'static str; 2],
}

fn comparison(file: &File, symbols: [Ident; 3], providers: &ProviderPlans) -> Result<Comparison> {
    use application_abi::{comparison_operation, WholeUse};
    if !llmlang_spg::primitive::authorized_owner(primitive_owner()?) {
        return Err(validation("missing primitive authority for pipe comparison"));
    }
    let plan = |role| application_abi::comparison_plan(role)
        .ok_or_else(|| validation("missing or ambiguous whole-frame contract"));
    let pair = comparison_operation(WholeUse::AcquireBlockingPair)?;
    let wait = comparison_operation(WholeUse::WaitForReader)?;
    let pipe_plan = plan(pair.name)?;
    let poll_plan = plan(wait.name)?;
    let pipe = wrapper(&pipe_plan)?;
    let poll = wrapper(&poll_plan)?;
    let runtime = trap(file)?;
    let [read, write, close] = symbols.each_ref().map(|s| unique(file, &s.to_string()));
    let (read, write, close) = (read?, write?, close?);
    providers[0].check_item(read)?;
    providers[1].check_item(write)?;
    providers[2].check_item(close)?;
    let checks = [
        wrapper_hash(Mode::Read, &read.block, primitive_implementation()?)?,
        wrapper_hash(Mode::Write, &write.block, primitive_implementation()?)?,
        checked_release::close_status_hash(&close.block, primitive_implementation()?)?,
    ];
    // ADR-059 fixes the order of observations. Bind the same guards to
    // the private calls and the conditional report. The freestanding
    // review independently pins the resulting unit before root approval.
    let bad = || validation("incompatible private dispatch guards");
    let ([options], [extent, timeout], [(1, _, events), (2, _, initial)]) =
        (pair.scalars, wait.scalars, wait.fields) else { return Err(bad()) };
    let ([flags], [count], [before, after]) =
        (options.allowed, extent.allowed, timeout.allowed) else { return Err(bad()) };
    let operands = [*flags, *count, *before, *after, i32::from(*events), i32::from(*initial)];
    if !pair.fields.is_empty() || operands.iter().any(|value| *value < 0) {
        return Err(bad());
    }
    let body = caller(
        symbols, [&pipe.sig.ident, &poll.sig.ident],
        operands.map(|value| syn::LitInt::new(&value.to_string(), proc_macro2::Span::call_site())),
    );
    let mut syscalls = std::collections::BTreeSet::from(required_operations()?.map(|(n, _)| n));
    if syscalls.len() != providers.len() || !syscalls.insert(pair.number) || !syscalls.insert(wait.number) {
        return Err(validation("overlapping private syscall declarations"));
    }
    let dispatch = json!({
            "status":"ASSUMED","scope":"ADR-059/0006","kernel":"adc218676eef25575469234709c2d87185ca223a",
            "abi":"native-x86_64-linux-LP64","noninterposed_final_return_only":true,
            "errno":[-4095,-1],"error_output":"discard","requires_exclusive_table_and_loans":true,
            "requires_process_restart_exclusion":true,
            (pair.name):{"number":pair.number,"flags":flags,"pair":"initialized-I32x2",
                "zero":["fresh_blocking_cloexec_reader","fresh_blocking_cloexec_writer"],
                "errno_installs":[],"effects":pair.effects},
            (wait.name):{"number":wait.number,"nfds":count,"fd":"live_reader","events":events,"revents_in":initial,
                "timeouts_ms":[before,after],"zero":"zero_revents","one":"nonzero_revents",
                "ownership_change":false,"effects":wait.effects}
        });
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
    Ok(Comparison { facts, unit: source, dispatch, syscalls, missing: [pair.name, wait.name] })
}

#[path = "pipe_lowering/root.rs"]
mod root;

pub(super) fn review(server: &Server, owner: &Program, report: &Value, operations: &Value) -> Result<(Value, Value)> {
    let package = owner.package();
    let requirements = requirements(&package)?;
    let memory = &report["pipe_memory"];
    let source = &report["linux_frame"]["source_hash"];
    let body = crate::changes::proposed_body(operations, |text| Ok(source == &super::source_hash(text)?))?;
    if requirements != report["pipe_requirements"]
        || requirements["version"] != descriptor_version()?
        || source != &memory["query"]["source_hash"]
        || source != &report["descriptor_ownership"]["source_hash"]
        || report["descriptor_ownership"]["conditional_paths"] != 21
        || &super::pipe_memory::review(&report["linux_frame"], &body)? != memory
    {
        return Err(validation("changed pipe frame or requirement"));
    }
    let slot = pinned_native_import(&package, descriptor_owner()?)?;
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins
        .select(server, owner, &slot)?
        .ok_or_else(|| validation("missing selected syscalls"))?;
    let provider_package = provider.package();
    let builtin = pinned_native_import(&provider_package, primitive_owner()?)?;
    pins.path.push(provider.name.clone());
    let (_, primitive) = pins
        .select(server, provider, &builtin)?
        .ok_or_else(|| validation("missing selected primitive"))?;
    let reference = crate::syscall_contracts::primitive_reference()?;
    if pinned_package_requirement(&provider_package, primitive_owner()?, &reference.qualified_interface)? != reference {
        return Err(validation("changed pipe primitive requirement"));
    }
    let edge = dependent_syscall::resolve_builtin(primitive, &reference)?;
    if Server::unified_version_hash(provider)? != descriptor_version()?
        || Server::unified_version_hash(primitive)? != primitive_version()?
        || edge.callee_impl_hash != primitive_implementation()?
    {
        return Err(validation("wrong current pipe primitive"));
    }
    let target = native::LINUX_X86_64;
    let mut linked = server.validate(provider)?;
    let output = server.native_output(provider, &mut linked, target)?;
    if output.executable
        || !output.imports.is_empty()
        || !output.calls.get(primitive_implementation()?).is_some_and(|calls| calls.is_empty())
    {
        return Err(validation("unexpected native primitive closure"));
    }
    let mut selected = json!({});
    let mut symbols = Vec::new();
    for (role, (_, operation)) in interfaces()?.iter().zip(required_operations()?) {
        let required = pinned_package_requirement(&package, descriptor_owner()?, role)?;
        crate::syscall_contracts::check_descriptor(provider, &required, operation)?;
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
    let comparison = comparison(
        &file,
        symbols
            .try_into()
            .map_err(|_| validation("incomplete pipe graph"))?,
        &providers(&provider_package, &selected)?,
    )?;
    let query = json!({"status":"PRIVATE_COMPARISON","requirements":requirements,"target":target,
        "caller_source_hash":source,"memory_query":memory["query_hash"],"ownership":report["descriptor_ownership"],
        "primitive":edge,"selected":selected,"native_source":comparison.facts,
        "explicit_syscalls_in_comparison":comparison.syscalls,"process_restart_exclusion_checked":false,
        "kernel_memory":"ASSUMED","dispatch_result_effects_approved":true,
        "conditional_dispatch":comparison.dispatch,
        "selected_dispatch_providers":[],"dispatch_preconditions_established":false,
        "native_binary_verified":false,"application_admitted":false});
    let lowering = json!({"query_hash":hash(&("llmlang-pipe-lowering/v1",&query))?,"query":query});
    let root = root::review(server, owner, provider, operations, &lowering, &comparison)
        .unwrap_or_else(|e|json!({"status":"REJECTED","message":e.message}));
    Ok((lowering, root))
}

#[cfg(test)]
#[path = "pipe_lowering/tests.rs"]
mod tests;
