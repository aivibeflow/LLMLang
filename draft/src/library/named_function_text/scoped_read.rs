//! Closed typed projection for transient application candidates. Matching
//! shape confers neither disposal evidence nor permission to publish.
use super::{NamedFunctionText, ScalarReference, TEXT_VERSION};
use crate::{
    canonical_ast::{
        file_buffer as io, memory_read as ast, ordinary_run_frame as frame, DirectCall,
        PackageCall, AST_ENCODING_VERSION,
    },
    invalid, Result,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, Ident, Pat, Stmt};

pub const HELPER: &str = "scoped_read_result";
pub const ENTRY: &str = "scoped_owned_match";
pub const ENTRY_SIGNATURE: &str = "() -> ExitStatus";
const PREFIX: &str = "safe (path: ByteSlice) -> ";

pub struct Types {
    pub transfer: String,
    pub outcome: String,
    pub error: String,
}
fn pin(value: &Value) -> Result<&str> {
    let id = value
        .as_str()
        .ok_or_else(|| invalid("missing scoped read type"))?;
    crate::check_hash(id)?;
    Ok(id)
}
fn result_pin(result: &Value) -> Result<&str> {
    pin(&result["result"][1]["struct_impl_hash"])
}
pub fn transfer_hash(ast: &Value) -> Result<&str> {
    let b = &ast["body"];
    match b["kind"].as_str() {
        Some(HELPER) => result_pin(&b["result"]),
        Some(ENTRY) => result_pin(&b["scrutinee"]["result"]),
        _ => Err(invalid("missing scoped read result")),
    }
}
pub fn types(ast: &Value) -> Result<Types> {
    let body = &ast["body"];
    if body["kind"] != HELPER {
        return Err(invalid("expected scoped helper"));
    }
    Ok(Types {
        transfer: transfer_hash(ast)?.into(),
        outcome: pin(&body["while"]["outcome"]["constant_hash"])?.into(),
        error: pin(&body["while"]["error"]["constant_hash"])?.into(),
    })
}
fn result(transfer: &str) -> Value {
    json!({"result":["Unit",{"struct_impl_hash":transfer}]})
}
fn signature(transfer: &str) -> String {
    format!("{PREFIX}{}", result(transfer))
}
fn named_transfer(n: &NamedFunctionText) -> Option<String> {
    if n.package_references.len() != 2 {
        return None;
    }
    let sig = n.scalar_signature.as_deref()?;
    let declared: Value = serde_json::from_str(sig.strip_prefix(PREFIX)?).ok()?;
    let hash = result_pin(&declared).ok()?;
    (sig == signature(hash)).then(|| hash.to_owned())
}

pub fn covers(v: &Value) -> bool {
    matches!(v["body"]["kind"].as_str(), Some(HELPER | ENTRY))
}

// STEP models a live suffix (p < n) of an addressable Linux x86-64 slice.
// An empty destination needs a separate zero-iteration argument.
fn checked_extent(length: Option<u64>) -> Result<u64> {
    length.filter(|n| *n > 0 && *n <= i64::MAX as u64)
        .ok_or_else(|| invalid("expected a nonempty addressable scoped read buffer"))
}

#[derive(Clone, Copy)]
pub struct Storage {
    pub byte: u8,
    pub extent: u64,
}

/// Preserve the spelling of both validated literals for named replay.
/// The caller still compares the containing binding and following loans.
pub fn source_storage(block: &Block) -> Result<(Storage, &syn::ExprRepeat)> {
    let bad = || invalid("missing scoped read initializer");
    let Some(Stmt::Local(local)) = block.stmts.get(2) else { return Err(bad()) };
    let syn::Expr::Repeat(array) = &*local.init.as_ref().ok_or_else(bad)?.expr else {
        return Err(bad());
    };
    let (byte, count) = crate::canonical_ast::byte_expression_source::byte_repeat(array)?;
    Ok((Storage { byte, extent: checked_extent(Some(count))? }, array))
}

fn repeat(body: &Value) -> Result<Storage> {
    let operands = &body["storage"]["repeat"];
    Ok(Storage {
        byte: serde_json::from_value(operands[0].clone())?,
        extent: checked_extent(operands[2].as_u64())?,
    })
}

pub fn storage(ast: &Value) -> Result<Storage> {
    if ast["body"]["kind"] != HELPER {
        return Err(invalid("expected scoped read helper"));
    }
    canonical(ast)?;
    repeat(&ast["body"])
}

fn transfer(
    buffer: Storage,
    opts: &io::ReadOptions,
    types: &Types,
    calls: &[PackageCall],
    acquisition: frame::Acquisition<'_>,
) -> Result<Value> {
    let [acquire, read] = io::check_requirements(io::READ, calls)?;
    if let frame::Acquisition::Signatures(_) = acquisition {
        let (outcome, error) = acquisition.read_types(read)?;
        if outcome != types.outcome || error != types.error {
            return Err(invalid(
                "scoped read constants differ from the selected signature",
            ));
        }
    }
    let opening = acquisition.scoped_inputs(acquire, read, &opts.options, &types.outcome, &types.error)?;
    Ok(opening.retain(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
 "kind":HELPER,"parameters":["ByteSlice"],"result":result(&types.transfer),
 "options":{"type":{"struct_impl_hash":opts.options},"access":[{"constant_hash":opts.access},"ReadOnly"],"creation":[{"constant_hash":opts.creation},"OpenExisting"],"truncate":false,"append":false},
 "acquire":{"kind":"package_call","reference":acquire,"arguments":[{"parameter":0},"options"]},
 "failure":{"Err":["cause",0]},"owner":opening.owner,
 "storage":{"repeat":[buffer.byte,"U8",buffer.extent]},"destination":{"exclusive":"storage[..]"},"file":{"exclusive":"owner"},
 "cursor":["U64",0],"length":["slice::len","destination","U64"],
 "while":{"lt":["cursor","length"],"scrutinee":{"kind":"package_call","reference":read,
 "arguments":["file",{"exclusive":"destination","from":["cursor","USize"]}]},
 "outcome":{"constant_hash":&types.outcome},"error":{"constant_hash":&types.error},
 "Bytes":{"add_assign":["cursor","count"]},"Eof":{"Err":["UnexpectedEof","cursor"]},
 "EmptyRequest":{"Err":["UnexpectedEof","cursor"]},"Interrupted":"continue","Err":{"Err":["cause","cursor"]}},
 "tail":{"Ok":"Unit"},"cleanup":"dispose_acquired_owner_after_borrows"}})))
}
/// The call carries the Linux byte path without the native terminator.
fn operand(body: &Value) -> Result<Vec<u8>> {
    let path: Vec<u8> = serde_json::from_value(body["scrutinee"]["arguments"][0]["ByteSlice"].clone())?;
    if path.contains(&0) {
        return Err(invalid("scoped file path contains NUL"));
    }
    Ok(path)
}

/// Only expose the literal after validating the entire call and result match.
pub fn entry_path(ast: &Value) -> Result<Vec<u8>> {
    if ast["body"]["kind"] != ENTRY {
        return Err(invalid("expected scoped read entry"));
    }
    canonical(ast)?;
    operand(&ast["body"])
}

fn owned(reference: &DirectCall, transfer: &str, path: &[u8]) -> Result<Value> {
    crate::check_hash(transfer)?;
    reference.validate()?;
    if reference.required_contract_hash != ast::plain_contract() {
        return Err(invalid("wrong Result requirement"));
    }
    Ok(
        json!({"encoding_version":AST_ENCODING_VERSION,"body":{"kind":ENTRY,
 "scrutinee":{"kind":"direct_call","reference":reference,"arguments":[{"ByteSlice":path}],"result":result(transfer)},
 "match":[["Ok(())",0],["Err(_)",1]],"result":"ExitStatus"}}),
    )
}
pub(crate) fn canonical(v: &Value) -> Result<Value> {
    let b = &v["body"];
    let expected = if b["kind"] == HELPER {
        let options = &b["options"];
        let opts = io::ReadOptions::from_action(&json!({
            "options":options["type"]["struct_impl_hash"],
            "access":[options["access"][0]["constant_hash"]],
            "creation":[options["creation"][0]["constant_hash"]]
        }))?;
        transfer(
            repeat(b)?,
            &opts,
            &types(v)?,
            &[
                serde_json::from_value(b["acquire"]["reference"].clone())?,
                serde_json::from_value(b["while"]["scrutinee"]["reference"].clone())?,
            ],
            frame::Acquisition::Body(v),
        )?
    } else {
        owned(
            &serde_json::from_value(b["scrutinee"]["reference"].clone())?,
            transfer_hash(v)?,
            &operand(b)?,
        )?
    };
    if &expected != v {
        return Err(invalid("changed scoped Result body"));
    }
    Ok(expected)
}

fn render(
    initializer: &syn::ExprRepeat,
    [acquire, read]: [syn::Path; 2],
    opts: &io::ReadOptions,
    types: &Types,
    [options, input, storage, dst, file]: [Ident; 5],
) -> Block {
    let rec = format_ident!("Record_{}", opts.options);
    let transfer = format_ident!("Record_{}", types.transfer);
    let [access, creation, outcome, error] =
        [&opts.access, &opts.creation, &types.outcome, &types.error]
            .map(|h| format_ident!("Constant_{}", h));
    parse_quote!({
        let #options = #rec {
            access: #access::ReadOnly,
            creation: #creation::OpenExisting,
            truncate: false,
            append: false,
        };
        let mut #input = match #acquire(path, #options) {
            Ok(opened) => opened,
            Err(cause) => return Err(#transfer { cause, transferred: 0u64 }),
        };
        let mut #storage = #initializer;
        let #dst = &mut #storage[..];
        let #file = &mut #input;
        let mut transferred = 0u64;
        let length = slice::len(#dst) as U64;
        while transferred < length {
            match #read(#file, &mut #dst[transferred as USize..]) {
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
fn checked<T>(
    source: &str,
    block: Block,
    sig: String,
    calls: Vec<PackageCall>,
    direct: Vec<ScalarReference>,
    ast: T,
) -> Result<(NamedFunctionText, T)> {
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
pub fn helper(
    source: &str,
    calls: Vec<PackageCall>,
    acquisition: frame::Acquisition<'_>,
    hash: &str,
) -> Result<(NamedFunctionText, Value)> {
    let (block, opts, types, buffer) = read_block(source, &calls, hash)?;
    let ast = transfer(buffer, &opts, &types, &calls, acquisition)?;
    checked(source, block, signature(hash), calls, vec![], ast)
}

fn read_block(
    source: &str,
    calls: &[PackageCall],
    hash: &str,
) -> Result<(Block, io::ReadOptions, Types, Storage)> {
    let [acquire, read] = io::check_requirements(io::READ, calls)?;
    let paths = [
        frame::slot_path(&acquire.qualified_interface)?,
        frame::slot_path(&read.qualified_interface)?,
    ];
    let block = syn::parse_str(source).map_err(|_| invalid("invalid scoped read body"))?;
    let opts = io::ReadOptions::from_block(&block)?;
    crate::check_hash(hash)?;
    let (outcome, error) =
        frame::source_results(&block).ok_or_else(|| invalid("missing scoped read constants"))?;
    let types = Types {
        transfer: hash.into(),
        outcome,
        error,
    };
    let names = bindings(&block, &acquire.package_slot)?;
    let (buffer, initializer) = source_storage(&block)?;
    Ok((render(initializer, paths, &opts, &types, names), opts, types, buffer))
}

fn bindings(b: &Block, slot: &str) -> Result<[Ident; 5]> {
    let bad = || invalid("missing or shadowed scoped binding");
    let mut names = std::collections::BTreeSet::from(
        [
            "path",
            "opened",
            "cause",
            "transferred",
            "length",
            "count",
            slot.split('.').next().ok_or_else(bad)?,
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
pub fn loan_source(n: &NamedFunctionText, acquisition: frame::Acquisition<'_>) -> Result<String> {
    use syn::visit_mut::VisitMut;
    if !replay(n, acquisition)?.is_some_and(|v| v["body"]["kind"] == HELPER) {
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
    let [acquire, _] = io::check_requirements(io::READ, &n.package_references)?;
    Rename(bindings(&block, &acquire.package_slot)?).visit_block_mut(&mut block);
    Ok(tokens(&block))
}

/// Extract the selected path from the complete owned-result match.
/// The caller still has to resolve the exact local binding.
pub fn entry_callee(source: &str) -> Option<(String, String)> {
    let (owner, member, _, _) = entry_match(source)?;
    Some((owner, member))
}

fn entry_match(source: &str) -> Option<(String, String, Block, Vec<u8>)> {
    let block = syn::parse_str::<Block>(source).ok()?;
    let [Stmt::Expr(syn::Expr::Match(matched), None)] = block.stmts.as_slice() else {
        return None;
    };
    let syn::Expr::Call(call) = matched.expr.as_ref() else {
        return None;
    };
    let syn::Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    let name = crate::canonical_ast::package_call::qualified_path(path)?;
    let (owner, member) = name.rsplit_once('.')?;
    crate::unified_imports::qualified_segments(&name).ok()?;
    let syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::ByteStr(literal), .. }) = call.args.first()? else {
        return None;
    };
    let bytes = literal.value();
    if !literal.suffix().is_empty() || bytes.contains(&0) {
        return None;
    }
    let expected: Block = parse_quote!({match #path(#literal){Ok(())=>0,Err(_)=>1,}});
    (tokens(&block) == tokens(&expected)).then(|| (owner.into(), member.into(), expected, bytes))
}

pub fn entry(
    source: &str,
    owner: &str,
    pin: &str,
    transfer: &str,
) -> Result<(NamedFunctionText, Value)> {
    let (_, _, block, bytes) = entry_match(source)
        .filter(|(package, _, _, _)| package == owner)
        .ok_or_else(|| invalid("invalid scoped local result call"))?;
    let reference = DirectCall {
        impl_hash: pin.to_owned(),
        required_contract_hash: ast::plain_contract().into(),
    };
    let ast = owned(&reference, transfer, &bytes)?;
    checked(
        source,
        block,
        ENTRY_SIGNATURE.into(),
        vec![],
        vec![ScalarReference::NominalDirect {
            reference,
            parameters: vec!["ByteSlice".into()],
            result: result(transfer).to_string(),
        }],
        ast,
    )
}
pub(super) fn matches_signature(n: &NamedFunctionText) -> Result<bool> {
    if let Some(hash) = named_transfer(n) {
        io::check_requirements(io::READ, &n.package_references)?;
        let expected = checked(
            &n.text,
            read_block(&n.text, &n.package_references, &hash)?.0,
            signature(&hash),
            n.package_references.clone(),
            vec![],
            (),
        )?;
        if expected.0 != *n {
            return Err(invalid("inexact named scoped body"));
        }
        return Ok(true);
    }
    Ok(replay(n, frame::Acquisition::Unresolved)?.is_some())
}

pub(super) fn replay(
    n: &NamedFunctionText,
    acquisition: frame::Acquisition<'_>,
) -> Result<Option<Value>> {
    let Some(sig) = n.scalar_signature.as_deref() else {
        return Ok(None);
    };
    let (expected, ast) = if sig == ENTRY_SIGNATURE {
        let [ScalarReference::NominalDirect {
            reference, result, ..
        }] = n.scalar_references.as_slice()
        else {
            return Ok(None);
        };
        let Some((owner, _)) = entry_callee(&n.text) else {
            return Ok(None);
        };
        let declared: Value = serde_json::from_str(result)?;
        entry(&n.text, &owner, &reference.impl_hash, result_pin(&declared)?)?
    } else if let Some(hash) = named_transfer(n) {
        helper(&n.text, n.package_references.clone(), acquisition, &hash)?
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
    use crate::named_function_text::scoped_callees;
    use super::*;
    use crate::canonical_ast::{io_prototype as forward, file_open_active};
    use crate::semantic_identity::{body_hash, SemanticFunction};

    fn fixture_types() -> Types {
        Types {
            transfer: "a1".repeat(32),
            outcome: "a2".repeat(32),
            error: "a3".repeat(32),
        }
    }

    fn fixture() -> Result<(String, Vec<PackageCall>, crate::Rows)> {
        let types = fixture_types();
        let opts = io::ReadOptions {
            options: "b1".repeat(32),
            access: "b2".repeat(32),
            creation: "b3".repeat(32),
        };
        let owner = "c1".repeat(32);
        let mut signatures = crate::Rows::new();
        let calls = vec![
            frame::test_requirement(
                &mut signatures,
                "stdlib",
                "io.open",
                ast::plain_contract(),
                file_open_active::signature(&owner, "path", "options", &opts.options, &types.error),
            )?,
            frame::test_operation(
                &mut signatures,
                "stdlib",
                forward::Operation::Read,
                &json!({"struct_impl_hash":owner}),
                Some(&types.outcome),
                &types.error,
            )?,
        ];
        let source = tokens(&render(
            &parse_quote!([0u8; 6]),
            [parse_quote!(stdlib::io::open), parse_quote!(stdlib::io::read)],
            &opts,
            &types,
            ["opts", "handle", "scratch", "dest", "receiver"].map(|n| format_ident!("{}", n)),
        ));
        Ok((source, calls, signatures))
    }

    #[test]
    fn scoped_operands_follow_match_scrutinees() {
        let source = "{ let open = other::read(); let x = match a::fs::acquire() {};
            while valid { match b::fetch() {} } }";
        assert_eq!(
            scoped_callees(source),
            Some(["a.fs.acquire".into(), "b.fetch".into()])
        );
        for changed in [
            source.replace("b::fetch", "fetch"),
            source.replace("b::fetch", "b::fetch::<U8>"),
            source.replace("while valid", "let y = match a::second() {}; while valid"),
            source.replace(
                "while valid",
                "while ok { match b::fetch() {} } while valid",
            ),
        ] {
            assert!(scoped_callees(&changed).is_none());
        }
        let (source, calls, signatures) = fixture().unwrap();
        let changed = source.replace("read (", "fetch (");
        assert_eq!(scoped_callees(&changed).unwrap()[1], "stdlib.io.fetch");
        assert!(helper(
            &changed,
            calls,
            frame::Acquisition::Signatures(&signatures),
            &fixture_types().transfer
        )
        .is_err());
    }

    #[test]
    fn scoped_read_replays_renamed_paths_with_exact_pins() -> Result<()> {
        let (source, mut calls, signatures) = fixture()?;
        let source = source.replace("io :: open", "device").replace("io :: read", "stream :: next");
        let acquisition = frame::Acquisition::Signatures(&signatures);
        let mut stale = calls.clone();
        for (call, name) in calls.iter_mut().zip(["stdlib.device", "stdlib.stream.next"]) {
            call.qualified_interface = name.into();
            call.required_interface_hash = crate::semantic_identity::interface_hash(
                name, &call.required_contract_hash, &call.function_signature_hash,
            )?;
        }
        let (named, body) = helper(&source, calls.clone(), acquisition, &fixture_types().transfer)?;
        assert_eq!(replay(&named, acquisition)?, Some(canonical(&body)?));
        assert_eq!(named.package_references, calls);
        stale[0].qualified_interface = calls[0].qualified_interface.clone();
        stale[1] = calls[1].clone();
        assert!(helper(&source, stale, acquisition, &fixture_types().transfer).is_err());
        calls.swap(0, 1);
        assert!(helper(&source, calls, acquisition, &fixture_types().transfer).is_err());
        Ok(())
    }

    #[test]
    fn scoped_rows_are_private_even_when_exact() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let (source, calls, signatures) = fixture().unwrap();
        let mut pin = String::new();
        for is_main in [false, true] {
            let (named, body) = if is_main {
                entry(
                    r#"{match app::lexical_read(b"input"){Ok(())=>0,Err(_)=>1,}}"#,
                    "app",
                    &pin,
                    &fixture_types().transfer,
                )
                .unwrap()
            } else {
                helper(
                    &source,
                    calls.clone(),
                    frame::Acquisition::Signatures(&signatures),
                    &fixture_types().transfer,
                )
                .unwrap()
            };
            let sig =
                crate::signature::digest(&manifest, named.scalar_signature.as_deref().unwrap());
            let function = SemanticFunction::from_projection(
                &sig,
                body,
                ast::plain_contract(),
                "x86_64",
                "linux",
                Some(named),
            )
            .unwrap();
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
        let (text, calls, signatures) = fixture().unwrap();
        let acquisition = frame::Acquisition::Signatures(&signatures);
        let (n, b) = helper(&text, calls.clone(), acquisition, &fixture_types().transfer).unwrap();
        let fixture = fixture_types();
        let new_hash = "ab".repeat(32);
        let changed = text.replace(&fixture.transfer, &new_hash);
        assert!(helper(&changed, calls.clone(), acquisition, &fixture.transfer).is_err());
        let (renamed, body) = helper(&changed, calls.clone(), acquisition, &new_hash).unwrap();
        assert_eq!(transfer_hash(&body).unwrap(), new_hash);
        assert_eq!(replay(&renamed, acquisition).unwrap(), Some(body));
        for pin in [fixture.outcome, fixture.error] {
            assert!(helper(
                &text.replace(&pin, &new_hash),
                calls.clone(),
                acquisition,
                &fixture.transfer
            )
            .is_err());
        }
        let original = loan_source(&n, acquisition).unwrap();
        assert_ne!(original, text);
        assert_eq!(
            helper(
                &original,
                calls.clone(),
                acquisition,
                &fixture_types().transfer
            )
            .unwrap()
            .1,
            b
        );
        let mut row = SemanticFunction::from_projection(
            &"1".repeat(64),
            b.clone(),
            ast::plain_contract(),
            "x86_64",
            "linux",
            Some(n.clone()),
        )
        .unwrap();
        row.validate().unwrap();
        for length in [json!(0), json!(-1), json!(1u64 << 63), json!("17")] {
            let mut bad = b.clone();
            bad["body"]["storage"]["repeat"][2] = length;
            assert!(body_hash(&bad).is_err());
        }
        for byte in [json!(-1), json!(256), json!(true), json!("1")] {
            let mut bad = b.clone();
            bad["body"]["storage"]["repeat"][0] = byte;
            assert!(body_hash(&bad).is_err());
        }
        let mut changed = row.clone();
        changed.canonical_body["body"]["storage"]["repeat"][0] = json!(255);
        assert_eq!(storage(&changed.canonical_body).unwrap().byte, 255);
        assert!(changed.validate().is_err());
        let mut stale = row.clone();
        stale.canonical_body["body"]["storage"]["repeat"][2] = json!(17);
        assert_eq!(storage(&stale.canonical_body).unwrap().extent, 17);
        assert!(stale.validate().is_err());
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
        assert!(replay(&wrong, acquisition).is_err());
        row.named_text.as_mut().unwrap().text = text.replace("scratch", "handle");
        assert!(row.validate().is_err());
    }

    #[test]
    fn scoped_read_replays_selected_nominal_types() -> Result<()> {
        let opts = io::ReadOptions {
            options: "11".repeat(32),
            access: "22".repeat(32),
            creation: "33".repeat(32),
        };
        let types = Types {
            transfer: "44".repeat(32),
            outcome: "55".repeat(32),
            error: "66".repeat(32),
        };
        let owner = "77".repeat(32);
        let mut rows = crate::Rows::new();
        let open =
            file_open_active::signature(&owner, "location", "settings", &opts.options, &types.error);
        let read = crate::function_signature_text(&json!({
            "safety":"safe",
            "parameters":[
                {"name":"handle","type":{"borrow":"exclusive","type":{"struct_impl_hash":owner}}},
                {"name":"payload","type":"&mut [U8]"}
            ],
            "result":{"result":[{"constant_hash":types.outcome},{"constant_hash":types.error}]}
        }))?;
        let calls = vec![
            frame::test_requirement(&mut rows, "storage", "io.open", ast::plain_contract(), open)?,
            frame::test_requirement(
                &mut rows,
                "storage",
                "io.read",
                &crate::semantic_identity::ensures_contract("read_writes_prefix(payload)"),
                read,
            )?,
        ];
        let source = tokens(&render(
            &parse_quote!([0u8; 6]),
            [parse_quote!(storage::io::open), parse_quote!(storage::io::read)],
            &opts,
            &types,
            ["opts", "handle", "scratch", "dest", "receiver"].map(|n| format_ident!("{}", n)),
        ));
        let acquisition = frame::Acquisition::Signatures(&rows);
        let (named, body) = helper(&source, calls, acquisition, &types.transfer)?;
        assert_eq!(body["body"]["owner"]["struct_impl_hash"], owner);
        assert_eq!(body["body"]["read_formals"], json!(["handle", "payload"]));
        for names in [json!(["payload", "handle"]), json!(["handle", "dst"]), Value::Null] {
            let mut changed = body.clone();
            changed["body"]["read_formals"] = names;
            assert!(canonical(&changed).is_err());
        }
        let mut stale = named.clone();
        let read = &mut stale.package_references[1];
        read.required_contract_hash = crate::canonical_ast::file_transfer::read_prefix().into();
        read.required_interface_hash = crate::semantic_identity::interface_hash(
            &read.qualified_interface, &read.required_contract_hash, &read.function_signature_hash,
        )?;
        assert!(replay(&stale, acquisition).is_err());
        assert_eq!(body["body"]["open_formals"], json!(["location", "settings"]));
        for names in [json!(["settings", "location"]), json!(["location", "location"]),
                      json!(["location"]), json!(["a::b", "settings"]), Value::Null] {
            let mut stale = body.clone();
            stale["body"]["open_formals"] = names;
            assert!(canonical(&stale).is_err());
        }
        let mut missing = body.clone();
        missing["body"].as_object_mut().unwrap().remove("open_formals");
        assert!(canonical(&missing).is_err());
        assert_eq!(replay(&named, acquisition)?, Some(canonical(&body)?));
        rows.remove(&named.package_references[1].function_signature_hash);
        assert!(replay(&named, frame::Acquisition::Signatures(&rows)).is_err());
        let mut stale = body;
        stale["body"]["while"]["outcome"]["constant_hash"] = json!("88".repeat(32));
        assert!(canonical(&stale).is_err());
        Ok(())
    }

    #[test]
    fn owned_match_tracks_the_authored_callee() {
        let source = r#"{match tools::staging::load_bytes(b"input"){Ok(())=>0,Err(_)=>1,}}"#;
        let (named, body) =
            entry(source, "tools.staging", &"e".repeat(64), &fixture_types().transfer).unwrap();
        assert_eq!(replay(&named, frame::Acquisition::Unresolved).unwrap(), Some(body.clone()));
        assert_eq!(entry_callee(source), Some(("tools.staging".into(), "load_bytes".into())));
        for wrong in ["::tools::staging::load_bytes", "load_bytes", "tools::staging::f::<U8>"] {
            assert!(entry_callee(&source.replace("tools::staging::load_bytes", wrong)).is_none());
        }
        let changed = source.replace("input", r"dir/\xff.bin");
        let (renamed, revised) =
            entry(&changed, "tools.staging", &"e".repeat(64), &fixture_types().transfer).unwrap();
        assert_eq!(entry_path(&revised).unwrap(), b"dir/\xff.bin");
        assert_ne!(body_hash(&body).unwrap(), body_hash(&revised).unwrap());
        assert_eq!(replay(&renamed, frame::Acquisition::Unresolved).unwrap(), Some(revised));
        for bad in [r#"b"in\0put""#, r#"b"input"suffix"#, "alias", r#"b"x", b"y""#] {
            assert!(entry_callee(&source.replace(r#"b"input""#, bad)).is_none());
        }
        for bad in [json!([0]), json!([256]), json!([-1]), json!("input")] {
            let mut stale = body.clone();
            stale["body"]["scrutinee"]["arguments"][0]["ByteSlice"] = bad;
            assert!(entry_path(&stale).is_err());
        }
    }

    #[test]
    fn scoped_owned_match_rejects_stale_pin_and_contract() {
        let source = r#"{match app::lexical_read(b"input"){Ok(())=>0,Err(_)=>1,}}"#;
        let (named, ast) =
            entry(source, "app", &"a".repeat(64), &fixture_types().transfer).unwrap();
        let (other, changed) =
            entry(source, "app", &"b".repeat(64), &fixture_types().transfer).unwrap();
        assert_ne!(body_hash(&ast).unwrap(), body_hash(&changed).unwrap());
        let mut row = SemanticFunction::from_projection(
            &"1".repeat(64),
            ast,
            ast::plain_contract(),
            "x86_64",
            "linux",
            Some(named),
        )
        .unwrap();
        row.validate().unwrap();
        row.named_text = Some(other);
        assert!(row.validate().is_err());
        assert!(entry(
            source,
            "elsewhere",
            &"a".repeat(64),
            &fixture_types().transfer
        )
        .is_err());
        assert!(entry(
            &source.replace("=>1", "=>0"),
            "app",
            &"a".repeat(64),
            &fixture_types().transfer
        )
        .is_err());
        row.canonical_body["body"]["scrutinee"]["reference"]["required_contract_hash"] =
            json!("0".repeat(64));
        assert!(body_hash(&row.canonical_body).is_err());
    }
}
