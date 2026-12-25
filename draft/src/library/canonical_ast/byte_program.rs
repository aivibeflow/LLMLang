//! Checked byte transforms and portable direct calls. The original syntax is retained for
//! display only. Numeric slots are lexical, and every read, write, cast
//! and counted loop is checked again when decoding the semantic body.
use crate::{invalid, Result};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::Ident;

mod check;
mod source;

pub const KIND: &str = "checked_byte_program";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Word {
    U8,
    U32,
    U64,
    Usize,
    Bool,
}

impl Word {
    fn bits(self) -> u32 {
        match self {
            Self::U8 => 8,
            Self::U32 => 32,
            Self::U64 | Self::Usize => 64,
            Self::Bool => 1,
        }
    }

    fn max(self) -> u64 {
        u64::MAX >> (64 - self.bits())
    }

    fn rust(self) -> Ident {
        format_ident!(
            "{}",
            match self {
                Self::U8 => "u8",
                Self::U32 => "u32",
                Self::U64 => "u64",
                Self::Usize => "u64",
                Self::Bool => "bool",
            }
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Expr {
    Number(Word, u64),
    Read(usize),
    EqualBytes(usize, usize),
    Invoke(Invocation),
    Index(usize, Box<Expr>),
    Length(usize),
    Cast(Word, Box<Expr>),
    Not(Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    Select(Box<Expr>, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum CallKind {
    DirectCall,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Invocation {
    kind: CallKind,
    reference: super::DirectCall,
    input: usize,
    output: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Op {
    Let(bool, Expr),
    Array(bool, Vec<Expr>),
    Repeat(bool, Expr, usize),
    Set(usize, Expr),
    Store(usize, Expr, Expr),
    ExitIf(Expr, Expr),
    Count(usize, Expr, u64, Vec<Op>),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Program {
    writable: bool,
    operations: Vec<Op>,
    result: Expr,
}

fn name(slot: usize) -> Ident {
    format_ident!("__llmlang_byte_{slot}")
}

impl Program {
    fn value(&self) -> Value {
        json!({"encoding_version":super::AST_ENCODING_VERSION, "body":{
            "kind": KIND, "parameters":["Sequence<U8>", if self.writable { "&mut [U8]" } else { "Sequence<U8>" }], "result":"bool", "program":self
        }})
    }

    fn checked(&self) -> Result<TokenStream> {
        let mut checker = check::Checker::new(self.writable);
        let ops = checker.block(&self.operations)?;
        checker.allow_calls = !self.writable;
        let (result, info) = checker.expr(&self.result)?;
        info.require(Word::Bool)?;
        Ok(quote!(#ops ::core::result::Result::Ok(#result)))
    }
}

pub fn project(block: &syn::Block, input: &Ident, output: &Ident, writable: bool) -> Result<Value> {
    let program = source::parse(block, input, output, writable)?;
    program.checked()?;
    Ok(program.value())
}

fn decode(ast: &Value) -> Result<Program> {
    let program: Program = serde_json::from_value(ast["body"]["program"].clone())?;
    if program.value() != *ast {
        return Err(invalid("noncanonical byte program"));
    }
    Ok(program)
}

pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    decode(ast)?.checked()?;
    Ok(ast.clone())
}

pub fn lower(ast: &Value, input: &Ident, output: &Ident) -> Result<syn::Block> {
    let code = decode(ast)?.checked()?;
    let (read, write) = (name(0), name(1));
    // Simultaneous binding avoids capturing a parameter with a generated name.
    syn::parse2(quote!({
        let (#read, #write) = (#input, #output);
        #code
    }))
    .map_err(|e| invalid(e.to_string()))
}

/// Recheck exact portable direct callees in every package view, including
/// imported records. A writable transform is a leaf. A read-only caller may
/// lend one of its private byte arrays exclusively for the duration of a call.
pub fn calls(package: &crate::Package, ast: &Value) -> Result<Vec<super::DirectCall>> {
    let program = decode(ast)?;
    program.checked()?;
    let mut calls = Vec::new();
    fn collect(value: &Value, calls: &mut Vec<super::DirectCall>) -> Result<()> {
        match value {
            Value::Object(_) if value["kind"] == "direct_call" => {
                calls.push(serde_json::from_value(value["reference"].clone())?);
            }
            Value::Object(fields) => {
                for child in fields.values() {
                    collect(child, calls)?;
                }
            }
            Value::Array(items) => {
                for child in items {
                    collect(child, calls)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    collect(&ast["body"]["program"]["result"], &mut calls)?;
    for call in &calls {
        let target = package.tables["functions"]
            .get(&call.impl_hash)
            .ok_or_else(|| invalid("missing byte program implementation"))?;
        if crate::target_scope(target)? != ("", "")
            || target["provided_contract_hash"] != call.required_contract_hash
            || target["canonical_body"]["body"]["kind"] != KIND
            || target["canonical_body"]["body"]["program"]["writable"] != true
            || !crate::named_function_text::byte_program::parameters(
                &package.function_signature(target)?,
            )
            .is_some_and(|(_, _, writable)| writable)
        {
            return Err(invalid(
                "byte program requires an exact portable byte transform",
            ));
        }
    }
    Ok(calls)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transform(text: &str, first: &str, second: &str) -> Result<Value> {
        project(
            &syn::parse_str(text).unwrap(),
            &format_ident!("{}", first),
            &format_ident!("{}", second),
            true,
        )
    }

    const COPY: &str = "{
        if slice::len(src) != 3 || slice::len(dst) != 3 { return false; }
        let mut i: USize = 0;
        while i < 3 {
            let x = src[i];
            let x = x ^ 1;
            dst[i] = x;
            i += 1;
        }
        true
    }";

    #[test]
    fn byte_program_lexical_names_and_bounds() {
        let ast = transform(COPY, "src", "dst").unwrap();
        let renamed = COPY
            .replace("src", "original")
            .replace("dst", "copy")
            .replace('x', "byte");
        assert_eq!(ast, transform(&renamed, "original", "copy").unwrap());
        for (a, b) in [
            ("||", "&&"),
            ("src[i]", "src[i + 1]"),
            ("i += 1", "i += 2"),
            ("i += 1", "i = 0; i += 1"),
            ("i += 1", "let mut i: USize = 0; i += 1"),
            ("x ^ 1", "x + 1"),
            ("src[i]", "unbound[i]"),
        ] {
            assert!(transform(&COPY.replace(a, b), "src", "dst").is_err(), "{b}");
        }
    }

    #[test]
    fn byte_program_decode_rechecks_semantic_tree() {
        let ast = transform(COPY, "src", "dst").unwrap();
        canonical_body(&ast).unwrap();
        for (path, value) in [
            ("/body/program/operations/2/count/2", json!(0)),
            ("/body/program/operations/2/count/3/2/store/0", json!(0)),
            ("/body/program/result", json!({"read": 99})),
            ("/body/program/writable", json!(false)),
            ("/body/result", json!("u8")),
        ] {
            let mut forged = ast.clone();
            *forged.pointer_mut(path).unwrap() = value;
            assert!(canonical_body(&forged).is_err(), "{path}");
        }
    }
}
