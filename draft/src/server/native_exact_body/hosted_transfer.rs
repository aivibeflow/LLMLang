//! Resolve the existing managed transfer for the private hosted fixture.

use crate::{changes, native, native_record, validation, Program, Result, Server};
use llmlang_spg::structure::{exact_receiver_type, MemberType, ReceiverMode};
use llmlang_spg::{structure_layout::ByteOrder, Graph};
use serde_json::json;
use syn::{parse_quote, Expr, Ident, LitStr};

pub(in crate) struct HostedTransfer {
    pub implementation: String,
    pub contract: String,
}

impl HostedTransfer {
    pub(in crate) fn select(program: &Program) -> Result<Self> {
        let package = program.package();
        let refused = || validation("private hosted entry requires the exact Linux managed transfer");
        if program.name != "managed_balance_transfer"
            || package.manifest.language_version != llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION
            || !package.manifest.dependencies.is_empty()
        {
            return Err(refused());
        }
        let name = "managed_balance_transfer.transfer";
        let catalog = Server::native_catalog(program)?;
        let binding = catalog.get(name).filter(|binding| !binding.associated).ok_or_else(refused)?;
        let (scope, implementation) = binding.select(native::LINUX_X86_64, &package.tables["functions"])?;
        let row = &package.tables["functions"][implementation];
        let contract = &binding.pin.required_contract_hash;
        if scope != native::LINUX_X86_64
            || llmlang_spg::target_scope(row).map_err(validation)? != scope
            || changes::version_identity(&binding.version)? != binding.pin.version_hash
            || changes::interface_identity("transfer", contract)? != binding.pin.interface_hash
            || row["provided_contract_hash"] != *contract
            || !package.tables["contracts"].get(contract).is_some_and(|row| row["contract_kind"] == "function")
            || package.tables["contract_rules"].values().any(|row| row["contract_hash"] == *contract)
            || llmlang_spg::is_c_import(row)
        {
            return Err(refused());
        }
        let signature = package.function_signature(row).map_err(validation)?;
        if signature.typed["parameters"] != json!([
            {"name": "source", "type": "U64"},
            {"name": "destination", "type": "U64"},
            {"name": "amount", "type": "U64"},
            {"name": "inject_failure", "type": "Bool"},
        ]) || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
            || signature.typed["safety"] == "unsafe" || signature.typed.get("type_parameters").is_some()
        {
            return Err(refused());
        }
        let Some((type_hash, ReceiverMode::Owned)) = exact_receiver_type(&signature.typed["result"]) else {
            return Err(refused());
        };
        let graph = Graph::from_package(&package).map_err(validation)?;
        let (_, layout) = graph.exact_structure_type(type_hash).ok_or_else(refused)?;
        let record = native_record::declaration(&package, layout.declaration_hash())?;
        if record.name != "managed_balance_transfer.TransferResult" || record.resource.is_some()
            || layout.field_byte_order("status") != ByteOrder::Host
            || !record.fields.iter().any(|field| field.name == "status" && field.kind == MemberType::Scalar("I32".into()))
            || changes::function_identity(&signature.typed, &row["canonical_body"], contract, scope)? != implementation
        {
            return Err(refused());
        }
        Ok(Self { implementation: implementation.to_owned(), contract: contract.clone() })
    }

    pub(super) fn authored_call(&self, source: &Ident, destination: &Ident, amount: &Ident) -> Expr {
        let implementation = LitStr::new(&self.implementation, source.span());
        let contract = LitStr::new(&self.contract, source.span());
        status_mapping(parse_quote!(call(#implementation, #contract, #source, #destination, #amount, false).status))
    }

    pub(super) fn lower_call(&self, source: &Ident, destination: &Ident, amount: &Ident) -> Expr {
        let symbol = native::source_symbol(&self.implementation);
        status_mapping(parse_quote!(#symbol(#source, #destination, #amount, false).status))
    }
}

fn status_mapping(status: Expr) -> Expr {
    parse_quote!(match #status {
        0 => 0i32,
        1 | 3 => 1i32,
        _ => 2i32,
    })
}
