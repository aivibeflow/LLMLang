//! Canonical owned stdout acquisition, borrowed write and exit status.

use super::{PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, LitByteStr, Stmt};

/// Exact requirements and bytes of a hosted stdout entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StdioEntry {
    pub stdout: PackageCall,
    pub write: PackageCall,
    pub bytes: Vec<u8>,
}

impl StdioEntry {
    /// Check the stored import and call edges before the server replays their providers.
    pub(crate) fn check_archive(package: &crate::Package, caller: &str, row: &Value) -> Result<()> {
        let entry = Self::from_body(&row["canonical_body"])?;
        let mut requirements = [
            entry.stdout.required_contract_hash.as_str(),
            entry.write.required_contract_hash.as_str(),
        ];
        requirements.sort_unstable();
        let mut contracts = Vec::new();
        let mut callees = std::collections::BTreeSet::new();
        for edge in package.tables["verification_obligations"]
            .values()
            .filter(|edge| {
                edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == caller
            })
        {
            contracts.push(
                edge["caller_required_contract_hash"]
                    .as_str()
                    .unwrap_or_default(),
            );
            callees.insert(edge["callee_impl_hash"].as_str().unwrap_or_default());
        }
        contracts.sort_unstable();
        let pinned = package.tables["imports"].values().any(|row| {
            row["library"] == "stdlib"
                && row["type"] == "native_package"
                && row["version"].is_string()
        });
        if !pinned || contracts != requirements || callees.len() != 2 || callees.contains("") {
            return Err(invalid(
                "hosted stdio archive requires its pinned stdlib and both call obligations",
            ));
        }
        Ok(())
    }

    /// Reconstruct the owned result branches, scoped borrow and exact literal.
    pub fn canonical_body(&self) -> Result<Value> {
        for (reference, name) in [
            (&self.stdout, "stdlib.io.stdout"),
            (&self.write, "stdlib.io.write_all"),
        ] {
            reference.validate()?;
            if reference.package_slot != "stdlib" || reference.qualified_interface != name {
                return Err(invalid("invalid hosted stdio requirement"));
            }
        }
        Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
            "kind": "stdio_entry", "stdout": {"kind": "package_call", "reference": self.stdout},
            "write": {"kind": "package_call", "reference": self.write}, "bytes": self.bytes,
            "acquisition": ["bind_owned_file", "return_failure"],
            "write_operands": ["exclusive_file_borrow", "shared_byte_literal"],
            "write_outcome": ["return_success", "return_failure"],
        }}))
    }

    /// Reject altered data, call roles and control flow on canonical readback.
    pub fn from_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let entry = Self {
            stdout: serde_json::from_value(body["stdout"]["reference"].clone())?,
            write: serde_json::from_value(body["write"]["reference"].clone())?,
            bytes: serde_json::from_value(body["bytes"].clone())?,
        };
        if entry.canonical_body()? != *ast {
            return Err(invalid("noncanonical hosted stdio entry"));
        }
        Ok(entry)
    }
}

/// Project a stdout entry and check both match arms and the use of the same File.
pub fn project_source(
    source: &str,
    [stdout, write]: [PackageCall; 2],
) -> Result<(String, StdioEntry)> {
    let block: Block = syn::parse_str(source).map_err(|_| invalid("invalid hosted stdio entry"))?;
    let changed =
        || invalid("hosted stdio entry changed its File borrow, literal slice, or exit branches");
    let [Stmt::Local(output), Stmt::Expr(Expr::Match(branch), None)] = block.stmts.as_slice()
    else {
        return Err(changed());
    };
    let syn::Pat::Ident(output) = &output.pat else {
        return Err(changed());
    };
    let Expr::Call(call) = branch.expr.as_ref() else {
        return Err(changed());
    };
    let Some(Expr::Reference(buffer)) = call.args.iter().nth(1) else {
        return Err(changed());
    };
    let Expr::Index(slice) = buffer.expr.as_ref() else {
        return Err(changed());
    };
    let Expr::Lit(literal) = slice.expr.as_ref() else {
        return Err(changed());
    };
    let syn::Lit::ByteStr(bytes) = &literal.lit else {
        return Err(changed());
    };
    let normalized = LitByteStr::new(&bytes.value(), bytes.span());
    let output = &output.ident;
    let expected: Block = parse_quote!({
        let mut #output = match stdlib::io::stdout() {
            Ok(file) => file,
            Err(_) => return 1,
        };
        match stdlib::io::write_all(&mut #output, &#bytes[..]) {
            Ok(()) => 0,
            Err(_) => 1,
        }
    });
    if expected.to_token_stream().to_string() != block.to_token_stream().to_string() {
        return Err(changed());
    }
    // Canonicalize equivalent byte literal spellings while retaining the lexical File binding.
    let named: Block = parse_quote!({
        let mut #output = match stdlib::io::stdout() {
            Ok(file) => file,
            Err(_) => return 1,
        };
        match stdlib::io::write_all(&mut #output, &#normalized[..]) {
            Ok(()) => 0,
            Err(_) => 1,
        }
    });
    Ok((
        named.to_token_stream().to_string(),
        StdioEntry {
            stdout,
            write,
            bytes: bytes.value(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        named_function_text::NamedFunctionText,
        semantic_identity::{interface_hash, SemanticFunction},
    };

    #[test]
    fn named_stdio_entry_preserves_bytes_roles_and_requirements_on_wire() {
        let manifest = super::super::file_acquisition::manifest();
        let contract = "ab".repeat(32);
        let pair =
            [("stdlib.io.stdout", "ac"), ("stdlib.io.write_all", "ad")].map(|(name, prototype)| {
                let signature = prototype.repeat(32);
                PackageCall {
                    package_slot: "stdlib".into(),
                    qualified_interface: name.into(),
                    required_interface_hash: interface_hash(name, &contract, &signature).unwrap(),
                    required_contract_hash: contract.clone(),
                    function_signature_hash: signature,
                }
            });
        let signature = crate::parse_function_signature(&manifest, "() -> ExitStatus").unwrap();
        let source = r#"{
            let mut output = match stdlib::io::stdout() { Ok(file) => file, Err(_) => return 1, };
            match stdlib::io::write_all(&mut output, &b"\x00hi\n"[..]) { Ok(()) => 0, Err(_) => 1, }
        }"#;
        let (named, ast) =
            NamedFunctionText::from_stdio_entry(source, &signature, pair.clone()).unwrap();
        named.check_signature(&signature).unwrap();
        let pin = crate::Package::empty(manifest)
            .stage_function_signature(&signature.typed)
            .unwrap();
        let mut function =
            SemanticFunction::new(&pin, ast.clone(), &contract, "x86_64", "linux").unwrap();
        function.named_text = Some(named);
        let row = function.to_row().unwrap();
        let wire = crate::record::encode_unified_function_row(&function.impl_hash, &row).unwrap();
        assert_eq!(
            crate::record::decode_unified_function_row(&wire).unwrap(),
            (function.impl_hash, row)
        );
        assert_eq!(StdioEntry::from_body(&ast).unwrap().bytes, b"\x00hi\n");
        assert!(NamedFunctionText::from_stdio_entry(
            source,
            &signature,
            [pair[1].clone(), pair[0].clone()]
        )
        .is_err());
        let mut wrong = ast;
        wrong["body"]["write_outcome"][1] = json!("return_success");
        assert!(StdioEntry::from_body(&wrong).is_err());
    }
}
