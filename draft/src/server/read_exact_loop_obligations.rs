//! Replay the candidate call and contract roles without creating production SPG rows.

use super::{
    native_comparison::CheckedNative, FILE, PREFIX, READ, READ_INTERFACE, READ_SIGNATURE,
    TRANSFER_ERROR,
};
use crate::{
    changes, hash, native, read_prefix, syscall_contracts, validation, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::DirectCall,
    semantic_identity,
    structure::{receiver_type, ReceiverMode},
};
use quote::ToTokens;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use syn::{parse_quote, Block, Expr, LitStr, Stmt};

const PLAIN: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const SCHEMA: &str = "llmlang-read-exact-candidate-obligations/v1";

/// Recover both checked contract roles for the existing reader from a fresh verifier report.
fn reader_checks(report: &Value, read: &read_prefix::NativeFileTransfer) -> Result<[Value; 2]> {
    let fail =
        || validation("read_exact requires fresh conditional provided and public reader checks");
    let checks = report["report"]["syscall_checks"]
        .as_array()
        .ok_or_else(fail)?;
    if report["ok"] != true {
        return Err(fail());
    }
    let matching: Vec<_> = checks
        .iter()
        .filter(|check| {
            check["implementation_hash"] == READ
                && matches!(
                    check["kind"].as_str(),
                    Some("body_conformance" | "public_refinement")
                )
        })
        .collect();
    let select = |kind: &str| -> Result<Value> {
        let rows: Vec<_> = matching
            .iter()
            .copied()
            .filter(|row| row["kind"] == kind)
            .collect();
        let [row] = rows.as_slice() else {
            return Err(fail());
        };
        if row["status"] != "PROVED_UNDER_ASSUMPTION"
            || row["contract_hash"] != PREFIX
            || row["rule_hash"] != read.evidence["rule_hash"]
            || row["predicate"] != syscall_contracts::READ_PREFIX
            || row["file_read"] != read.evidence
            || kind == "public_refinement" && row["interface_hash"] != READ_INTERFACE
        {
            return Err(fail());
        }
        Ok((**row).clone())
    };
    Ok([select("body_conformance")?, select("public_refinement")?])
}

/// Recover the pinned call and loan from the authenticated complete source.
fn checked_site(source: &str) -> Result<Value> {
    let fail = || validation("read_exact requires one exact exclusive suffix site");
    let body: Block = syn::parse_str(source).map_err(validation)?;
    let [_, _, Stmt::Expr(Expr::While(loop_), _), _] = body.stmts.as_slice() else {
        return Err(fail());
    };
    let [Stmt::Expr(Expr::Match(branches), _)] = loop_.body.stmts.as_slice() else {
        return Err(fail());
    };
    let read = LitStr::new(READ, proc_macro2::Span::call_site());
    let contract = LitStr::new(PREFIX, proc_macro2::Span::call_site());
    let expected: Expr =
        parse_quote!(call(#read, #contract, file, &mut dst[transferred as USize..]));
    let guard: Expr = parse_quote!(transferred < length);
    let actual = branches.expr.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string()
        || loop_.cond.to_token_stream().to_string() != guard.to_token_stream().to_string()
    {
        return Err(fail());
    }
    Ok(json!({
        "ordinal": 0,
        "source_path": ["statements", "2", "while_body", "0", "match_scrutinee"],
        "expression": actual,
        "guard": guard.to_token_stream().to_string(),
        "arguments": [
            {"parameter": 0, "role": "exclusive_file", "declaration": FILE},
            {"parameter": 1, "role": "exclusive_suffix", "start": "transferred", "end": "length"},
        ],
        "extent": "length - transferred",
    }))
}

struct Context<'a> {
    owner: &'a Program,
    source: &'a Value,
    source_query: &'a str,
    native: &'a CheckedNative,
    reader: &'a read_prefix::NativeFileTransfer,
    verification: &'a Value,
}

impl Context<'_> {
    fn derive(&self) -> Result<Value> {
        let fail = || validation("changed read_exact candidate obligation inputs");
        let Self {
            owner,
            source,
            source_query,
            native: rust,
            reader,
            verification,
        } = self;
        let reader_pin = DirectCall {
            impl_hash: READ.into(),
            required_contract_hash: PREFIX.into(),
        };
        let (_, read_row) = super::selected_reader(owner, &reader_pin)?;
        let (archive, named, prototype) = super::checked_source(owner, &reader_pin)?;
        let mut package = owner.package();
        let inputs = owner.publication_inputs()?;
        let domain = super::selected_domain(&reader.evidence, reader.result_domain)?;
        if hash(&("llmlang-read-exact-candidate-loop/v1", source))? != *source_query
            || source["status"] != "CHECKED_CONDITIONAL"
            || source["target"] != json!(native::LINUX_X86_64)
            || source["owner"] != inputs
            || source["reader"] != serde_json::to_value(&reader_pin)?
            || source["archive_body_hash"] != archive
            || source["candidate_source"] != named
            || source["candidate_prototype"] != prototype
            || source["selected_reader_query"] != reader.evidence["query_hash"]
            || source["selected_reader_native_query"] != reader.native["query_hash"]
            || source["selected_result_domain"] != serde_json::to_value(domain)?
            || source["induction"] != super::super::check_induction()?
            || source["errno_frame"] != "unproved"
            || source["termination"] != "unproved"
            || rust.evidence()["source_query"] != *source_query
            || rust.evidence()["selected_reader_call"] != serde_json::to_value(&reader.call)?
            || rust.evidence()["selected_primitive_call"]
                != serde_json::to_value(&reader.primitive)?
        {
            return Err(fail());
        }

        changes::check_exact_function_contract(&package, PLAIN)?;
        if changes::contract_identity(
            &package.manifest,
            "function",
            &Value::Null,
            std::iter::empty(),
        )? != PLAIN
            || package.tables["interfaces"]
                .values()
                .any(|row| row["name"] == "stdlib.io.read_exact")
        {
            return Err(fail());
        }
        let read_prototype = package
            .function_signature(read_row)
            .map_err(validation)?
            .typed;
        let [file, dst] = prototype["parameters"]
            .as_array()
            .ok_or_else(fail)?
            .as_slice()
        else {
            return Err(fail());
        };
        if prototype["safety"] != "safe"
            || prototype.get("callable_kind").is_some()
            || prototype.get("type_parameters").is_some()
            || receiver_type(&file["type"]) != Some((FILE, ReceiverMode::Exclusive))
            || file["name"] != "file"
            || dst["name"] != "dst"
            || dst["type"] != "&mut [U8]"
            || prototype["parameters"] != read_prototype["parameters"]
            || prototype["result"]["result"]
                != json!(["Unit", {"struct_impl_hash": TRANSFER_ERROR}])
        {
            return Err(fail());
        }
        let signature = package
            .stage_function_signature(&prototype)
            .map_err(validation)?;
        let interface =
            semantic_identity::interface_hash("stdlib.io.read_exact", PLAIN, &signature)
                .map_err(validation)?;
        let (read_call_hash, read_call) = reader.obligation(&package, READ, PREFIX)?;
        if package.tables["verification_obligations"].get(&read_call_hash) != Some(&read_call) {
            return Err(validation(
                "read_exact selected reader lost its exact stored wrapper obligation",
            ));
        }
        let [provided, public] = reader_checks(verification, reader)?;
        Ok(json!({
            "scope": "candidate_comparison",
            "target": native::LINUX_X86_64,
            "owner": inputs,
            "candidate": {
                "implementation_status": "unpublished",
                "source_query": source_query,
                "private_native_query": rust.evidence()["query_hash"],
                "signature_hash": signature,
                "interface_hash": interface,
                "provided_contract": PLAIN,
                "public_contract": PLAIN,
            },
            "read_requirement": {
                "site": checked_site(&named)?,
                "reference": reader_pin,
                "provided_contract": PREFIX,
                "public_interface": READ_INTERFACE,
                "signature_hash": READ_SIGNATURE,
                "stored_wrapper_obligation": read_call,
                "provided_check": provided,
                "public_check": public,
                "conditional_query": reader.evidence["query_hash"],
            },
            "provided_body": {
                "status": "CANDIDATE_CONDITIONAL",
                "initial_cursor": 0,
                "entry_for_call": "0 <= transferred < length",
                "positive_advance": "0 < count <= length - transferred",
                "normal_exit": "transferred = length",
                "error_exit": "preserve cause and transferred; map EOF to UnexpectedEof",
                "interrupted": "retry with unchanged transferred",
                "success_frame": "on each successful read only its returned prefix of the exclusive suffix may change",
                "errno_frame": "unproved",
                "termination": "unproved",
            },
            "public_refinement": {"status": "CONTRACT_IDENTITY", "requires_active_provided_proof": true},
            "production_spg_admission": "pending",
        }))
    }

    fn issue(&self) -> Result<Value> {
        let mut row = self.derive()?;
        row["query_hash"] = json!(hash(&(SCHEMA, &row))?);
        Ok(row)
    }

    fn replay(&self, receipt: &Value) -> Result<()> {
        if self.issue()? != *receipt {
            return Err(validation(
                "re-keyed read_exact obligation differs from exact derived inputs",
            ));
        }
        Ok(())
    }
}

/// Run the selected reader verification and replay the exact candidate receipt.
pub(super) fn check(
    server: &Server,
    owner: &Program,
    source: &Value,
    source_query: &str,
    rust: &CheckedNative,
    reader: &read_prefix::NativeFileTransfer,
) -> Result<Value> {
    let package = server.validate(owner)?;
    let verification = server.backend("verify", owner, &package, Some(&BTreeSet::from([READ])))?;
    let context = Context {
        owner,
        source,
        source_query,
        native: rust,
        reader,
        verification: &verification,
    };
    let receipt = context.issue()?;
    context.replay(&receipt)?;
    let reject = |mut forged: Value| -> Result<()> {
        forged
            .as_object_mut()
            .expect("candidate obligation query")
            .remove("query_hash");
        forged["query_hash"] = json!(hash(&(SCHEMA, &forged))?);
        assert!(context.replay(&forged).is_err());
        Ok(())
    };
    let mut wrong = receipt.clone();
    wrong["read_requirement"]["site"]["extent"] = json!("length");
    reject(wrong)?;
    let mut wrong = receipt.clone();
    wrong["candidate"]["public_contract"] = json!(PREFIX);
    reject(wrong)?;
    let mut wrong = receipt.clone();
    wrong["read_requirement"]["reference"]["impl_hash"] = json!(super::ARCHIVE_READ);
    reject(wrong)?;
    let mut wrong = receipt.clone();
    wrong["provided_body"]["errno_frame"] = json!("preserved");
    reject(wrong)?;

    let mut missing = verification.clone();
    let rows = missing["report"]["syscall_checks"]
        .as_array_mut()
        .expect("actual reader checks");
    rows.retain(|row| row["implementation_hash"] != READ || row["kind"] != "public_refinement");
    assert!(reader_checks(&missing, reader).is_err());
    let mut unqualified = verification;
    let rows = unqualified["report"]["syscall_checks"]
        .as_array_mut()
        .expect("actual reader checks");
    let provided = rows
        .iter_mut()
        .find(|row| row["implementation_hash"] == READ && row["kind"] == "body_conformance")
        .expect("actual provided reader check");
    provided["status"] = json!("VERIFIED");
    assert!(reader_checks(&unqualified, reader).is_err());
    Ok(receipt)
}
