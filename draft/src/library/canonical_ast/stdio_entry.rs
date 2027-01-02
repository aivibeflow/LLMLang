//! Canonical owned stdout acquisition, borrowed write and exit status.

use super::{CheckedArithmetic, DirectCall, PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::visit_mut::{self, VisitMut};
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
pub struct NumericStorage {
    pub read_capacity: usize,
    pub decimal_capacity: usize,
}

impl NumericStorage {
    pub fn validate(&self) -> Result<()> {
        // The signed minimum has the longest representation, including
        // its sign. Reserve one additional byte for the line terminator.
        if self.read_capacity == 0
            || self.decimal_capacity <= i64::MIN.to_string().len()
            || self.read_capacity > super::LOCAL_ARRAY_ELEMENTS
            || self.decimal_capacity > super::LOCAL_ARRAY_ELEMENTS
        {
            return Err(invalid("invalid local input or signed output capacity"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Numeric {
    pub storage: NumericStorage,
    pub process_contract: String,
    pub extra: Vec<PackageCall>,
    pub local: Vec<DirectCall>,
}

mod numeric_flow;

impl Numeric {
    /// The process contract is part of the function identity. The ordinary
    /// process verifier must replay every declared case before acceptance.
    pub fn check_contract(&self, package: &crate::Package) -> Result<()> {
        let pin = &self.process_contract;
        crate::check_hash(pin)?;
        let mut rules = package.tables["contract_rules"]
            .values()
            .filter(|rule| rule["contract_hash"] == *pin)
            .peekable();
        if package.tables["contracts"]
            .get(pin)
            .is_none_or(|c| c["contract_kind"] != "function")
            || rules.peek().is_none()
            || rules.any(|rule| rule["kind"] != "process_case")
        {
            return Err(invalid(
                "numeric entry requires a nonempty process contract",
            ));
        }
        Ok(())
    }

    /// Decode the dispatch literals with the scalar IR operator rules.
    /// The label is retained only for existing proof reports.
    pub fn operators() -> Result<Vec<(CheckedArithmetic, &'static str)>> {
        numeric_flow::OPERATORS
            .iter()
            .map(|&(token, label)| {
                let symbol = std::str::from_utf8(token).map_err(|_| invalid("invalid operator"))?;
                let op = CheckedArithmetic::from_symbol(symbol)
                    .ok_or_else(|| invalid("unsupported checked arithmetic"))?;
                Ok((op, label))
            })
            .collect()
    }

    #[cfg(test)]
    pub fn input() -> Result<Block> {
        syn::parse_str(include_str!("stdio_entry/numeric_fixture.txt"))
            .map_err(|_| invalid("invalid numeric fixture"))
    }

    #[cfg(test)]
    pub fn input_for([outcome, error]: &[String; 2]) -> Result<Block> {
        crate::check_hash(outcome)?;
        crate::check_hash(error)?;
        if outcome == error {
            return Err(invalid(
                "numeric read requires distinct outcome and error types",
            ));
        }
        struct Results<'a>(&'a str, &'a str);
        impl VisitMut for Results<'_> {
            fn visit_path_mut(&mut self, path: &mut syn::Path) {
                if path.segments.len() == 2 {
                    let head = &mut path.segments[0].ident;
                    if *head == "ReadResult" {
                        *head = quote::format_ident!("Constant_{}", self.0);
                    } else if *head == "ReadFailure" {
                        *head = quote::format_ident!("Constant_{}", self.1);
                    }
                }
            }
        }
        let mut block = Self::input()?;
        Results(outcome, error).visit_block_mut(&mut block);
        Ok(block)
    }

    /// The retained read prototype commits to both nominal results. Verify
    /// the pattern types on authoring, archive replay and native selection.
    pub fn read_result(&self, signatures: &crate::Rows, source: &str) -> Result<[String; 2]> {
        let read = Self::operations()?
            .into_iter()
            .skip(2)
            .zip(&self.extra)
            .find_map(|(role, call)| (role == "read").then_some(call))
            .ok_or_else(|| invalid("missing numeric read requirement"))?;
        let types =
            super::ordinary_run_frame::Acquisition::Signatures(signatures).read_types(read)?;
        let block = syn::parse_str(source).map_err(|_| invalid("invalid numeric source"))?;
        if super::ordinary_run_frame::source_results(&block).as_ref() != Some(&types) {
            return Err(invalid(
                "numeric read patterns differ from the retained result",
            ));
        }
        Ok([types.0, types.1])
    }

    pub fn operations() -> Result<Vec<String>> {
        Ok([
            "output",
            "write",
            "input",
            "read",
            "slice_position",
            "filter",
            "split",
            "empty",
            "advance",
            "zip",
            "exclusive_cursor",
            "digit",
            "and_then",
            "checked_mul",
            "checked_sub",
            "checked_add",
            "magnitude",
            "error_output",
        ]
        .into_iter()
        .map(String::from)
        .collect())
    }

    /// Bind each operation to the authored qualified path. A repeated use
    /// must resolve identically and distinct operations cannot share a path.
    pub fn paths(source: &str) -> Result<Vec<String>> {
        #[derive(Default)]
        struct Paths(Vec<String>);
        impl VisitMut for Paths {
            fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
                if let Expr::Path(path) = call.func.as_ref() {
                    if path.path.segments.len() > 1 {
                        self.0.push(
                            path.path
                                .segments
                                .iter()
                                .map(|s| s.ident.to_string())
                                .collect::<Vec<_>>()
                                .join("."),
                        );
                    }
                }
                visit_mut::visit_expr_call_mut(self, call);
            }
        }
        let mut actual = Paths::default();
        actual.visit_block_mut(
            &mut syn::parse_str::<Block>(source).map_err(|_| invalid("invalid numeric source"))?,
        );
        let mut expected = Paths::default();
        let block =
            syn::parse_str::<Block>(source).map_err(|_| invalid("invalid numeric source"))?;
        expected.visit_block_mut(&mut numeric_flow::obligations(&block)?.0);
        let mut bindings = std::collections::BTreeMap::new();
        if expected.0.len() != actual.0.len() {
            return Err(invalid("changed numeric calls"));
        }
        for (formal, path) in expected.0.iter().zip(actual.0) {
            if let Some(role) = formal.strip_prefix("operand.") {
                if bindings
                    .insert(role, path.clone())
                    .is_some_and(|prior| prior != path)
                {
                    return Err(invalid("inconsistent numeric operand"));
                }
            } else if formal != &path {
                return Err(invalid("changed intrinsic"));
            }
        }
        let unique: std::collections::BTreeSet<_> = bindings.values().collect();
        if unique.len() != bindings.len() {
            return Err(invalid("aliased numeric operands"));
        }
        Self::operations()?
            .into_iter()
            .map(|role| {
                bindings
                    .get(role.as_str())
                    .cloned()
                    .ok_or_else(|| invalid("missing numeric operand"))
            })
            .collect()
    }

    /// Keep the authored names and pins. Compare lexical slots and the
    /// ordered calls independently of the private names of arithmetic roles.
    pub fn project(source: &str, calls: &[PackageCall], contract: &str) -> Result<(Self, String)> {
        let mut block =
            syn::parse_str::<Block>(source).map_err(|_| invalid("invalid numeric entry"))?;
        let text = block.to_token_stream().to_string();
        let operators = Self::operators()?;
        let (mut expected, storage) = numeric_flow::obligations(&block)?;
        numeric_flow::order_dispatch(&mut block)?;
        let paths = Self::paths(source)?;
        if paths
            .iter()
            .ne(calls.iter().map(|call| &call.qualified_interface))
        {
            return Err(invalid("changed ordered numeric references"));
        }
        struct Substitute(std::collections::BTreeMap<String, syn::Path>);
        impl VisitMut for Substitute {
            fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
                if let Expr::Path(path) = call.func.as_mut() {
                    if path.path.segments.len() == 2 && path.path.segments[0].ident == "operand" {
                        path.path = self.0[&path.path.segments[1].ident.to_string()].clone();
                    }
                }
                visit_mut::visit_expr_call_mut(self, call);
            }
        }
        let inputs = calls.iter().map(source_path).collect::<Result<Vec<_>>>()?;
        Substitute(Self::operations()?.into_iter().zip(inputs).collect())
            .visit_block_mut(&mut expected);
        let mut pins = LocalCalls::default();
        pins.visit_block_mut(&mut block);
        if pins.calls.len() != operators.len()
            || super::lexical::matched_text(&block, &expected).is_none()
        {
            return Err(invalid(
                "changed numeric calls, operands, iteration or failure handling",
            ));
        }
        for call in &pins.calls {
            call.validate()?;
        }
        Ok((
            Self {
                storage,
                process_contract: contract.into(),
                extra: calls[2..].to_vec(),
                local: pins.calls,
            },
            text,
        ))
    }
}

#[derive(Default)]
struct LocalCalls {
    calls: Vec<DirectCall>,
}

impl VisitMut for LocalCalls {
    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        visit_mut::visit_expr_call_mut(self, call);
        let Expr::Path(path) = call.func.as_ref() else {
            return;
        };
        if !path.path.is_ident("call") || path.qself.is_some() || !path.attrs.is_empty() {
            return;
        }
        let mut args = call.args.iter();
        let mut literal = || match args.next()? {
            Expr::Lit(syn::ExprLit {
                attrs,
                lit: syn::Lit::Str(value),
            }) if attrs.is_empty() && value.suffix().is_empty() => Some(value.value()),
            _ => None,
        };
        let (Some(impl_hash), Some(required_contract_hash)) = (literal(), literal()) else {
            return;
        };
        self.calls.push(DirectCall {
            impl_hash,
            required_contract_hash,
        });
        call.args = args.cloned().collect();
    }
}

impl StdioEntry {
    pub fn prototype(&self) -> &'static str {
        if self.join.is_some() {
            "(args: LaunchArgs) -> ExitStatus"
        } else {
            "() -> ExitStatus"
        }
    }

    /// The public acquisition and exclusive write must use the same exact
    /// declaration or the same deferred name. Only the selected provider
    /// supplies a versioned layout for the latter.
    pub fn check_output_prototypes(&self, package: &crate::Package) -> Result<()> {
        let signature = |call: &PackageCall| -> Result<Value> {
            let interface = package.tables["interfaces"]
                .get(&call.required_interface_hash)
                .filter(|row| row["function_signature_hash"] == call.function_signature_hash)
                .ok_or_else(|| invalid("missing hosted stdio prototype"))?;
            Ok(package.function_signature(interface)?.typed)
        };
        let acquired = signature(&self.stdout)?;
        let written = signature(&self.write)?;
        let (file, _) = super::file_write_all::interface_prototype(&written)
            .ok_or_else(|| invalid("hosted stdio entry requires the exact File writer prototype"))?;
        let Some([ok, error]) = acquired["result"]["result"].as_array().map(Vec::as_slice) else {
            return Err(invalid("hosted stdio entry requires its owned File result"));
        };
        if acquired["safety"] != "safe"
            || acquired.get("callable_kind").is_some()
            || acquired.get("type_parameters").is_some()
            || !acquired["parameters"].as_array().is_some_and(Vec::is_empty)
            || ok != file
            || !error.as_object().is_some_and(|kind| {
                kind.len() == 1 && kind.get("constant_hash").is_some_and(Value::is_string)
            })
        {
            return Err(invalid(
                "hosted stdout must acquire the exact File and a nominal error",
            ));
        }
        Ok(())
    }

    /// Check the stored import and call edges before the server replays their providers.
    pub(crate) fn check_archive(package: &crate::Package, caller: &str, row: &Value) -> Result<()> {
        let entry = Self::from_body(&row["canonical_body"])?;
        entry.check_output_prototypes(package)?;
        let mut requirements = vec![
            entry.stdout.required_contract_hash.as_str(),
            entry.write.required_contract_hash.as_str(),
        ];
        if let Some(join) = &entry.join {
            requirements.push(&join.required_contract_hash);
        }
        if let Some(profile) = &entry.numeric {
            let source = row["named_text"]["text"]
                .as_str()
                .ok_or_else(|| invalid("missing numeric source"))?;
            profile.read_result(&package.tables["function_signatures"], source)?;
            requirements.extend(
                profile
                    .extra
                    .iter()
                    .map(|r| r.required_contract_hash.as_str()),
            );
            if row["provided_contract_hash"] != profile.process_contract {
                return Err(invalid("numeric entry requires its process contract"));
            }
            profile.check_contract(package)?;
            for call in &profile.local {
                let Some(function) = package.tables["functions"].get(&call.impl_hash) else {
                    return Err(invalid("missing local numeric implementation"));
                };
                if function["provided_contract_hash"] != call.required_contract_hash {
                    return Err(invalid("changed local numeric contract"));
                }
                requirements.push(&call.required_contract_hash);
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
            row["library"] == entry.stdout.package_slot
                && row["type"] == "native_package"
                && row["version"].is_string()
        });
        if !pinned
            || contracts != requirements
            || callees.len() != requirements.len()
            || callees.contains("")
            || entry.numeric.as_ref().is_some_and(|profile| {
                profile
                    .local
                    .iter()
                    .any(|call| !callees.contains(call.impl_hash.as_str()))
            })
        {
            return Err(invalid(
                "hosted stdio archive requires a pinned provider and all call obligations",
            ));
        }
        Ok(())
    }

    /// Reconstruct the owned result branches, scoped borrow and exact literal.
    pub fn canonical_body(&self) -> Result<Value> {
        for reference in [&self.stdout, &self.write]
            .into_iter()
            .chain(self.join.iter())
        {
            reference.validate()?;
            if reference.package_slot != self.stdout.package_slot
                || reference.required_interface_hash
                    != crate::semantic_identity::interface_hash(
                        &reference.qualified_interface,
                        &reference.required_contract_hash,
                        &reference.function_signature_hash,
                    )?
            {
                return Err(invalid("invalid hosted stdio requirement"));
            }
        }
        if self.stdout == self.write {
            return Err(invalid("acquisition and write require distinct prototypes"));
        }
        if let Some(profile) = &self.numeric {
            profile.storage.validate()?;
            let calls = Numeric::operations()?;
            if self.join.is_some()
                || !self.bytes.is_empty()
                || profile.extra.len() + 2 != calls.len()
            {
                return Err(invalid("changed numeric call count or operands"));
            }
            let mut extra = vec![];
            for call in &profile.extra {
                call.validate()?;
                if call.package_slot != self.stdout.package_slot
                    || call.required_interface_hash
                        != crate::semantic_identity::interface_hash(
                            &call.qualified_interface,
                            &call.required_contract_hash,
                            &call.function_signature_hash,
                        )?
                {
                    return Err(invalid("wrong ordered numeric call"));
                }
                extra.push(json!({"kind":"package_call","reference":call}));
            }
            if profile.local.len() != Numeric::operators()?.len() {
                return Err(invalid("wrong local numeric call count"));
            }
            let mut local = Vec::new();
            for call in &profile.local {
                call.validate()?;
                local.push(json!({"kind":"direct_call","reference":call}));
            }
            return Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
                "kind":"stdio_entry","local":local,"extra":extra,
                "storage":{"read_capacity":profile.storage.read_capacity,"grow":"checked_double_before_copy","record":"first_line","tokens":3,"decimal_capacity":profile.storage.decimal_capacity},
                "parse":{"radix":10,"overflow":"reject","iteration":"disjoint_zip","signed":true},
                "process_contract":profile.process_contract,
                "stdout":{"kind":"package_call","reference":self.stdout},
                "write":{"kind":"package_call","reference":self.write},
                "bytes":[],"write_operands":["exclusive_file_borrow","initialized_prefix"]
            }}));
        }
        if let Some(join) = &self.join {
            if self.bytes != b"\n" {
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
            numeric: if let Some(local) = body["local"].as_array() {
                Some(Numeric {
                    storage: NumericStorage {
                        read_capacity: serde_json::from_value(body["storage"]["read_capacity"].clone())?,
                        decimal_capacity: serde_json::from_value(body["storage"]["decimal_capacity"].clone())?,
                    },
                    process_contract: body["process_contract"]
                        .as_str()
                        .ok_or_else(|| invalid("missing process contract"))?
                        .into(),
                    local: local
                        .iter()
                        .map(|r| serde_json::from_value(r["reference"].clone()))
                        .collect::<std::result::Result<_, _>>()?,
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

/// Read the called paths from the match scrutinees. Replaying the entry
/// checks the arguments, bindings and all exit arms against these references.
pub fn output_calls(source: &str) -> Option<Vec<String>> {
    fn path(stmt: &Stmt) -> Option<String> {
        let expr = match stmt {
            Stmt::Local(local) => local.init.as_ref()?.expr.as_ref(),
            Stmt::Expr(expr, None) => expr,
            _ => return None,
        };
        let Expr::Match(branch) = expr else {
            return None;
        };
        let Expr::Call(call) = branch.expr.as_ref() else {
            return None;
        };
        let Expr::Path(path) = call.func.as_ref() else {
            return None;
        };
        if path.qself.is_some() || path.path.segments.len() < 2 {
            return None;
        }
        Some(
            path.path
                .segments
                .iter()
                .map(|s| s.ident.to_string())
                .collect::<Vec<_>>()
                .join("."),
        )
    }
    let block = syn::parse_str::<Block>(source).ok()?;
    match block.stmts.as_slice() {
        [open, write] => Some(vec![path(open)?, path(write)?]),
        [join, Stmt::Expr(Expr::If(_), _), open, write] => {
            Some(vec![path(open)?, path(write)?, path(join)?])
        }
        _ => None,
    }
}

pub(crate) fn source_path(call: &PackageCall) -> Result<syn::Path> {
    call.validate()?;
    syn::parse_str(&call.qualified_interface.replace('.', "::"))
        .map_err(|_| invalid("invalid qualified call path"))
}

/// Project a stdout entry and check both match arms and the use of the same File.
pub fn project_source(
    source: &str,
    [stdout, write]: [PackageCall; 2],
) -> Result<(String, StdioEntry)> {
    let mut block: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid hosted stdio entry"))?;
    let changed =
        || invalid("hosted stdio entry changed its File borrow, literal slice, or exit branches");
    let [Stmt::Local(_), Stmt::Expr(Expr::Match(branch), None)] = block.stmts.as_mut_slice() else {
        return Err(changed());
    };
    let Expr::Call(call) = branch.expr.as_mut() else {
        return Err(changed());
    };
    let Some(Expr::Reference(buffer)) = call.args.iter_mut().nth(1) else {
        return Err(changed());
    };
    let Expr::Index(slice) = buffer.expr.as_mut() else {
        return Err(changed());
    };
    let Expr::Lit(literal) = slice.expr.as_mut() else {
        return Err(changed());
    };
    let syn::Lit::ByteStr(bytes) = &mut literal.lit else {
        return Err(changed());
    };
    if !bytes.suffix().is_empty() {
        return Err(changed());
    }
    // Normalize the literal in place, keeping both the File binding and
    // the name introduced by the successful acquisition arm.
    let value = bytes.value();
    *bytes = LitByteStr::new(&value, bytes.span());
    let acquire = source_path(&stdout)?;
    let send = source_path(&write)?;
    let expected: Block = parse_quote!({
        let mut output = match #acquire() {
            Ok(file) => file,
            Err(_) => return 1,
        };
        match #send(&mut output, &#bytes[..]) {
            Ok(()) => 0,
            Err(_) => 1,
        }
    });
    let text = super::lexical::matched_text(&block, &expected).ok_or_else(changed)?;
    Ok((
        text,
        StdioEntry {
            stdout,
            write,
            join: None,
            numeric: None,
            bytes: value,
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
    fn numeric_pattern_types_follow_the_retained_read_signature() -> Result<()> {
        let owner = "11".repeat(32);
        let pins = ["22".repeat(32), "33".repeat(32)];
        let manifest = super::super::file_acquisition::manifest();
        let text = crate::function_signature_text(&json!({
            "safety":"safe", "parameters":[
                {"name":"file","type":{"borrow":"exclusive","type":{"struct_impl_hash":owner}}},
                {"name":"dst","type":"&mut [U8]"}
            ], "result":{"result":[{"constant_hash":pins[0]},{"constant_hash":pins[1]}]}
        }))?;
        let hash = crate::signature::digest(&manifest, &text);
        let rows = crate::Rows::from([(
            hash.clone(),
            json!({
                "function_signature_hash":hash, "function_signature_content":text,
            }),
        )]);
        let calls = Numeric::operations()?
            .iter()
            .enumerate()
            .map(|(index, role)| {
                let signature = if role == "read" {
                    hash.clone()
                } else {
                    format!("{index:064x}")
                };
                let name = format!("devices.method_{index}");
                let contract = "ab".repeat(32);
                Ok(PackageCall {
                    package_slot: "devices".into(),
                    qualified_interface: name.clone(),
                    required_interface_hash: interface_hash(&name, &contract, &signature)?,
                    required_contract_hash: contract,
                    function_signature_hash: signature,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let mut source = Numeric::input_for(&pins)?.to_token_stream().to_string();
        for (role, call) in Numeric::operations()?.iter().zip(&calls) {
            source = source.replace(
                &format!("operand :: {role} "),
                &format!("{} ", call.qualified_interface.replace('.', " :: ")),
            );
        }
        for (index, (_, role)) in Numeric::operators()?.iter().enumerate() {
            source = source.replace(
                &format!("{role} (left , right)"),
                &format!(r#"call ("{index:064x}", "{hash}", left, right)"#),
            );
        }
        let (profile, _) = Numeric::project(&source, &calls, &hash)?;
        assert_eq!(profile.read_result(&rows, &source)?, pins);
        let resized = source.replace("4096", "1031").replace("; 21]", "; 37]");
        let (changed, _) = Numeric::project(&resized, &calls, &hash)?;
        assert_eq!(changed.storage.read_capacity, 1031);
        assert_eq!(changed.storage.decimal_capacity, 37);
        let entry = StdioEntry {
            stdout: calls[0].clone(),
            write: calls[1].clone(),
            bytes: vec![],
            join: None,
            numeric: Some(changed),
        };
        let mut encoded = entry.canonical_body()?;
        assert_eq!(StdioEntry::from_body(&encoded)?, entry);
        assert_eq!(encoded["body"]["storage"]["read_capacity"], 1031);
        assert_eq!(encoded["body"]["storage"]["decimal_capacity"], 37);
        encoded["body"]["storage"]["decimal_capacity"] = json!(20);
        assert!(StdioEntry::from_body(&encoded).is_err());
        for bad in [
            resized.replace("1031usize", "1030usize"),
            resized.replace("1031", "0"),
            resized.replace("1031", "99999999"),
            resized.replace("; 37]", "; 20]"),
        ] {
            assert_ne!(bad, resized);
            assert!(Numeric::project(&bad, &calls, &hash).is_err());
        }
        let different = source
            .replace("invalid input", "bad expression")
            .replace("'calculate", "'eval");
        assert_ne!(different, source);
        assert_eq!(Numeric::project(&different, &calls, &hash)?.0, profile);
        let mut reordered = syn::parse_str::<Block>(&source).unwrap();
        struct Permute;
        impl VisitMut for Permute {
            fn visit_expr_match_mut(&mut self, m: &mut syn::ExprMatch) {
                visit_mut::visit_expr_match_mut(self, m);
                if m.arms.len() == 5 {
                    m.arms.swap(0, 2);
                }
            }
        }
        Permute.visit_block_mut(&mut reordered);
        let reordered = reordered.to_token_stream().to_string();
        assert_ne!(
            reordered,
            syn::parse_str::<Block>(&source)
                .unwrap()
                .to_token_stream()
                .to_string()
        );
        assert_eq!(Numeric::project(&reordered, &calls, &hash)?.0, profile);
        for altered in [
            source.replace("capacity * 2usize", "capacity"),
            source.replacen("left, right)", "right, left)", 1),
        ] {
            assert_ne!(altered, source);
            assert!(Numeric::project(&altered, &calls, &hash).is_err());
        }
        let wrong = "44".repeat(32);
        assert!(Numeric::project(&source.replacen(&pins[0], &wrong, 1), &calls, &hash).is_err());
        assert!(profile
            .read_result(&rows, &source.replace(&pins[1], &wrong))
            .is_err());
        assert!(Numeric::input_for(&[wrong.clone(), wrong]).is_err());
        Ok(())
    }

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
        let renamed = source.replace("file", "acquired");
        let (renamed, projected) =
            NamedFunctionText::from_stdio_entry(&renamed, &signature, pair.clone()).unwrap();
        assert_eq!(projected, ast);
        assert!(renamed.text.contains("acquired") && renamed.text.contains("output"));
        for changed in [
            source.replace("=> file", "=> output"),
            source.replace("&mut output", "&mut file"),
            source.replace("[..]", "u8[..]"),
        ] {
            assert!(
                NamedFunctionText::from_stdio_entry(&changed, &signature, pair.clone()).is_err()
            );
        }
        let pin = crate::Package::empty(manifest)
            .stage_function_signature(&signature.typed)
            .unwrap();
        let function = SemanticFunction::from_projection(
            &pin,
            ast.clone(),
            &contract,
            "x86_64",
            "linux",
            Some(renamed),
        )
        .unwrap();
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
