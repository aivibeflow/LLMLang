//! Recheck the closed, typed decimal consumers against exact selected
//! arithmetic, sequence and File bindings before linking their call sites.
use super::{
    changes, native, native_resource::stdio_shape, obligations::ResolvedCall, publication,
    read_prefix, unified_resolution::RequiredPins, validation, Program, Result, Server,
};
use llmlang_spg::canonical_ast::{
    file_acquisition::FileAcquisition,
    stdio_entry::{Numeric, StdioEntry},
};
use llmlang_spg::unified_imports::{self, ImportType};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Expr, ItemFn,
};

const PRIOR_STDLIB: &str = "18fbccda0a2f4c223144aa50397f0948d90263590afcaa12afe0af97680c2438";
const STDLIB: &str = "7bbedcb422bac0b005a549133916fd2369bf7778b1efdeec80e34120adf05314";

pub(super) fn link(
    server: &Server,
    owner: &Program,
    provider: &Program,
    entry: &StdioEntry,
    profile: &Numeric,
    calls: &mut Vec<ResolvedCall>,
    evidence: &mut Value,
) -> Result<ItemFn> {
    let target = native::LINUX_X86_64;
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let import =
        unified_imports::resolve_import(&imports, &profile.helper, ImportType::NativePackage)
            .map_err(validation)?;
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, helper) = pins
        .select(server, owner, import)?
        .ok_or_else(|| validation("missing numeric helper pin"))?;
    let helper_inputs = helper.publication_inputs()?;
    let expected = match profile.helper.as_str() {
        "balance_ops" => "a14da9b7fd12483eda671351ac7acda8740f37743bd2685490cfc9d8fa015335",
        "calculator_ops" => "dce4c6f401954ae19e2b16194fedf9f0f64a190fc51625f932a7fe6c6ed1f737",
        _ => return Err(validation("unknown helper selection")),
    };
    // Both exact publications select the same File providers. The selected
    // binding and ownership evidence below still depend on the actual graph.
    let file_graphs = [
        "e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d",
        "d314db903912958e9b19e98dc370d886a0fa6dab5123d2788029ccd971e772e1",
    ].map(|syscalls| json!({
        "builtin:native_package":"6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc",
        "syscalls:native_package":syscalls,
    }));
    if helper_inputs["version_hash"] != expected
        || helper_inputs["imports"] != json!({})
        || import.version.is_none()
        || match evidence["stdlib"]["version_hash"].as_str() {
            Some(PRIOR_STDLIB) => !file_graphs.contains(&evidence["stdlib"]["imports"]),
            Some(STDLIB) => evidence["stdlib"]["imports"] != file_graphs[0],
            _ => true,
        }
    {
        return Err(validation(
            "numeric consumer requires the checked arithmetic and File graphs",
        ));
    }
    let package = owner.package();
    let mut proofs = BTreeMap::new();
    let catalog = Server::native_catalog(owner)?;
    let stdlib = provider.package();
    for reference in &profile.extra {
        changes::exact_package_requirement_admission(&package)(reference).map_err(validation)?;
        let (selected_owner, inputs) = if reference.package_slot == "stdlib" {
            (provider, &evidence["stdlib"])
        } else if reference.package_slot == profile.helper {
            (helper, &helper_inputs)
        } else {
            return Err(validation("unexpected numeric import"));
        };
        let name = &reference.qualified_interface;
        let selected =
            publication::select_package_binding(selected_owner, reference, name, target)?;
        let id = selected.implementation_hash;
        let row = &selected_owner.tables["functions"][id];
        if selected.interface_hash != reference.required_interface_hash
            || row["provided_contract_hash"] != reference.required_contract_hash
        {
            return Err(validation(
                "numeric provider interface or contract mismatch",
            ));
        }
        let call = ResolvedCall {
            callee_impl_hash: id.into(),
            required_contract_hash: reference.required_contract_hash.clone(),
            binding: Some(selected.resolved_dependent_binding(target, inputs)?),
        };
        let mut proof = json!({"implementation":id,"binding":call.binding});
        if name == "stdlib.io.stderr" || name == "stdlib.io.stdin" {
            let file = FileAcquisition::from_body(&row["canonical_body"]).map_err(validation)?;
            if file.record_impl_hash != evidence["file"]
                || file.standard_descriptor != if name == "stdlib.io.stderr" { 2 } else { 0 }
            {
                return Err(validation("wrong stdio descriptor or File type"));
            }
            let acquired = stdio_shape::replay_acquisition(server, provider, &stdlib, id, row)?;
            proof["catalog_digest"] = json!(acquired.descriptor_catalog);
            proof["ownership_query_hash"] = json!(acquired.ownership_query_hash);
            proof["cleanup"] = json!(acquired.cleanup);
        } else if name == "stdlib.io.read" {
            let read = read_prefix::replay_staged(server, provider, id, row)?;
            proof["catalog_digest"] =
                read.evidence["provider_correspondence"]["catalog_digest"].clone();
            proof["source_query_hash"] = read.evidence["query_hash"].clone();
            proof["native_query_hash"] = read.native["query_hash"].clone();
        }
        proofs.insert(name, proof);
        calls.push(call);
    }
    let mut operations = vec!["slice::len"];
    if profile.helper == "calculator_ops" {
        operations.extend([
            "allocation::try_values",
            "allocation::prefix",
            "allocation::capacity",
            "allocation::push",
        ]);
    }
    if !operations.iter().all(|op| {
        native::collection_operation_is_intrinsic(op, &package.manifest.language_version, &catalog)
    }) {
        return Err(validation("shadowed numeric operation"));
    }
    evidence["numeric"] =
        json!({"helper":helper_inputs,"providers":proofs,"storage":storage(profile)?});
    lower(entry, profile, calls)
}

fn storage(profile: &Numeric) -> Result<Value> {
    // Every append happens after either a successful fit test or a
    // reservation of twice the current capacity. length <= capacity and
    // chunk <= 4096 <= capacity imply length + chunk <= 2*capacity.
    use super::linear_certificate::{implies, Inequality};
    let bound = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    if profile.helper == "calculator_ops" {
        let facts = [
            bound([1, -1, 0], 0),
            bound([0, -1, 0], -4096),
            bound([0, 0, 1], 4096),
            bound([0, 1, 0], (u64::MAX / 2) as i128),
        ];
        if !implies(&facts, &[0, 1, 2], bound([1, -2, 1], 0))
            || !implies(&facts, &[3, 3], bound([0, 2, 0], u64::MAX as i128))
            || i64::MIN.to_string().len() + 1 > 21
        {
            return Err(validation("unproved record or signed report bound"));
        }
        Ok(
            json!({"variables":["length","capacity","chunk"],"growth":facts,"decimal":21,"failure_before_write":true}),
        )
    } else {
        let longest = ["committed", "insufficient funds", "balance overflow"]
            .iter()
            .map(|x| x.len())
            .max()
            .unwrap();
        let digits = u64::MAX.to_string().len();
        let limit = longest + 3 * (1 + digits) + 1;
        if digits > 20 || limit > 96 {
            return Err(validation("journal report exceeds its stack destination"));
        }
        Ok(
            json!({"decimal":digits,"longest":longest,"limit":limit,"capacity":96,"publish_after_audit":true}),
        )
    }
}

struct Linker {
    pins: BTreeMap<String, syn::Ident>,
    used: BTreeSet<String>,
    unknown: Option<String>,
    failure: i32,
}
impl VisitMut for Linker {
    fn visit_type_mut(&mut self, ty: &mut syn::Type) {
        if let syn::Type::Path(p) = ty {
            if p.path.is_ident("USize") {
                *ty = parse_quote!(usize);
            } else if p.path.is_ident("U64") {
                *ty = parse_quote!(u64);
            } else if p.path.is_ident("U8") {
                *ty = parse_quote!(u8);
            }
        }
    }
    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        visit_mut::visit_expr_mut(self, expr);
        let Expr::Call(call) = expr else { return };
        let Expr::Path(path) = call.func.as_ref() else {
            self.unknown = Some("indirect numeric call".into());
            return;
        };
        let name = path
            .path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>()
            .join(".");
        let args = &call.args;
        if let Some(symbol) = self.pins.get(&name) {
            self.used.insert(name.clone());
            let failure = self.failure;
            *expr = if name.starts_with("stdlib.io.") || name == "stdlib.is_ascii_digit" {
                parse_quote!(match #symbol(#args){Ok(value)=>value,Err(_)=>return #failure})
            } else {
                parse_quote!(#symbol(#args))
            };
            return;
        }
        *expr = match name.as_str() {
            "slice.len" => parse_quote!((#args).len()),
            "allocation.try_values" => parse_quote!(crate::llmlang_allocate_values::<u8>(#args)),
            "allocation.prefix" => parse_quote!(crate::llmlang_allocation_prefix(#args)),
            "allocation.capacity" => parse_quote!(crate::llmlang_allocation_capacity(#args)),
            "allocation.push" => parse_quote!(crate::llmlang_allocation_push(#args)),
            "Some" | "Ok" | "Err" => return,
            _ => {
                self.unknown = Some(name);
                return;
            }
        }
    }
}
pub(super) fn lower(
    entry: &StdioEntry,
    profile: &Numeric,
    calls: &[ResolvedCall],
) -> Result<ItemFn> {
    let balance = profile.helper == "balance_ops";
    let mut linker = Linker {
        pins: BTreeMap::new(),
        used: BTreeSet::new(),
        unknown: None,
        failure: if balance { 2 } else { 1 },
    };
    if calls.len() != profile.extra.len() + 2 {
        return Err(validation("incomplete numeric implementation list"));
    }
    for (reference, call) in [&entry.stdout, &entry.write]
        .into_iter()
        .chain(&profile.extra)
        .zip(calls)
    {
        llmlang_spg::check_hash(&call.callee_impl_hash).map_err(validation)?;
        linker.pins.insert(
            reference.qualified_interface.clone(),
            native::source_symbol(&call.callee_impl_hash),
        );
    }
    let mut block = profile.input().map_err(validation)?;
    linker.visit_block_mut(&mut block);
    if let Some(name) = linker.unknown {
        return Err(validation(format!("unknown numeric call {name}")));
    }
    if linker.used.len() != calls.len() {
        return Err(validation("unused numeric provider"));
    }
    let arguments = balance.then(|| quote::quote!(args: LaunchArgs));
    Ok(parse_quote!(pub(crate) fn checked_numeric(#arguments)->i32 #block))
}
