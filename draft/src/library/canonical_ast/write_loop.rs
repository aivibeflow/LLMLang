//! Linux raw writes over a shared literal, with a loop-carried USize offset.
use super::{PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, Lit, Stmt};

/// The operands of the checked retry/advance control flow.
pub struct WriteLoop {
    pub fd: u32,
    pub bytes: Vec<u8>,
    pub write: PackageCall,
}
impl WriteLoop {
    /// Rebuild the full instruction and loan sequence, including both signed branches.
    pub fn canonical_body(&self) -> Result<Value> {
        self.write.validate()?;
        if self.write.package_slot != "syscalls"
            || self.write.qualified_interface != "syscalls.write"
            || self.write.required_contract_hash != super::BOOTSTRAP_LENGTH_CONTRACT
            || self.write.required_interface_hash
                != crate::semantic_identity::interface_hash(
                    "syscalls.write",
                    &self.write.required_contract_hash,
                    &self.write.function_signature_hash,
                )?
            || self.bytes.len() > crate::MAX_RECORD
        {
            return Err(invalid("invalid scoped write operands"));
        }
        Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
            "kind": "literal_write_loop", "fd": self.fd, "bytes": self.bytes,
            "offset": {"type": "USize", "initial": 0}, "guard": "offset_lt_length",
            "loan": "shared_suffix_from_offset", "write": {
                "kind": "package_call", "reference": self.write,
                "operands": ["fd", "loan", "loan_length"], "result": "I64"
            },
            "branches": [["eq", -4, "retry"], ["le", 0, "exit_failure"], ["positive", "advance_usize"]],
            "done": "exit_success"
        }}))
    }
    /// Refuse changed branches, loan extents or extra instructions.
    pub fn from_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let op = Self {
            fd: serde_json::from_value(body["fd"].clone())?,
            bytes: serde_json::from_value(body["bytes"].clone())?,
            write: serde_json::from_value(body["write"]["reference"].clone())?,
        };
        if op.canonical_body()? != *ast {
            return Err(invalid("noncanonical literal write loop"));
        }
        Ok(op)
    }
    /// Re-resolve the five lexical bindings and every use before erasing their names.
    pub fn project(source: &str, write: PackageCall) -> Result<(String, Value)> {
        let changed = || invalid("invalid literal write loop binding, suffix, retry or progress");
        let block: Block = syn::parse_str(source).map_err(|_| changed())?;
        let [Stmt::Local(fd), Stmt::Local(bytes), Stmt::Local(offset), Stmt::Expr(Expr::While(branch), None), _] =
            block.stmts.as_slice()
        else {
            return Err(changed());
        };
        let [Stmt::Local(loan), Stmt::Local(result), _, _, _] = branch.body.stmts.as_slice() else {
            return Err(changed());
        };
        let [syn::Pat::Ident(f), syn::Pat::Ident(b), syn::Pat::Ident(i), syn::Pat::Ident(s), syn::Pat::Ident(n)] =
            [&fd.pat, &bytes.pat, &offset.pat, &loan.pat, &result.pat]
        else {
            return Err(changed());
        };
        let [f, b, i, s, n] = [f, b, i, s, n].map(|p| &p.ident);
        let mut names = std::collections::BTreeSet::new();
        for id in [f, b, i, s, n] {
            let name = id.to_string();
            if name.starts_with("r#")
                || matches!(
                    name.as_str(),
                    "write" | "EINTR" | "slice" | "USize" | "syscalls"
                )
                || !names.insert(name)
            {
                return Err(changed());
            }
        }
        let Expr::Lit(number) = fd.init.as_ref().ok_or_else(changed)?.expr.as_ref() else {
            return Err(changed());
        };
        let Lit::Int(number) = &number.lit else {
            return Err(changed());
        };
        let Expr::Lit(literal) = bytes.init.as_ref().ok_or_else(changed)?.expr.as_ref() else {
            return Err(changed());
        };
        let Lit::ByteStr(literal) = &literal.lit else {
            return Err(changed());
        };
        if !number.suffix().is_empty() || !literal.suffix().is_empty() {
            return Err(changed());
        }
        let expected: Block = parse_quote!({
            let #f = #number;
            let #b = #literal;
            let mut #i = 0;
            while #i < slice::len(#b) {
                let #s = &#b[#i..];
                let #n = unsafe { syscalls::write(#f, #s, slice::len(#s)) };
                if #n == -EINTR { continue; }
                if #n <= 0 { return 1; }
                #i += #n as USize;
            }
            return 0;
        });
        let text = block.to_token_stream().to_string();
        if text != expected.to_token_stream().to_string() {
            return Err(changed());
        }
        let op = Self {
            fd: number.base10_parse().map_err(|_| changed())?,
            bytes: literal.value(),
            write,
        };
        Ok((text, op.canonical_body()?))
    }
}

#[test]
fn scoped_literal_write_survives_renaming_and_refuses_changed_loans() -> Result<()> {
    let signature = "ac9e194923f7bb1ba295f2d036683ca3b5c3abaaeae7235b41f76eca3018252a";
    let contract = super::BOOTSTRAP_LENGTH_CONTRACT;
    let call = PackageCall {
        package_slot: "syscalls".into(),
        qualified_interface: "syscalls.write".into(),
        required_interface_hash: crate::semantic_identity::interface_hash(
            "syscalls.write",
            contract,
            signature,
        )?,
        required_contract_hash: contract.into(),
        function_signature_hash: signature.into(),
    };
    let text = r#"{
        let fd = 2;
        let bytes = b"\xff\0";
        let mut cursor = 0;
        while cursor < slice::len(bytes) {
            let tail = &bytes[cursor..];
            let result = unsafe { syscalls::write(fd, tail, slice::len(tail)) };
            if result == -EINTR { continue; }
            if result <= 0 { return 1; }
            cursor += result as USize;
        }
        return 0;
    }"#;
    let (source, ast) = WriteLoop::project(text, call.clone())?;
    assert_eq!(WriteLoop::project(&source, call.clone())?.1, ast);
    assert_eq!(
        WriteLoop::project(&text.replace("cursor", "position"), call.clone())?.1,
        ast
    );
    assert!(WriteLoop::project(&text.replace("cursor", "fd"), call.clone()).is_err());
    assert!(WriteLoop::project(&text.replace("2;", "4294967296;"), call).is_err());
    let op = WriteLoop::from_body(&ast)?;
    assert_eq!((op.fd, op.bytes), (2, vec![255, 0]));
    for pointer in [
        "/body/loan",
        "/body/branches/0/1",
        "/body/write/operands/2",
        "/body/write/reference/function_signature_hash",
    ] {
        let mut mutated = ast.clone();
        *mutated.pointer_mut(pointer).unwrap() = json!("0".repeat(64));
        assert!(WriteLoop::from_body(&mutated).is_err());
    }
    Ok(())
}
