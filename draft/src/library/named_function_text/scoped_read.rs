//! Closed typed projection for transient application candidates. Matching
//! shape confers neither disposal evidence nor permission to publish.
use super::{NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{
        file_buffer as io, file_open_active as open, memory_read as ast,
        ordinary_run_frame as frame, DirectCall, PackageCall, AST_ENCODING_VERSION,
    },
    invalid, Result,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, Ident, Pat, Stmt};

pub const HELPER: &str = "scoped_read_result";
pub const ENTRY: &str = "scoped_owned_match";
const MAIN: &str = "() -> ExitStatus";
fn result() -> Value {
    json!({"result":["Unit",{"struct_impl_hash":ast::TRANSFER}]})
}
fn signature() -> String {
    format!("safe (path: ByteSlice) -> {}", result())
}

pub fn covers(v: &Value) -> bool {
    matches!(v["body"]["kind"].as_str(), Some(HELPER | ENTRY))
}

fn transfer(calls: &[PackageCall]) -> Result<Value> {
    let [acquire, read] = io::check_requirements(io::READ, calls)?;
    Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
 "kind":HELPER,"parameters":["ByteSlice"],"result":result(),
 "options":{"type":{"struct_impl_hash":open::OPTIONS},"access":[{"constant_hash":open::ACCESS},"ReadOnly"],"creation":[{"constant_hash":open::CREATION},"OpenExisting"],"truncate":false,"append":false},
 "acquire":{"kind":"package_call","reference":acquire,"arguments":[{"parameter":0},"options"]},
 "failure":{"Err":["cause",0]},"owner":{"struct_impl_hash":open::FILE},
 "storage":{"repeat":[0,"U8",6]},"destination":{"exclusive":"storage[..]"},"file":{"exclusive":"owner"},
 "cursor":["U64",0],"length":["slice::len","destination","U64"],
 "while":{"lt":["cursor","length"],"scrutinee":{"kind":"package_call","reference":read,
 "arguments":["file",{"exclusive":"destination","from":["cursor","USize"]}]},
 "outcome":{"constant_hash":frame::READ_OUTCOME},"error":{"constant_hash":open::ERROR},
 "Bytes":{"add_assign":["cursor","count"]},"Eof":{"Err":["UnexpectedEof","cursor"]},
 "EmptyRequest":{"Err":["UnexpectedEof","cursor"]},"Interrupted":"continue","Err":{"Err":["cause","cursor"]}},
 "tail":{"Ok":"Unit"},"cleanup":"dispose_acquired_owner_after_borrows"}}))
}
fn owned(reference: &DirectCall) -> Result<Value> {
    reference.validate()?;
    if reference.required_contract_hash != ast::PLAIN {
        return Err(invalid("wrong Result requirement"));
    }
    Ok(
        json!({"encoding_version":AST_ENCODING_VERSION,"body":{"kind":ENTRY,
 "scrutinee":{"kind":"direct_call","reference":reference,"arguments":[{"ByteSlice":b"input"}],"result":result()},
 "match":[["Ok(())",0],["Err(_)",1]],"result":"ExitStatus"}}),
    )
}
pub(crate) fn canonical(v: &Value) -> Result<Value> {
    let b = &v["body"];
    let expected = if b["kind"] == HELPER {
        transfer(&[
            serde_json::from_value(b["acquire"]["reference"].clone())?,
            serde_json::from_value(b["while"]["scrutinee"]["reference"].clone())?,
        ])?
    } else {
        owned(&serde_json::from_value(
            b["scrutinee"]["reference"].clone(),
        )?)?
    };
    if &expected != v {
        return Err(invalid("changed scoped Result body"));
    }
    Ok(expected)
}

fn render([options, input, storage, dst, file]: [Ident; 5]) -> Block {
    let rec = format_ident!("Record_{}", open::OPTIONS);
    let transfer = format_ident!("Record_{}", ast::TRANSFER);
    let [access, creation, outcome, error] = [
        open::ACCESS,
        open::CREATION,
        frame::READ_OUTCOME,
        open::ERROR,
    ]
    .map(|h| format_ident!("Constant_{}", h));
    parse_quote!({
        let #options = #rec {
            access: #access::ReadOnly,
            creation: #creation::OpenExisting,
            truncate: false,
            append: false,
        };
        let mut #input = match stdlib::io::open(path, #options) {
            Ok(opened) => opened,
            Err(cause) => return Err(#transfer { cause, transferred: 0u64 }),
        };
        let mut #storage = [0u8; 6];
        let #dst = &mut #storage[..];
        let #file = &mut #input;
        let mut transferred = 0u64;
        let length = slice::len(#dst) as U64;
        while transferred < length {
            match stdlib::io::read(#file, &mut #dst[transferred as USize..]) {
                Ok(#outcome::Bytes(count)) => transferred += count,
                Ok(#outcome::Eof | #outcome::EmptyRequest) =>
                    return Err(#transfer { cause: #error::UnexpectedEof, transferred, }),
                Err(#error::Interrupted) => continue,
                Err(cause) => return Err(#transfer { cause, transferred }),
            }
        }
        Ok(())
    }
    )
}
fn tokens(block: &Block) -> String {
    block.to_token_stream().to_string()
}
fn checked(
    source: &str,
    block: Block,
    sig: String,
    calls: Vec<PackageCall>,
    direct: Vec<ScalarReference>,
    ast: Value,
) -> Result<(NamedFunctionText, Value)> {
    let text = tokens(&block);
    if tokens(&syn::parse_str::<Block>(source).map_err(|_| invalid("invalid Result body"))?) != text
    {
        return Err(invalid("changed scoped Result operand, branch or loan"));
    }
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text,
            scalar_signature: Some(sig),
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: calls,
            scalar_references: direct,
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        ast,
    ))
}
pub fn helper(source: &str, calls: Vec<PackageCall>) -> Result<(NamedFunctionText, Value)> {
    let ast = transfer(&calls)?;
    let block = render(bindings(source)?);
    checked(source, block, signature(), calls, vec![], ast)
}

fn bindings(source: &str) -> Result<[Ident; 5]> {
    let bad = || invalid("missing or shadowed scoped binding");
    let b = syn::parse_str::<Block>(source).map_err(|_| bad())?;
    let mut names = std::collections::BTreeSet::from(
        [
            "path",
            "opened",
            "cause",
            "transferred",
            "length",
            "count",
            "stdlib",
            "slice",
            "Ok",
            "Err",
        ]
        .map(String::from),
    );
    let mut capture = |i: usize| {
        let Some(Stmt::Local(l)) = b.stmts.get(i) else {
            return Err(bad());
        };
        let Pat::Ident(p) = &l.pat else {
            return Err(bad());
        };
        let name = p.ident.to_string();
        if name.starts_with("r#") || !names.insert(name) {
            return Err(bad());
        }
        Ok(p.ident.clone())
    };
    Ok([
        capture(0)?,
        capture(1)?,
        capture(2)?,
        capture(3)?,
        capture(4)?,
    ])
}

/// Replay the independent affine/loop checker on the actual parsed body.
/// Only the five already matched, distinct prefix binders and their uses
/// change spelling. Never rewrite member names, types or qualified paths.
pub fn loan_source(n: &NamedFunctionText) -> Result<String> {
    use syn::visit_mut::VisitMut;
    if !replay(n)?.is_some_and(|v| v["body"]["kind"] == HELPER) {
        return Err(invalid("missing scoped loan source"));
    }
    struct Rename([Ident; 5]);
    impl Rename {
        fn rename(&self, id: &mut Ident) {
            if let Some(i) = self.0.iter().position(|name| name == id) {
                *id = format_ident!("{}", ["options", "input", "storage", "dst", "file"][i]);
            }
        }
    }
    impl VisitMut for Rename {
        fn visit_pat_ident_mut(&mut self, p: &mut syn::PatIdent) {
            self.rename(&mut p.ident)
        }
        fn visit_expr_path_mut(&mut self, p: &mut syn::ExprPath) {
            if p.path.get_ident().is_some() {
                self.rename(&mut p.path.segments[0].ident)
            }
        }
    }
    let mut block =
        syn::parse_str::<Block>(&n.text).map_err(|_| invalid("invalid scoped loan source"))?;
    Rename(bindings(&n.text)?).visit_block_mut(&mut block);
    Ok(tokens(&block))
}

pub fn entry(source: &str, owner: &str, pin: &str) -> Result<(NamedFunctionText, Value)> {
    let package = syn::parse_str::<Ident>(owner).map_err(|_| invalid("invalid local owner"))?;
    let block = parse_quote!({match #package::lexical_read(b"input"){Ok(())=>0,Err(_)=>1,}});
    let reference = DirectCall {
        impl_hash: pin.to_owned(),
        required_contract_hash: ast::PLAIN.into(),
    };
    let ast = owned(&reference)?;
    checked(
        source,
        block,
        MAIN.into(),
        vec![],
        vec![ScalarReference::NominalDirect {
            reference,
            parameters: vec!["ByteSlice".into()],
            result: result().to_string(),
        }],
        ast,
    )
}
pub(super) fn replay(n: &NamedFunctionText) -> Result<Option<Value>> {
    let Some(sig) = n.scalar_signature.as_deref() else {
        return Ok(None);
    };
    let (expected, ast) = if sig == MAIN {
        let [ScalarReference::NominalDirect { reference, .. }] = n.scalar_references.as_slice()
        else {
            return Ok(None);
        };
        let Some((owner, _)) = n
            .text
            .strip_prefix("{ match ")
            .and_then(|s| s.split_once(" :: lexical_read "))
        else {
            return Ok(None);
        };
        entry(&n.text, owner, &reference.impl_hash)?
    } else if n.package_references.len() == 2 && sig == signature() {
        helper(&n.text, n.package_references.clone())?
    } else {
        return Ok(None);
    };
    if &expected != n {
        return Err(invalid("inexact named scoped body"));
    }
    Ok(Some(ast))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic_identity::{body_hash, interface_hash, SemanticFunction};

    fn requirements() -> Vec<PackageCall> {
        [
            (
                "stdlib.io.open",
                "ada4ff75c771cfed282eda33e1c0766035d6578aad8c5ea764c53b1fdd07a7e0",
                ast::PLAIN,
            ),
            (
                "stdlib.io.read",
                "eec74cdfed96840264c98700426a5ec5862d09074308f59e438b5c76abd0ac7d",
                "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907",
            ),
        ]
        .map(|(name, sig, contract)| PackageCall {
            package_slot: "stdlib".into(),
            qualified_interface: name.into(),
            required_interface_hash: interface_hash(name, contract, sig).unwrap(),
            required_contract_hash: contract.into(),
            function_signature_hash: sig.into(),
        })
        .to_vec()
    }

    #[test]
    fn scoped_rows_are_private_even_when_exact() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let source = tokens(&render(
            ["opts", "handle", "scratch", "dest", "receiver"].map(|n| format_ident!("{}", n)),
        ));
        let mut pin = String::new();
        for is_main in [false, true] {
            let (named, body) = if is_main {
                entry(
                    r#"{match app::lexical_read(b"input"){Ok(())=>0,Err(_)=>1,}}"#,
                    "app",
                    &pin,
                )
                .unwrap()
            } else {
                helper(&source, requirements()).unwrap()
            };
            let sig =
                crate::signature::digest(&manifest, named.scalar_signature.as_deref().unwrap());
            let mut function =
                SemanticFunction::new(&sig, body, ast::PLAIN, "x86_64", "linux").unwrap();
            function.named_text = Some(named);
            pin = function.impl_hash.clone();
            let row = function.to_row().unwrap();
            crate::unified_record_proto_json(&manifest, "functions", &pin, &row).unwrap();
            let err = crate::check_semantic_record(
                crate::WireProfile::Unified,
                &manifest,
                "functions",
                &pin,
                &row,
                true,
            )
            .unwrap_err();
            assert!(err.to_string().contains("cannot be published"), "{err}");
        }
    }

    #[test]
    fn scoped_read_identity_is_replayed_before_use() {
        let text = tokens(&render(
            ["opts", "handle", "scratch", "dest", "receiver"].map(|n| format_ident!("{}", n)),
        ));
        let (n, b) = helper(&text, requirements()).unwrap();
        let original = loan_source(&n).unwrap();
        assert_ne!(original, text);
        assert_eq!(helper(&original, requirements()).unwrap().1, b);
        let mut row =
            SemanticFunction::new(&"1".repeat(64), b.clone(), ast::PLAIN, "x86_64", "linux")
                .unwrap();
        row.named_text = Some(n.clone());
        row.validate().unwrap();
        for path in [
            "/body/cleanup",
            "/body/while/Interrupted",
            "/body/while/scrutinee/reference/required_contract_hash",
            "/body/while/scrutinee/arguments/1/from/0",
            "/body/storage/repeat/0",
        ] {
            let mut bad = b.clone();
            *bad.pointer_mut(path).unwrap() = json!("changed");
            assert!(body_hash(&bad).is_err());
        }
        let mut wrong = n.clone();
        wrong.package_references.swap(0, 1);
        assert!(replay(&wrong).is_err());
        row.named_text.as_mut().unwrap().text = text.replace("scratch", "handle");
        assert!(row.validate().is_err());
    }

    #[test]
    fn scoped_owned_match_rejects_stale_pin_and_contract() {
        let source = r#"{match app::lexical_read(b"input"){Ok(())=>0,Err(_)=>1,}}"#;
        let (named, ast) = entry(source, "app", &"a".repeat(64)).unwrap();
        let (other, changed) = entry(source, "app", &"b".repeat(64)).unwrap();
        assert_ne!(body_hash(&ast).unwrap(), body_hash(&changed).unwrap());
        let mut row =
            SemanticFunction::new(&"1".repeat(64), ast, ast::PLAIN, "x86_64", "linux").unwrap();
        row.named_text = Some(named);
        row.validate().unwrap();
        row.named_text = Some(other);
        assert!(row.validate().is_err());
        assert!(entry(source, "elsewhere", &"a".repeat(64)).is_err());
        assert!(entry(&source.replace("=>1", "=>0"), "app", &"a".repeat(64)).is_err());
        row.canonical_body["body"]["scrutinee"]["reference"]["required_contract_hash"] =
            json!("0".repeat(64));
        assert!(body_hash(&row.canonical_body).is_err());
    }
}
