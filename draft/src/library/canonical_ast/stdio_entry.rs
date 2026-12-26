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
    pub join: Option<PackageCall>,
    pub bytes: Vec<u8>,
    pub numeric: Option<Numeric>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Numeric {
    pub helper: String,
    pub extra: Vec<PackageCall>,
}

impl Numeric {
    pub fn template(helper: &str) -> Result<Value> {
        let templates: Value = serde_json::from_str(include_str!("byte_output/numeric.json"))?;
        templates
            .get(helper)
            .cloned()
            .ok_or_else(|| invalid("unknown numeric provider"))
    }
    pub fn prototype(&self) -> &'static str {
        if self.helper == "balance_ops" {
            "(args: LaunchArgs) -> ExitStatus"
        } else {
            "() -> ExitStatus"
        }
    }
    pub fn text(&self, source: &str) -> Result<String> {
        let expected = Self::template(&self.helper)?;
        let normalize = |s: &str| {
            syn::parse_str::<Block>(s)
                .map(|b| b.to_token_stream().to_string())
                .map_err(|_| invalid("invalid numeric entry"))
        };
        let text = normalize(source)?;
        if text != normalize(expected["canonicalBody"].as_str().unwrap_or_default())? {
            return Err(invalid(
                "changed numeric entry operands, iterator order or failure handling",
            ));
        }
        Ok(text)
    }
    pub fn input(&self) -> Result<syn::Block> {
        syn::parse_str(
            Self::template(&self.helper)?["canonicalBody"]
                .as_str()
                .unwrap_or_default(),
        )
        .map_err(|_| invalid("invalid numeric entry"))
    }
}

impl StdioEntry {
    pub fn prototype(&self) -> &'static str {
        if let Some(profile) = &self.numeric {
            profile.prototype()
        } else if self.join.is_some() {
            "(args: LaunchArgs) -> ExitStatus"
        } else {
            "() -> ExitStatus"
        }
    }

    /// Check the stored import and call edges before the server replays their providers.
    pub(crate) fn check_archive(package: &crate::Package, caller: &str, row: &Value) -> Result<()> {
        let entry = Self::from_body(&row["canonical_body"])?;
        let mut requirements = vec![
            entry.stdout.required_contract_hash.as_str(),
            entry.write.required_contract_hash.as_str(),
        ];
        if let Some(join) = &entry.join {
            requirements.push(&join.required_contract_hash);
        }
        if let Some(profile) = &entry.numeric {
            requirements.extend(
                profile
                    .extra
                    .iter()
                    .map(|r| r.required_contract_hash.as_str()),
            );
            if row["provided_contract_hash"] != Numeric::template(&profile.helper)?["contract"]
                || !package.tables["imports"].values().any(|r| {
                    r["library"] == profile.helper
                        && r["type"] == "native_package"
                        && r["version"].is_string()
                })
            {
                return Err(invalid(
                    "numeric entry requires its process contract and arithmetic provider",
                ));
            }
        }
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
        if !pinned
            || contracts != requirements
            || callees.len() != requirements.len()
            || callees.contains("")
        {
            return Err(invalid(
                "hosted stdio archive requires its pinned stdlib and all call obligations",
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
        if let Some(profile) = &self.numeric {
            let template = Numeric::template(&profile.helper)?;
            let calls = template["calls"]
                .as_array()
                .ok_or_else(|| invalid("missing numeric calls"))?;
            if self.join.is_some()
                || !self.bytes.is_empty()
                || profile.extra.len() + 2 != calls.len()
            {
                return Err(invalid("changed numeric call count or operands"));
            }
            let mut extra = vec![];
            for (call, name) in profile.extra.iter().zip(&calls[2..]) {
                call.validate()?;
                if name != &call.qualified_interface
                    || call.qualified_interface.split('.').next()
                        != Some(call.package_slot.as_str())
                {
                    return Err(invalid("wrong ordered numeric call"));
                }
                extra.push(json!({"kind":"package_call","reference":call}));
            }
            let balance = profile.helper == "balance_ops";
            let io = if balance {
                json!({"argv":3,"journal":1,"report_capacity":96,"publication":"after_audit"})
            } else {
                json!({"read_capacity":4096,"grow":"checked_double_before_copy","record":"first_line","tokens":3,"decimal_capacity":21})
            };
            return Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
                "kind":"stdio_entry","helper":profile.helper,"extra":extra,"storage":io,
                "parse":{"radix":10,"overflow":"reject","iteration":"disjoint_zip","signed":!balance},
                "process_contract":template["contract"],
                "stdout":{"kind":"package_call","reference":self.stdout},
                "write":{"kind":"package_call","reference":self.write},
                "bytes":[],"write_operands":["exclusive_file_borrow","initialized_prefix"]
            }}));
        }
        if let Some(join) = &self.join {
            join.validate()?;
            if join.package_slot != "stdlib"
                || join.qualified_interface != "stdlib.join"
                || self.bytes != b"\n"
            {
                return Err(invalid("invalid reserved output call or terminator"));
            }
            return Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
                "kind":"stdio_entry","join":{"kind":"package_call","reference":join},
                "input":"shared_launch_args","separator":32,"spare":1,"bytes":self.bytes,
                "before_acquisition":["require_owner","push_reserved_terminator","fail_without_write"],
                "stdout":{"kind":"package_call","reference":self.stdout},
                "write":{"kind":"package_call","reference":self.write},
                "write_operands":["exclusive_file_borrow","initialized_owner_prefix"],
                "write_outcome":["return_success","return_failure"]
            }}));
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
            numeric: if let Some(helper) = body["helper"].as_str() {
                Some(Numeric {
                    helper: helper.into(),
                    extra: body["extra"]
                        .as_array()
                        .ok_or_else(|| invalid("missing numeric call list"))?
                        .iter()
                        .map(|r| serde_json::from_value(r["reference"].clone()))
                        .collect::<std::result::Result<_, _>>()?,
                })
            } else {
                None
            },
            join: body
                .get("join")
                .map(|call| serde_json::from_value(call["reference"].clone()))
                .transpose()?,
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
            join: None,
            numeric: None,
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
