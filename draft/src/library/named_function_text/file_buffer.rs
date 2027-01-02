//! Match scoped ownership, short-read retry and all exits before projection.
use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        file_acquisition, file_buffer as io, file_open_active as open, ordinary_run_frame as frame,
        PackageCall,
    },
    invalid, Result,
};
use quote::format_ident;
use serde_json::Value;
use syn::{parse_quote, Block, Stmt};

/// Discover candidate operands by their use in the two matches. Resolution,
/// the complete body check and evidence validation still follow separately.
pub fn scoped_callees(source: &str) -> Option<[String; 2]> {
    let block = syn::parse_str::<Block>(source).ok()?;
    scoped_operands(&block.stmts)
}

pub(crate) fn scoped_operands(statements: &[Stmt]) -> Option<[String; 2]> {
    fn operand(expr: &syn::Expr) -> Option<String> {
        let syn::Expr::Match(matched) = expr else {
            return None;
        };
        let syn::Expr::Call(call) = matched.expr.as_ref() else {
            return None;
        };
        let syn::Expr::Path(path) = call.func.as_ref() else {
            return None;
        };
        crate::canonical_ast::package_call::qualified_path(path)
    }
    let mut acquisition = None;
    let mut transfer = None;
    for stmt in statements {
        match stmt {
            Stmt::Local(local) => {
                if let Some(path) = local.init.as_ref().and_then(|init| operand(&init.expr)) {
                    if acquisition.replace(path).is_some() {
                        return None;
                    }
                }
            }
            Stmt::Expr(expr, _) => {
                let body = match expr {
                    syn::Expr::While(node) => Some(&node.body),
                    syn::Expr::Loop(node) => Some(&node.body),
                    syn::Expr::Match(_) => None,
                    _ => continue,
                };
                let expr = if let Some(body) = body {
                    let [Stmt::Expr(inner, _)] = body.stmts.as_slice() else {
                        return None;
                    };
                    inner
                } else {
                    expr
                };
                if transfer.replace(operand(expr)?).is_some() {
                    return None;
                }
            }
            _ => {}
        }
    }
    Some([acquisition?, transfer?])
}

fn expected(
    block: &Block,
    signature: &str,
    calls: &[PackageCall],
    opts: Option<&io::ReadOptions>,
    ast: &Value,
) -> Result<Block> {
    let [first, second] = calls else {
        return Err(invalid("expected two File operations"));
    };
    let acquire = frame::slot_path(&first.qualified_interface)?;
    let transfer = frame::slot_path(&second.qualified_interface)?;
    if signature == io::WRITE {
        return Ok(parse_quote!({
            let mut stdout = match #acquire() {
                Ok(file) => file,
                Err(_) => return 2,
            };
            match #transfer(&mut stdout, bytes) {
                Ok(()) => 0,
                Err(_) => 2,
            }
        }));
    }
    let opts = opts.ok_or_else(|| invalid("missing options"))?;
    let (outcome, error) =
        frame::source_results(block).ok_or_else(|| invalid("missing read result variants"))?;
    if ast["body"]["action"]["outcome"] != outcome || ast["body"]["error"] != error {
        return Err(invalid("read arm types differ from selected signatures"));
    }
    let rec = format_ident!("Record_{}", opts.options);
    let [access, creation, outcome, error] = [&opts.access, &opts.creation, &outcome, &error]
        .map(|pin| format_ident!("Constant_{}", pin));
    Ok(parse_quote!({
        let options=#rec{access:#access::ReadOnly,creation:#creation::OpenExisting,truncate:false,append:false,};
        let mut file=match #acquire(path,options){Ok(file)=>file, Err(_)=>return 0,};
        let mut length:USize=0;
        loop {
            match #transfer(&mut file,&mut bytes[length..]){
                Ok(#outcome::Bytes(count))=>{length+=count as USize; if length==slice::len(bytes){return 1;}}
                Ok(#outcome::Eof)=>return length+2,
                Err(#error::Interrupted)=>continue,
                _=>return 0,
            }
        }
    }))
}

impl NamedFunctionText {
    pub fn from_file_buffer(
        source: &str,
        signature: &str,
        calls: Vec<PackageCall>,
        acquisition: frame::Acquisition<'_>,
    ) -> Result<(Self, Value)> {
        let parsed = crate::parse_function_signature(&file_acquisition::manifest(), signature)?;
        let prototype =
            io::prototype(&parsed.typed).ok_or_else(|| invalid("invalid File buffer prototype"))?;
        let block = compound::parse(source)?;
        let opts = (prototype == io::READ)
            .then(|| io::ReadOptions::from_block(&block))
            .transpose()?;
        let ast = io::project(prototype, opts.as_ref(), &calls, acquisition)?;
        let text = compound::render(&block)?;
        let expected = expected(
            &block,
            prototype,
            &calls,
            opts.as_ref(),
            &ast,
        )?;
        let names: &[_] = if prototype == io::WRITE {
            &["bytes"]
        } else {
            &["path", "bytes"]
        };
        // Even identical text can refer to different slots after a
        // parameter permutation. Compare the two scopes independently.
        if (signature != prototype || text != compound::render(&expected)?)
            && !compound::matches_bindings(&compound::parse(&text)?, expected, &parsed, names)?
        {
            return Err(invalid("changed scoped File transfer, cursor or exit"));
        }
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                scalar_signature: Some(signature.to_owned()),
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: calls,
                scalar_references: vec![],
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            ast,
        ))
    }
    pub(super) fn file_buffer_body(
        &self,
        contract: &str,
        acquisition: frame::Acquisition<'_>,
    ) -> Result<Option<Value>> {
        if self.package_references.len() != 2 {
            return Ok(None);
        }
        let Some(sig) = self.scalar_signature.as_deref() else {
            return Ok(None);
        };
        if crate::signature::decode_signature(sig)
            .ok()
            .as_ref()
            .and_then(io::prototype)
            .is_none()
        {
            return Ok(None);
        }
        let (named, ast) = Self::from_file_buffer(
            &self.text,
            sig,
            self.package_references.clone(),
            acquisition,
        )?;
        if named != *self || contract != open::open_contract() {
            return Err(invalid("inconsistent File buffer metadata"));
        }
        Ok(Some(ast))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::bootstrap_stdio_forward::Operation;

    fn rename(call: &PackageCall, name: &str) -> Result<PackageCall> {
        let mut result = call.clone();
        result.qualified_interface = format!("{}.{name}", call.package_slot);
        result.required_interface_hash = crate::semantic_identity::interface_hash(
            &result.qualified_interface,
            &result.required_contract_hash,
            &result.function_signature_hash,
        )?;
        Ok(result)
    }

    #[test]
    fn buffer_checks_the_actual_descriptor_even_for_identical_signatures() -> Result<()> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib");
        let package = crate::load(&root, crate::SUPPORTED_LANGUAGE_VERSIONS, Default::default())?;
        let tables = &package.tables;
        let selected = |name: &str| {
            let (pin, api) = tables["interfaces"].iter().find(|(_, r)| r["name"] == name).unwrap();
            let binding = tables["bindings"].values().find(|r| r["interface_hash"] == *pin).unwrap();
            let call = PackageCall {
                package_slot: "stdlib".into(),
                qualified_interface: name.into(),
                required_interface_hash: pin.clone(),
                function_signature_hash: api["function_signature_hash"].as_str().unwrap().into(),
                required_contract_hash: api["public_contract_hash"].as_str().unwrap().into(),
            };
            (call, &tables["functions"][binding["impl_hash"].as_str().unwrap()])
        };
        let (input, stdin) = selected("stdlib.io.stdin");
        let (output, stdout) = selected("stdlib.io.stdout");
        let (write, writer) = selected("stdlib.io.write_all");
        assert_eq!(input.function_signature_hash, output.function_signature_hash);
        let acquire = rename(&output, "channel.destination")?;
        let transfer = rename(&write, "send")?;
        let source = "{ let mut sink = match stdlib::channel::destination() { Ok(file) => file, Err(_) => return 2, }; match stdlib::send(&mut sink, bytes) { Ok(()) => 0, Err(_) => 2, } }";
        let project = |calls| NamedFunctionText::from_file_buffer(
            source, io::WRITE, calls, frame::Acquisition::Signatures(&tables["function_signatures"]),
        );
        let (named, body) = project(vec![acquire.clone(), transfer.clone()])?;
        assert_eq!(named.package_references.as_slice(), io::decode(&body)?.1);
        // Test the body check separately from publication membership and ABI selection.
        io::check_buffer_provider(&package, &body, &acquire, stdout)?;
        io::check_buffer_provider(&package, &body, &transfer, writer)?;
        assert!(io::check_buffer_provider(&package, &body, &acquire, stdin).is_err());
        assert!(io::check_buffer_provider(&package, &body, &output, stdout).is_err());
        // Change both formal names in the common declaration and the Linux
        // implementation. Keep the actual provider body as an independent
        // source of the selected record, transfer error and cause.
        let mut renamed = package.clone();
        let rename_parameters = |mut typed: Value| {
            typed["parameters"][0]["name"] = serde_json::json!("stream");
            typed["parameters"][1]["name"] = serde_json::json!("payload");
            typed
        };
        let common = rename_parameters(package.function_signature(&serde_json::json!({
            "function_signature_hash":write.function_signature_hash
        }))?.typed);
        let concrete = rename_parameters(package.function_signature(writer)?.typed);
        let pin = renamed.stage_function_signature(&concrete)?;
        let operation = crate::canonical_ast::file_write_all::FileWriteAll::from_body(&writer["canonical_body"])?;
        let text = writer["named_text"]["text"].as_str().unwrap()
            .replace("file", "stream").replace("src", "payload");
        let (named, ast) = NamedFunctionText::from_file_write_all(
            &text, &renamed.retained_function_signature(&pin)?, "stdlib.io.write", operation.writer,
        )?;
        assert_eq!(ast, writer["canonical_body"]);
        let mut provider = crate::semantic_identity::SemanticFunction::from_projection(
            &pin, ast, open::open_contract(), "x86_64", "linux", Some(named),
        )?.to_row()?;
        let mut send = transfer.clone();
        send.function_signature_hash = renamed.stage_function_signature(&common)?;
        let send = rename(&send, "send")?;
        let (_, renamed_body) = NamedFunctionText::from_file_buffer(
            source, io::WRITE, vec![acquire.clone(), send.clone()],
            frame::Acquisition::Signatures(&renamed.tables["function_signatures"]),
        )?;
        assert_ne!(body, renamed_body);
        io::check_buffer_provider(&renamed, &renamed_body, &send, &provider)?;
        assert!(io::check_buffer_provider(&renamed, &renamed_body, &send, writer).is_err());
        provider["canonical_body"]["body"]["error"]["struct_impl_hash"] = serde_json::json!("ce".repeat(32));
        assert!(io::check_buffer_provider(&renamed, &renamed_body, &send, &provider).is_err());
        for (index, ty) in [
            (1, serde_json::json!("&mut [U8]")),
            (0, serde_json::json!({"borrow":"exclusive","type":{"struct_impl_hash":"fe".repeat(32)}})),
        ] {
            let mut bad = common.clone();
            bad["parameters"][index]["type"] = ty;
            let mut changed = send.clone();
            changed.function_signature_hash = renamed.stage_function_signature(&bad)?;
            let changed = rename(&changed, "send")?;
            assert!(NamedFunctionText::from_file_buffer(
                source, io::WRITE, vec![acquire.clone(), changed],
                frame::Acquisition::Signatures(&renamed.tables["function_signatures"]),
            ).is_err());
        }
        assert!(project(vec![output, transfer.clone()]).is_err());
        let mut stale = transfer.clone();
        stale.required_interface_hash = write.required_interface_hash;
        assert!(project(vec![acquire.clone(), stale]).is_err());
        assert!(project(vec![transfer, acquire]).is_err());
        Ok(())
    }

    #[test]
    fn scoped_operands_cover_tail_and_loop_transfers() {
        let prefix = "let stream = match vendor::acquire() {};";
        for expr in ["match other::send() {}", "loop { match other::send() {} }"] {
            let text = format!("{{ {prefix} {expr} }}");
            assert_eq!(scoped_callees(&text), Some(["vendor.acquire".into(), "other.send".into()]));
        }
        let extra = format!("{{ {prefix} match a::send() {{}} match b::send() {{}} }}");
        assert!(scoped_callees(&extra).is_none());
    }

    #[test]
    fn read_options_and_outcome_follow_the_imported_prototypes() -> Result<()> {
        let (owner, options, access, creation, outcome, error) = (
            "10".repeat(32),
            "20".repeat(32),
            "30".repeat(32),
            "40".repeat(32),
            "50".repeat(32),
            "60".repeat(32),
        );
        let slot = "devices.fabric";
        let mut signatures = crate::Rows::new();
        let acquire = frame::test_requirement(
            &mut signatures,
            slot,
            "io.open",
            open::open_contract(),
            open::signature(&owner, "path", "options", &options, &error),
        )?;
        let transfer = frame::test_operation(
            &mut signatures,
            slot,
            Operation::Read,
            &serde_json::json!({"struct_impl_hash":owner}),
            Some(&outcome),
            &error,
        )?;
        let source = format!(
            r#"{{
            let options=Record_{options}{{access:Constant_{access}::ReadOnly,creation:Constant_{creation}::OpenExisting,truncate:false,append:false,}};
            let mut input=match devices::fabric::io::open(path,options){{Ok(file)=>file,Err(_)=>return 0,}};
            let mut used:USize=0;
            loop {{
                match devices::fabric::io::read(&mut input,&mut bytes[used..]){{
                    Ok(Constant_{outcome}::Bytes(count))=>{{used+=count as USize; if used==slice::len(bytes){{return 1;}}}}
                    Ok(Constant_{outcome}::Eof)=>return used+2,
                    Err(Constant_{error}::Interrupted)=>continue,
                    _=>return 0,
                }}
            }}
        }}"#
        );
        let renamed = frame::test_requirement(
            &mut signatures, slot, "io.open", open::open_contract(),
            open::signature(&owner, "filename", "flags", &options, &error),
        )?;
        let (_, mut altered) = NamedFunctionText::from_file_buffer(
            &source, io::READ, vec![renamed.clone(), transfer.clone()],
            frame::Acquisition::Signatures(&signatures),
        )?;
        assert_eq!(io::decode(&altered)?.1[0], renamed);
        assert_eq!(altered["body"]["open_formals"], serde_json::json!(["filename", "flags"]));
        altered["body"]["open_formals"] = serde_json::json!(["flags", "filename"]);
        assert!(io::decode(&altered).is_err());
        let parse = |text: &str| {
            NamedFunctionText::from_file_buffer(
                text,
                io::READ,
                vec![acquire.clone(), transfer.clone()],
                frame::Acquisition::Signatures(&signatures),
            )
        };
        let (_, body) = parse(&source)?;
        assert!(body["body"].get("open_formals").is_none());
        let mut redundant = body.clone();
        redundant["body"]["open_formals"] = serde_json::json!(["path", "options"]);
        assert!(io::decode(&redundant).is_err());
        assert_eq!(io::decode(&body)?.1, [acquire.clone(), transfer.clone()]);
        let paths = source.replace("io::open", "create_handle").replace("io::read", "stream::next");
        let calls = vec![rename(&acquire, "create_handle")?, rename(&transfer, "stream.next")?];
        let (new, projected) = NamedFunctionText::from_file_buffer(
            &paths, io::READ, calls.clone(), frame::Acquisition::Signatures(&signatures),
        )?;
        assert_eq!(io::decode(&projected)?.1.as_slice(), calls);
        assert_eq!(projected["body"]["action"], body["body"]["action"]);
        assert_eq!(new.package_references, calls);
        assert!(parse(&paths).is_err());
        assert!(NamedFunctionText::from_file_buffer(
            &paths.replace("used..", "0.."),
            io::READ, calls, frame::Acquisition::Signatures(&signatures),
        ).is_err());
        let swapped = |text: &str| {
            NamedFunctionText::from_file_buffer(
                text,
                r#"(bytes: ByteSlice, path: "&mut [U8]") -> USize"#,
                vec![acquire.clone(), transfer.clone()],
                frame::Acquisition::Signatures(&signatures),
            )
        };
        assert!(swapped(&source).is_err());
        let renamed = source
            .replace("path", "tmp")
            .replace("bytes", "path")
            .replace("tmp", "bytes");
        assert_eq!(swapped(&renamed)?.1, body);
        for pin in [&options, &outcome, &error] {
            assert!(parse(&source.replace(pin, &"88".repeat(32))).is_err());
        }
        assert!(parse(&source.replace("devices::fabric", "another")).is_err());
        Ok(())
    }

    #[test]
    fn file_buffer_retains_names_and_rejects_changed_binding_or_release() -> Result<()> {
        let source = "{ let mut sink = match devices::fabric::io::stdout() { Ok(file) => file, Err(_) => return 2, }; match devices::fabric::io::write_all(&mut sink, bytes) { Ok(()) => 0, Err(_) => 2, } }";
        let mut signatures = crate::Rows::new();
        let slot = "devices.fabric";
        let owner = serde_json::json!({"structure_name":"devices.fabric.Stream"});
        let calls = vec![
            frame::test_operation(
                &mut signatures,
                slot,
                Operation::Stdout,
                &owner,
                None,
                &"11".repeat(32),
            )?,
            frame::test_operation(
                &mut signatures,
                slot,
                Operation::WriteAll,
                &owner,
                None,
                &"22".repeat(32),
            )?,
        ];
        let acquisition = frame::Acquisition::Signatures(&signatures);
        let parse = |text: &str| {
            NamedFunctionText::from_file_buffer(text, io::WRITE, calls.clone(), acquisition)
        };
        let (named, mut ast) = parse(source)?;
        assert_eq!(ast["body"]["file"], owner);
        let function = crate::semantic_identity::SemanticFunction::from_projection(
            &crate::signature::digest(
                &crate::canonical_ast::file_acquisition::manifest(),
                io::WRITE,
            ),
            ast.clone(),
            open::open_contract(),
            "x86_64",
            "linux",
            Some(named.clone()),
        )
        .unwrap();
        let row = function.to_row().unwrap();
        let bytes = crate::record::encode_unified_function_row(&function.impl_hash, &row).unwrap();
        assert!(crate::record::decode_unified_function_row(&bytes).is_err());
        let restored =
            crate::record::decode_function_with_signatures(&bytes, None, acquisition).unwrap();
        assert_eq!(restored, (function.impl_hash, row));
        let (renamed, same) =
            parse(&source.replace("sink", "output").replace("file", "bytes")).unwrap();
        assert!(renamed.text.contains("output") && named.text.contains("sink"));
        assert!(renamed.text.contains("Ok(bytes) => bytes"));
        assert_eq!(ast, same);
        let parameter = "(output: ByteSlice) -> I32";
        let (alternate, body) = NamedFunctionText::from_file_buffer(
            &source.replace("bytes", "output"),
            parameter,
            calls.clone(),
            acquisition,
        )
        .unwrap();
        assert_eq!(body, ast);
        assert_eq!(alternate.scalar_signature.as_deref(), Some(parameter));
        assert_eq!(
            alternate
                .file_buffer_body(open::open_contract(), acquisition)
                .unwrap(),
            Some(body)
        );
        assert!(
            NamedFunctionText::from_file_buffer(source, parameter, calls.clone(), acquisition)
                .is_err()
        );
        assert!(parse(&source.replace("Ok(file)", "Ok(fd)")).is_err());
        assert_eq!(parse(&named.text).unwrap().0, named);
        assert!(parse(&source.replace("sink", "bytes")).is_err());
        assert!(named
            .file_buffer_body(&"0".repeat(64), acquisition)
            .is_err());
        assert_eq!(io::decode(&ast).unwrap().1.as_slice(), calls);
        assert_eq!(
            named.file_buffer_body(open::open_contract(), acquisition).unwrap(),
            Some(ast.clone())
        );
        let commented = format!(
            "// stdlib {} inputs {}\n{}",
            "0".repeat(64),
            "1".repeat(64),
            named.text
        );
        assert_eq!(parse(&commented).unwrap(), (named.clone(), ast.clone()));
        assert!(named.text.starts_with('{'));
        let mut annotated = named.clone();
        annotated.text = commented;
        assert!(annotated
            .file_buffer_body(open::open_contract(), acquisition)
            .is_err());
        for (edge, reference) in ["acquire", "transfer"].into_iter().zip(&calls) {
            assert_eq!(
                ast["body"][edge],
                serde_json::json!({"kind":"package_call","reference":reference})
            );
        }
        let mut forged = ast.clone();
        forged["body"]["file"] = Value::String("1".repeat(64));
        assert!(io::decode(&forged).is_err());
        let mut selected = ast.clone();
        selected["body"]["provider_inputs"] = Value::String("0".repeat(64));
        assert!(io::decode(&selected).is_err());
        let mut bound = ast.clone();
        bound["body"]["transfer"]["implementation"] = Value::String("0".repeat(64));
        assert!(io::decode(&bound).is_err());
        let mut changed = calls.clone();
        changed[0].required_contract_hash = "0".repeat(64);
        assert!(io::project(io::WRITE, None, &changed, acquisition).is_err());
        ast["body"]["release"] = Value::Null;
        assert!(io::decode(&ast).is_err());
        let mut swapped = calls;
        swapped.reverse();
        assert!(io::project(io::WRITE, None, &swapped, acquisition).is_err());
        Ok(())
    }
}
