//! Check the ordinary Linux bootstrap command path and its storage window.

pub mod dispatch;

use super::DirectCall;
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use syn::{parse_quote, Block};

use super::empty_length_contract as EMPTY;

/// The v1 dispatch encoding implied these two byte literals. They are
/// command arguments compared as data, never selected projector calls.
pub(super) fn v1_markers() -> [String; 2] {
    [String::new(), String::new()]
}

pub(super) fn check_markers(markers: &[String; 2]) -> Result<()> {
    for marker in markers {
        crate::check_hash(marker)?;
    }
    if markers[0] == markers[1] {
        return Err(invalid("duplicate portable command marker"));
    }
    Ok(())
}

/// Read the two command literals from the stripped launcher. The complete
/// template comparison below fixes the operands, operators and positions.
pub(super) fn portable_markers(block: &Block) -> Result<[String; 2]> {
    use syn::{Expr, Lit, Pat, Stmt};
    fn initializer<'a>(block: &'a Block, name: &str) -> Result<&'a Expr> {
        block.stmts.iter().find_map(|stmt| {
            let Stmt::Local(local) = stmt else { return None };
            let Pat::Ident(pat) = &local.pat else { return None };
            (pat.ident == name).then_some(local.init.as_ref()?.expr.as_ref())
        }).ok_or_else(|| invalid("missing launcher command initializer"))
    }
    let bad = || invalid("expected two portable command markers");
    let Expr::If(output) = initializer(block, "output")? else { return Err(bad()) };
    let Expr::Binary(leaf) = initializer(&output.then_branch, "portable_leaf")? else { return Err(bad()) };
    let Expr::Paren(group) = leaf.right.as_ref() else { return Err(bad()) };
    let Expr::Binary(pair) = group.expr.as_ref() else { return Err(bad()) };
    let literal = |expr: &Expr| -> Result<String> {
        let Expr::Binary(test) = expr else { return Err(bad()) };
        let Expr::Lit(lit) = test.right.as_ref() else { return Err(bad()) };
        let Lit::ByteStr(bytes) = &lit.lit else { return Err(bad()) };
        String::from_utf8(bytes.value()).map_err(|_| bad())
    };
    let markers = [literal(&pair.left)?, literal(&pair.right)?];
    check_markers(&markers)?;
    Ok(markers)
}

/// Match the stock source using the ordinary Linux word type spelling.
pub fn check_ordinary_source(parsed: &Block, vectors: [&str; 2]) -> Result<()> {
    command_projectors(parsed, vectors).map(|_| ())
}

/// Return the source pins only after checking the complete historical
/// continuation. The preflight report does not admit or execute these calls.
pub fn command_projectors(parsed: &Block, vectors: [&str; 2]) -> Result<[DirectCall; 6]> {
    let calls = historical_calls(parsed)?;
    check_source(parsed, &format_ident!("USize"), LinkForm::Historical(vectors, &calls), COMMAND_WINDOW)?;
    Ok(calls)
}

fn historical_calls(parsed: &Block) -> Result<[DirectCall; 6]> {
    use syn::visit_mut::{self, VisitMut};

    struct Calls(Vec<Result<DirectCall>>);
    impl VisitMut for Calls {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if matches!(&*call.func, syn::Expr::Path(p) if p.qself.is_none() && p.path.is_ident("call")) {
                self.0.push(DirectCall::from_literal_args(call));
            }
            visit_mut::visit_expr_call_mut(self, call);
        }
    }

    let mut sites = Calls(Vec::new());
    sites.visit_block_mut(&mut parsed.clone());
    let calls = sites.0.into_iter().collect::<Result<Vec<_>>>()?;
    // The short and long row branches must select the very same edge.
    let [combined, guard, row, span, short, helper, project] = calls.as_slice() else {
        return Err(invalid("wrong number of historical projector sites"));
    };
    let refs = [combined, guard, row, span, helper, project];
    let mut seen = std::collections::BTreeSet::new();
    if row != short || refs.iter().any(|pin| {
        pin.required_contract_hash != EMPTY() || !seen.insert(&pin.impl_hash)
    }) {
        return Err(invalid("inconsistent historical projector references"));
    }
    Ok(refs.map(Clone::clone))
}

pub const LINK_BYTES: u64 = 512;
pub const LINK_WIDTH: u64 = 64;
pub const COMMAND_WINDOW: u64 = 98_305;
/// A 128 KiB framed row plus one sentinel byte for the full-buffer exit.
pub const LARGE_COMMAND_WINDOW: u64 = 131_073;
/// A 192 KiB bootstrap source frame plus a full-buffer sentinel.
pub const OWNED_COMMAND_WINDOW: u64 = 196_609;
/// A 256 KiB compiler frame plus a full-buffer sentinel.
pub const FLOW_COMMAND_WINDOW: u64 = 262_145;

pub(super) fn use_flow_command_window(block: &mut Block) -> Result<()> {
    check_ordinary_launch_source(block)?;
    let old = proc_macro2::Literal::u64_unsuffixed(OWNED_COMMAND_WINDOW);
    let new = proc_macro2::Literal::u64_unsuffixed(FLOW_COMMAND_WINDOW);
    let stock_buffer: syn::Stmt = parse_quote!(let mut buffer = [0_u8; #old];);
    let stock_limit: syn::Stmt = parse_quote! {
        let limit: USize = match mode { 11 => #old, 9 | 10 => 16385, 7 => 12289, 6 | 8 => 8193, _ => 1285 };
    };
    let mut buffer = false;
    let mut limit = false;
    for statement in &mut block.stmts {
        if statement.to_token_stream().to_string() == stock_buffer.to_token_stream().to_string() {
            *statement = parse_quote!(let mut buffer = [0_u8; #new];);
            buffer = true;
        } else if statement.to_token_stream().to_string() == stock_limit.to_token_stream().to_string() {
            *statement = parse_quote! {
                let limit: USize = match mode { 11 => #new, 9 | 10 => 16385, 7 => 12289, 6 | 8 => 8193, _ => 1285 };
            };
            limit = true;
        }
    }
    if !buffer || !limit { return Err(invalid("flow launcher requires the checked owned receive prefix")); }
    Ok(())
}

pub(super) fn use_owned_command_window(block: &mut Block) {
    let limit = proc_macro2::Literal::u64_unsuffixed(OWNED_COMMAND_WINDOW);
    block.stmts[3] = parse_quote!(let mut buffer = [0_u8; #limit];);
    block.stmts[4] = parse_quote! {
        let limit: USize = match mode { 11 => #limit, 9 | 10 => 16385, 7 => 12289, 6 | 8 => 8193, _ => 1285 };
    };
}

/// Match the modern command continuation with owned stack storage and named calls.
pub fn check_ordinary_bounded_source(parsed: &Block) -> Result<()> {
    check_source(parsed, &format_ident!("USize"), LinkForm::Bounded, COMMAND_WINDOW)
}

pub fn check_ordinary_launch_source(parsed: &Block) -> Result<()> {
    ordinary_launch_window(parsed).map(|_| ())
}

pub fn ordinary_launch_window(parsed: &Block) -> Result<u64> {
    let mut parsed = parsed.clone();
    let flow = super::bootstrap_callable::take(&mut parsed)?.is_some_and(|branch| branch.flow.is_some() || branch.vector.is_some() || branch.owner.is_some() || branch.hosted.is_some());
    let profile = super::bootstrap_source_tokens::take(&mut parsed)?;
    let owned = super::owned_linux_projection::split(&mut parsed)?;
    let word = format_ident!("USize");
    if flow && profile.is_some() {
        check_source(&parsed, &word, LinkForm::CallerOwned, FLOW_COMMAND_WINDOW)?;
        return Ok(FLOW_COMMAND_WINDOW);
    }
    if check_source(&parsed, &word, LinkForm::CallerOwned, COMMAND_WINDOW).is_ok() {
        return Ok(COMMAND_WINDOW);
    }
    let large = check_source(&parsed, &word, LinkForm::CallerOwned, LARGE_COMMAND_WINDOW);
    if large.is_ok() {
        return Ok(LARGE_COMMAND_WINDOW);
    }
    if owned.is_empty() && profile.is_none() {
        return large.map(|()| LARGE_COMMAND_WINDOW);
    }
    check_source(&parsed, &word, LinkForm::CallerOwned, OWNED_COMMAND_WINDOW)?;
    Ok(OWNED_COMMAND_WINDOW)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LinkForm<'a> { Historical([&'a str; 2], &'a [DirectCall; 6]), Bounded, CallerOwned }

/// Read the scoped I/O operands after the argument dispatch and local frame.
/// Optional callable branches precede the dispatch and are checked separately.
pub fn source_io(block: &Block) -> Result<[String; 4]> {
    let main = block.stmts.iter().position(|stmt| matches!(stmt, syn::Stmt::Local(_)))
        .ok_or_else(|| invalid("missing launcher dispatch"))?;
    super::ordinary_run_frame::io_operands(block.stmts[main..].get(2..)
        .ok_or_else(|| invalid("missing launcher frame"))?)
        .ok_or_else(|| invalid("invalid launcher I/O operands"))
}

/// A receive-only proposal may lack a command continuation.
pub fn receive_paths(prefix: &[syn::Stmt]) -> Result<[String; 2]> {
    let receive = prefix.get(..6).ok_or_else(|| invalid("missing launcher receive prefix"))?;
    let paths = crate::named_function_text::scoped_operands(receive)
        .ok_or_else(|| invalid("missing launcher receive operands"))?;
    let (slot, _) = paths[0].split_once('.')
        .ok_or_else(|| invalid("invalid launcher acquisition"))?;
    super::ordinary_run_frame::check_paths(slot, paths.each_ref().map(String::as_str))?;
    Ok(paths)
}

/// Read the frame operand from the exit-status conversion. The caller
/// must also check the complete mode guard and resolve the local binding.
pub fn frame_operand(stmt: &syn::Stmt, owner: &str) -> Result<String> {
    use syn::{Expr, Stmt};
    let invalid_site = || invalid("missing local launcher frame operand");
    let Stmt::Expr(Expr::If(branch), _) = stmt else { return Err(invalid_site()) };
    let [Stmt::Expr(Expr::Return(ret), _)] = branch.then_branch.stmts.as_slice()
        else { return Err(invalid_site()) };
    let Some(Expr::Cast(cast)) = ret.expr.as_deref() else { return Err(invalid_site()) };
    let Expr::Call(call) = cast.expr.as_ref() else { return Err(invalid_site()) };
    let Expr::Path(path) = call.func.as_ref() else { return Err(invalid_site()) };
    super::package_call::qualified_path(path)
        .filter(|name| call.args.is_empty() && name.rsplit_once('.').is_some_and(|(scope, _)| scope == owner))
        .ok_or_else(invalid_site)
}

/// Extract local calls only in the output initializer. Preserve the two
/// applications of the row projector as separate sites until they agree.
/// This returns candidate operands, never an admission verdict.
fn command_operands(block: &Block, owner: &str, caller_owned: bool) -> Result<(Option<String>, [String; 6])> {
    use syn::visit_mut::{self, VisitMut};
    struct Calls<'a> { owner: &'a str, paths: Vec<String> }
    impl VisitMut for Calls<'_> {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if let syn::Expr::Path(path) = call.func.as_ref() {
                if let Some(name) = super::package_call::qualified_path(path) {
                    if name.rsplit_once('.').is_some_and(|(scope, _)| scope == self.owner) {
                        self.paths.push(name);
                    }
                }
            }
            visit_mut::visit_expr_call_mut(self, call)
        }
    }
    let bad = || invalid("missing or inconsistent local launcher command operands");
    let Some(syn::Stmt::Local(output)) = block.stmts.iter().rev().nth(3) else { return Err(bad()) };
    let mut calls = Calls { owner, paths: Vec::new() };
    calls.visit_local_mut(&mut output.clone());
    let (guard, paths) = match calls.paths.as_slice() {
        [a, b, row, d, short, guard, e, f] if caller_owned && row == short =>
            (Some(guard.clone()), [a, b, row, d, e, f]),
        [a, b, row, d, short, e, f] if !caller_owned && row == short =>
            (None, [a, b, row, d, e, f]),
        _ => return Err(bad()),
    };
    Ok((guard, paths.map(Clone::clone)))
}

pub fn bounded_commands(block: &Block, owner: &str) -> Result<[String; 6]> {
    Ok(command_operands(block, owner, false)?.1)
}

pub(super) fn local_paths(block: &Block) -> Result<[String; 8]> {
    let owner = super::ordinary_run_frame::source_owner(block)?;
    let frame = frame_operand(block.stmts.get(1).ok_or_else(|| invalid("missing frame guard"))?, &owner)?;
    let (guard, [a, b, c, d, e, f]) = command_operands(block, &owner, true)?;
    let names = [frame, guard.ok_or_else(|| invalid("missing launcher guard"))?, a, b, c, d, e, f];
    super::ordinary_run_frame::check_paths(&owner, names.each_ref().map(String::as_str))?;
    Ok(names)
}

/// Extract the initial reservation from a size accumulator. The source
/// replay below checks its uses, guards, and the allocation receiving it.
pub(super) fn reservation_base(block: &Block) -> Result<u64> {
    use syn::{visit_mut::{self, VisitMut}, Expr, Lit, Pat, Type};
    #[derive(Default)]
    struct Bases(Vec<u64>);
    impl VisitMut for Bases {
        fn visit_local_mut(&mut self, local: &mut syn::Local) {
            if let (Pat::Type(typed), Some(init)) = (&local.pat, &local.init) {
                if matches!(typed.pat.as_ref(), Pat::Ident(p) if p.mutability.is_some())
                    && matches!(typed.ty.as_ref(), Type::Path(t) if t.path.is_ident("USize"))
                {
                    if let Expr::Lit(syn::ExprLit { lit: Lit::Int(n), .. }) = init.expr.as_ref() {
                        if let Ok(value) = n.base10_parse::<u64>() {
                            if value >= super::byte_renderer_source::reserved::MAX_ADDITIONAL {
                                self.0.push(value);
                            }
                        }
                    }
                }
            }
            visit_mut::visit_local_mut(self, local);
        }
    }
    let mut bases = Bases::default();
    bases.visit_block_mut(&mut block.clone());
    match bases.0.as_slice() {
        [base] if *base <= i64::MAX as u64 => Ok(*base),
        _ => Err(invalid("missing, ambiguous or overflowing output reservation")),
    }
}

fn check_source(parsed: &Block, word: &syn::Ident, form: LinkForm<'_>, window: u64) -> Result<()> {
    let [stdin, read, stdout, send] = source_io(parsed)?.each_ref()
        .map(|name| super::ordinary_run_frame::slot_path(name));
    let (stdin, read, stdout, send) = (stdin?, read?, stdout?, send?);
    let owner = super::ordinary_run_frame::source_owner(parsed)?;
    let frame = frame_operand(parsed.stmts.get(1).ok_or_else(|| invalid("missing launcher frame"))?, &owner)?;
    let frame = super::ordinary_run_frame::slot_path(&frame)?;
    let (guard_path, commands) = match form {
        LinkForm::Historical(..) => (None, None),
        _ => {
            let (guard, paths) = command_operands(parsed, &owner, form == LinkForm::CallerOwned)?;
            super::ordinary_run_frame::check_paths(&owner, paths.each_ref().map(String::as_str))?;
            (guard, Some(paths))
        }
    };
    let bounded = !matches!(form, LinkForm::Historical(..));
    let (outcome,error)=super::ordinary_run_frame::source_results(parsed)
        .ok_or_else(||invalid("missing launcher read results"))?;
    let outcome=format_ident!("Constant_{}",outcome);
    let error=format_ident!("Constant_{}",error);
    let markers = if form == LinkForm::CallerOwned {
        portable_markers(parsed)?
    } else {
        v1_markers()
    };
    let [portable_field, portable_join] = markers.map(|marker|
        syn::LitByteStr::new(marker.as_bytes(), proc_macro2::Span::call_site()));
    let width = proc_macro2::Literal::u64_unsuffixed(LINK_WIDTH);
    let capacity = proc_macro2::Literal::u64_unsuffixed(LINK_BYTES);
    let window = proc_macro2::Literal::u64_unsuffixed(window);
    let (storage, append, links) = if bounded {
        (quote::quote! { let mut links = [0_u8; #capacity]; let mut written: #word = 0; },
         quote::quote! {
             let mut offset: #word = 0;
             while offset < #width {
                 links[written + offset] = pin[offset];
                 offset += 1;
             }
             written += #width;
         }, quote::quote! { &links[..written] })
    } else {
        let LinkForm::Historical([copy, extend], _) = form else { unreachable!() };
        let copy = super::ordinary_run_frame::slot_path(copy)?;
        let extend = super::ordinary_run_frame::slot_path(extend)?;
        (quote::quote! { let mut links = #copy(b""); },
         quote::quote! { #extend(links, pin); }, quote::quote! { &links[..] })
    };
    let operands = [
        quote::quote! { bytes, &args[1][..], &args[2][..], &args[3][..], #links, mode == 11 || portable_leaf },
        quote::quote! { bytes, &args[1][..], &args[2][..], &args[3][..], #links },
        quote::quote! { bytes, &args[1][..], &args[2][..], &args[3][..], source_mode, #links },
        quote::quote! { &projected[..], &args[1][..], &args[2][..] },
        if form == LinkForm::CallerOwned {
            quote::quote! { &projected[..], implementation, contract, &mut owner }
        } else { quote::quote! { &projected[..], &args[1][..], &args[2][..] } },
        quote::quote! { bytes },
        quote::quote! { bytes, &args[1][..], &args[2][..], &args[3][..], 0_u8, b"" },
    ];
    let empty = EMPTY();
    let [combined, guard, row, span, helper, project_call, row_short] =
        [2, 3, 4, 5, 6, 7, 4].into_iter().zip(operands).map(|(role, args)| -> Result<_> {
            if let LinkForm::Historical(_, archived) = form {
                let pin = &archived[role - 2].impl_hash;
                Ok(quote::quote!(call(#pin, #empty, #args)))
            } else {
                let names = commands.as_ref().ok_or_else(|| invalid("missing command operands"))?;
                let path = super::ordinary_run_frame::slot_path(&names[role - 2])?;
                Ok(quote::quote!(#path(#args)))
            }
        }).collect::<Result<Vec<_>>>()?.try_into()
        .map_err(|_| invalid("wrong number of stock launcher call sites"))?;
    let helper = match form {
        LinkForm::CallerOwned => {
            let validator = super::ordinary_run_frame::slot_path(
                guard_path.as_deref().ok_or_else(|| invalid("missing local launcher validator"))?)?;
            let minimum = proc_macro2::Literal::u64_unsuffixed(reservation_base(parsed)?);
            quote::quote!({
                if !#validator(&projected[..], no_callee) { return 1; }
                let implementation = &args[1][..];
                let contract = &args[2][..];
                let limit: USize = 9223372036854775807;
                let mut needed: USize = #minimum;
                if slice::len(implementation) > limit - needed { return 2; }
                needed += slice::len(implementation);
                if slice::len(contract) > limit - needed { return 2; }
                needed += slice::len(contract);
                let reservation: Option<Allocation<U8>> = allocation::try_values(needed);
                let mut owner = match reservation { Some(owner) => owner, None => return 2 };
                let status = #helper;
                if status != 0 { return status as I32; }
                allocation::into_values(owner)
            })
        }
        LinkForm::Bounded => quote::quote! {
            match #helper { Ok(owner) => allocation::into_values(owner), Err(status) => return status as I32, }
        },
        LinkForm::Historical(..) => helper,
    };
    let table = dispatch::Dispatch::ordinary(parsed)?;
    if form != LinkForm::CallerOwned && table != dispatch::Dispatch::v1() {
        return Err(invalid("changed archived bootstrap argument dispatch"));
    }
    let dispatch = &parsed.stmts[0];
    let expected: Block = parse_quote!({
        #dispatch
        if mode == 0 { return #frame() as I32; }
        let mut input = match #stdin() { Ok(file) => file, Err(_) => return 2, };
        let mut buffer = [0_u8; #window];
        let limit: #word = match mode { 11 => #window, 9 | 10 => 16385, 7 => 12289, 6 | 8 => 8193, _ => 1285 };
        let mut used: #word = 0;
        loop {
            match #read(&mut input, &mut buffer[used..limit]) {
                Ok(#outcome::Bytes(count)) => {
                    used += count as #word;
                    if used == limit { return 1; }
                }
                Ok(#outcome::Eof) => break,
                Err(#error::Interrupted) => continue,
                _ => return 2,
            }
        }
        let bytes = &buffer[..used];
        let no_callee = 255_u8;
        let output = if mode >= 4 {
            #storage
            let mut argument: #word = 4;
            let argc = slice::len(args);
            while argument < argc {
                let pin = &args[argument][..];
                if slice::len(pin) != #width { return 1; }
                #append
                argument += 1;
            }
            let source_mode = match mode { 8 => 4_u8, 7 => 3_u8, 6 => 2_u8, _ => 1_u8 };
            let portable_leaf = mode == 9 && (&args[1][..] == #portable_field || &args[1][..] == #portable_join);
            let projected = if mode == 10 || mode == 11 || portable_leaf {
                #combined
            } else if mode == 9 {
                #guard
            } else {
                #row
            };
            if mode == 5 {
                #span
            } else {
                projected
            }
        } else if mode == 2 || mode == 3 {
            let projected = #row_short;
            if mode == 3 {
                #helper
            } else {
                projected
            }
        } else {
            #project_call
        };
        if slice::len(&output[..]) == 0 { return 1; }
        let mut stdout = match #stdout() { Ok(file) => file, Err(_) => return 2, };
        match #send(&mut stdout, &output[..]) {
            Ok(()) => 0,
            Err(_) => 2,
        }
    });
    if parsed.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived bootstrap launcher source"));
    }
    Ok(())
}

#[test]
fn historical_projectors_follow_literal_edges_in_source_order() {
    let source = |pins: &[String], contract: &str| -> Block {
        parse_quote!({
            vendor::call("ignored");
            #(call(#pins, #contract, input);)*
        })
    };
    let mut pins = [31, 7, 21, 13, 21, 9, 2].map(|id| format!("{id:064x}"));
    let block = source(&pins, EMPTY());
    let refs = historical_calls(&block).unwrap();
    assert_eq!(refs.map(|pin| pin.impl_hash), [0, 1, 2, 3, 5, 6].map(|i| pins[i].clone()));
    // Extracting valid references does not establish the launcher's control flow.
    assert!(command_projectors(&block, ["other.copy", "other.extend"]).is_err());
    assert!(historical_calls(&source(&pins[..6], EMPTY())).is_err());
    assert!(historical_calls(&source(&pins, &"e".repeat(64))).is_err());
    pins[4] = "a".repeat(64);
    assert!(historical_calls(&source(&pins, EMPTY())).is_err());
    pins[2] = pins[4].clone();
    assert_eq!(historical_calls(&source(&pins, EMPTY())).unwrap()[2].impl_hash, pins[2]);
    pins[6] = pins[0].clone();
    assert!(historical_calls(&source(&pins, EMPTY())).is_err());
    pins[6] = "not-a-digest".into();
    assert!(historical_calls(&source(&pins, EMPTY())).is_err());
}
