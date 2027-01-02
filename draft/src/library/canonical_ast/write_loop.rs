//! Linux raw writes over a shared literal, with a loop-carried USize offset.
use super::{file_transfer::Mode, PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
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
        if !Mode::Write.descriptor_use().matches(&self.write)
            || self.write.required_contract_hash != super::empty_length_contract()
            || self.write.required_interface_hash
                != crate::semantic_identity::interface_hash(
                    &self.write.qualified_interface,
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

    /// Match the full lexical form before requiring the reviewed provider.
    pub fn candidate(source: &str) -> bool {
        Self::operands(source).is_ok()
    }

    pub fn project(source: &str, write: PackageCall) -> Result<(String, Value)> {
        let (text, fd, bytes, interface) = Self::operands(source)?;
        if write.qualified_interface != interface {
            return Err(invalid("write loop import differs from the called interface"));
        }
        let op = Self { fd, bytes, write };
        Ok((text, op.canonical_body()?))
    }

    /// Re-resolve the five lexical bindings and every use before erasing their names.
    fn operands(source: &str) -> Result<(String, u32, Vec<u8>, String)> {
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
        let Expr::Unsafe(raw) = result.init.as_ref().ok_or_else(changed)?.expr.as_ref() else {
            return Err(changed());
        };
        let [Stmt::Expr(Expr::Call(call), None)] = raw.block.stmts.as_slice() else {
            return Err(changed());
        };
        let Expr::Path(path) = call.func.as_ref() else { return Err(changed()) };
        let interface = super::package_call::qualified_path(path).ok_or_else(changed)?;
        let role = Mode::Write.descriptor_use().reviewed_role(&interface).ok_or_else(changed)?;
        let write_path = crate::linux_review::path(role)?;
        for binding in [fd, bytes, offset, loan, result] {
            let syn::Pat::Ident(name) = &binding.pat else { return Err(changed()) };
            if matches!(name.ident.to_string().as_str(), "EINTR" | "slice" | "USize") || name.ident == write_path.segments[0].ident {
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
        // Resolve the initializer before introducing its binding. A suffix
        // may shadow the original bytes, but cannot capture the descriptor
        // passed to write or the offset advanced after the call.
        let expected: Block = parse_quote!({
            let descriptor = #number;
            let message = #literal;
            let mut offset = 0;
            while offset < slice::len(message) {
                let suffix = &message[offset..];
                let count = unsafe { #write_path(descriptor, suffix, slice::len(suffix)) };
                if count == -EINTR { continue; }
                if count <= 0 { return 1; }
                offset += count as USize;
            }
            return 0;
        });
        let text = super::lexical::matched_text(&block, &expected).ok_or_else(changed)?;
        let fd = number.base10_parse().map_err(|_| changed())?;
        Ok((text, fd, literal.value(), interface))
    }
}

#[test]
fn scoped_literal_write_survives_renaming_and_refuses_changed_loans() -> Result<()> {
    let signature = "ac9e194923f7bb1ba295f2d036683ca3b5c3abaaeae7235b41f76eca3018252a";
    let contract = super::empty_length_contract();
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
    assert!(WriteLoop::candidate(text));
    assert!(!WriteLoop::candidate(&text.replace("fd = 2", "fd = syscalls::write()")));
    let (source, ast) = WriteLoop::project(text, call.clone())?;
    assert_eq!(WriteLoop::project(&source, call.clone())?.1, ast);
    assert_eq!(
        WriteLoop::project(&text.replace("cursor", "position"), call.clone())?.1,
        ast
    );
    // A local can share the leaf name of a qualified export, but cannot
    // capture the root namespace or replace the resolved provider.
    let same_leaf = text.replace("tail", "write");
    assert_eq!(WriteLoop::project(&same_leaf, call.clone())?.1, ast);
    assert!(!WriteLoop::candidate(&text.replace("tail", "syscalls")));
    assert!(!WriteLoop::candidate(&text.replace("syscalls::write", "other::write")));
    assert!(!WriteLoop::candidate(&text.replace("syscalls::write", "syscalls::read")));
    let shadowed = text.replace("tail", "bytes");
    let (named, body) = WriteLoop::project(&shadowed, call.clone())?;
    assert_eq!(body, ast);
    assert_ne!(named, source);
    assert_eq!(WriteLoop::project(&named, call.clone())?.1, ast);
    for captured in [
        text.replace("cursor", "fd"),
        text.replace("tail", "fd"),
        text.replace("result", "cursor"),
        text.replace("slice::len(tail)", "slice::len(bytes)"),
    ] {
        assert!(WriteLoop::project(&captured, call.clone()).is_err());
    }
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
