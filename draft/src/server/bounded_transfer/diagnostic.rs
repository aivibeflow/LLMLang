//! Conditional diagnostic consumption after a checked negative transfer.
//! No authority over the process's descriptors, no write-success guarantee.
use super::*;
use crate::byte_output::{self, Operation};
use syn::{Ident, Pat};

fn invalid() -> ServerError {
    validation("expected a guarded bounded diagnostic and exact initialized stderr prefix")
}

fn local(statement: &Stmt) -> Result<(&Ident, &Expr)> {
    let Stmt::Local(local) = statement else {
        return Err(invalid());
    };
    let Pat::Ident(binding) = &local.pat else {
        return Err(invalid());
    };
    Ok((
        &binding.ident,
        &local.init.as_ref().ok_or_else(invalid)?.expr,
    ))
}

// Recover local operands from the caller. Match the complete def-use chain,
// including signed guard before negation, loan end, range and discarded status.
fn consumer(error: &Ident, statement: &Stmt, sites: &Transfer) -> Result<(usize, String)> {
    let Stmt::Expr(Expr::If(branch), _) = statement else {
        return Err(invalid());
    };
    let [buffer, count, write] = branch.then_branch.stmts.as_slice() else {
        return Err(invalid());
    };
    let (dst, initializer) = local(buffer)?;
    let (used, formatter) = local(count)?;
    let Expr::Call(invocation) = formatter else {
        return Err(invalid());
    };
    let Expr::Path(function) = invocation.func.as_ref() else {
        return Err(invalid());
    };
    let path = &function.path;
    let callee = crate::sequence_proof::direct_callee(invocation, 2).map_err(|_| invalid())?;
    if path.segments.len() < 2 || callee == native::SLICE_LEN {
        return Err(invalid());
    }
    let role = callee.replace("::", ".");
    let output = &sites.output_path;
    if role == sites.input || role == sites.output {
        return Err(invalid());
    }
    if used == dst || used == error || dst == error {
        return Err(invalid());
    }
    let Expr::Repeat(array) = initializer else {
        return Err(invalid());
    };
    let capacity = zeroed_capacity(array)?;
    // The guard may spell its bound differently from the allocation.
    // Compare their values, then replay the operators and operands below.
    let Stmt::Expr(Expr::If(write), _) = write else { return Err(invalid()) };
    let Expr::Binary(and) = &*write.cond else { return Err(invalid()) };
    let Expr::Binary(bound) = &*and.right else { return Err(invalid()) };
    let Expr::Lit(limit) = &*bound.right else { return Err(invalid()) };
    let syn::Lit::Int(literal) = &limit.lit else { return Err(invalid()) };
    if !literal.suffix().is_empty() || literal.base10_parse::<usize>().ok() != Some(capacity) {
        return Err(invalid());
    }
    let expected: Block = parse_quote!({
        if #error >= -4095 && #error < 0 {
            let mut #dst = #array;
            let #used = #path(-#error, &mut #dst);
            if #used > 0 && #used <= #literal {
                unsafe { #output(2, &#dst[..#used], #used) };
            }
        }
    });
    if !same(std::slice::from_ref(statement), &expected) {
        return Err(invalid());
    }
    Ok((capacity, role))
}

pub(super) fn tail(stmts: &[Stmt], sites: &Transfer) -> Result<(usize, String)> {
    let [_, _, transfer, diagnostic, exit] = stmts else {
        return Err(invalid());
    };
    let expected: Block = parse_quote!({
        return 1;
    });
    if !same(std::slice::from_ref(exit), &expected) {
        return Err(invalid());
    }
    consumer(local(transfer)?.0, diagnostic, sites)
}

/// Resolve the source in the proposed import table and again in the
/// workspace. A rejected change set must not borrow another formatter's proof.
pub(super) fn requirement(
    package: &Package,
    role: &str,
) -> Result<(llmlang_spg::canonical_ast::PackageCall, String)> {
    crate::changes::qualified_package_requirement(package, role, invalid)?.ok_or_else(invalid)
}

pub(super) fn replay(
    server: &Server,
    owner: &Program,
    transfer: &Value,
    staged: Value,
) -> Result<Value> {
    let providers = &transfer["providers"];
    if providers["status"] != "CHECKED_CONDITIONAL" || !providers["query_hash"].is_string() {
        return Err(validation("missing checked transfer"));
    }
    let package = owner.package();
    let op = Operation::Errno;
    let target = native::LINUX_X86_64;
    let capacity =
        usize::try_from(staged["capacity"].as_u64().ok_or_else(invalid)?).map_err(validation)?;
    let role = staged["role"].as_str().ok_or_else(invalid)?;
    let (required, version) = requirement(&package, role)?;
    if staged["selected"] != json!([required, version]) || required.package_slot == owner.name {
        return Err(invalid());
    }
    let slot = pinned_native_import(&package, &required.package_slot)?;
    llmlang_spg::resolve_function_signature(
        &package.manifest,
        &required.function_signature_hash,
        op.prototype(),
    )
    .map_err(validation)?;
    byte_output::check_contract(&package, op, &required.required_contract_hash, target)?;
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins
        .select(server, owner, &slot)?
        .ok_or_else(|| validation("missing diagnostic provider"))?;
    let selected = publication::select_package_binding(
        provider,
        &required,
        &required.qualified_interface,
        target,
    )?;
    let row = &provider.tables["functions"][selected.implementation_hash];
    if selected.interface_hash != required.required_interface_hash
        || row["provided_contract_hash"] != required.required_contract_hash
        || row["function_signature_hash"] != required.function_signature_hash
    {
        return Err(invalid());
    }
    let selected_package = provider.package();
    byte_output::check(&selected_package, row, op)?;
    byte_output::intrinsics(&selected_package, &Server::native_catalog(provider)?, op)?;

    // replay() established [-4095,-1] on both negative edges. The positive
    // magnitude uses one to four decimal digits, no sign and no terminator.
    let body = op.body();
    let segments = &body["body"]["segments"];
    let fixed = segments[0].as_array().ok_or_else(invalid)?.len()
        + segments[3].as_array().ok_or_else(invalid)?.len();
    let max = fixed + 4095usize.to_string().len();
    if capacity < max || capacity > 256 {
        return Err(validation(
            "diagnostic exceeds the checked local array bounds",
        ));
    }
    let mut facts = json!({
        "status":"CHECKED_CONDITIONAL","application_admitted":false,
        "transfer_query":providers["query_hash"],"target":target,
        "requirement":required,"implementation":selected.implementation_hash,
        "provider":provider.publication_inputs()?,"body_hash":row["body_hash"],
        "conditions_hash":hash(&byte_output::conditions(op))?,
        "errno_range":[1,4095],"used_range":[fixed+1,max],"capacity":capacity,
        "descriptor":2,"write":"single initialized prefix, result discarded",
        "requires":["checked formatter contract","valid stderr write rights","live local array"],
    });
    facts["query_hash"] = json!(hash(&("llmlang-bounded-diagnostic/v1", &facts))?);
    Ok(facts)
}

#[test]
fn formatter_loan_is_bound_to_the_checked_call() -> Result<()> {
    let sites = Transfer { capacity: 379, input: "devices.receive".into(),
        output: "devices.transmit".into(), output_path: parse_quote!(devices::transmit) };
    let block: Block = parse_quote!({
        let error = -1;
        if error >= -4095 && error < 0 {
            let mut message = [0u8; 64];
            let used = vendor::errors::render(-error, &mut message);
            if used > 0 && used <= 64 {
                unsafe { devices::transmit(2, &message[..used], used) };
            }
        }
    });
    let (capacity, role) = consumer(
        local(&block.stmts[0])?.0,
        &block.stmts[1],
        &sites,
    )?;
    assert_eq!((capacity, role.as_str()), (64, "vendor.errors.render"));
    let locals = launch::collect(&block, &role, &sites);
    assert_eq!(locals["calls"][0]["role"], role);
    assert_eq!(locals["calls"][0]["loan"], "exclusive");
    assert!(launch::collect(&block, "vendor.errors.different", &sites).is_null());

    let source = block.to_token_stream().to_string();
    let check = |body: &Block| consumer(
        local(&body.stmts[0])?.0,
        &body.stmts[1],
        &sites,
    );
    let wrong_sink: Block = syn::parse_str(&source.replace("transmit", "write")).map_err(validation)?;
    assert!(check(&wrong_sink).is_err());
    assert!(launch::collect(&wrong_sink, &role, &sites).is_null());
    let changed = source.replace("0u8", r"b'\0'").replace("<= 64", "<= 0x40");
    assert!(changed.contains("0x40"));
    let equivalent: Block = syn::parse_str(&changed).map_err(validation)?;
    assert_eq!(check(&equivalent)?, (capacity, role.clone()));
    assert_eq!(launch::collect(&equivalent, &role, &sites), locals);
    for fill in ["1u8", "0i8", "unknown()", "256u8"] {
        let bad: Block = syn::parse_str(&source.replace("0u8", fill)).map_err(validation)?;
        assert!(check(&bad).is_err());
        assert!(launch::collect(&bad, &role, &sites).is_null());
    }
    for limit in ["65", "64u8", "bound()"] {
        let bad = changed.replace("0x40", limit);
        assert!(check(&syn::parse_str(&bad).map_err(validation)?).is_err());
    }

    let transfer = json!({"providers":{"status":"CHECKED_CONDITIONAL","query_hash":"transfer",
        "calls":{"devices.transmit":{"implementation":"write",
            "correspondence":{"conditional_transfer":{"requires_writable_buffer":false}}}}}});
    let mut checked = json!({"status":"CHECKED_CONDITIONAL","capacity":capacity,"transfer_query":"transfer",
        "requirement":{"qualified_interface":role}});
    let pending = launch::replay(&transfer, &checked, locals.clone())?;
    assert_eq!(pending["status"], "BLOCKED");
    assert_eq!(pending["application_admitted"], false);
    assert_eq!(pending["missing_launch_loans"][0]["descriptor"], 2);
    checked["requirement"]["qualified_interface"] = json!("vendor.errors.different");
    assert!(launch::replay(&transfer, &checked, locals).is_err());
    Ok(())
}
