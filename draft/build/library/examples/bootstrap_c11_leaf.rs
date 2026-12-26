//! Experimental Linux x86-64 C11 backend for closed, synchronous SPG leaves.
//! Inputs are borrowed for the call. A nonempty span must point to that many
//! readable bytes. The output must be writable and disjoint. Status zero
//! denotes a failed checked operation and leaves the output untouched.
//! No graph admission, proof, or public ABI approval is implied.
use llmlang_spg::{
    canonical_ast::*, load, semantic_identity::SemanticFunction, LoadOptions,
    SUPPORTED_LANGUAGE_VERSIONS,
};
use std::{collections::BTreeMap, error::Error, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Ty = &'static str;
const WORD: Ty = "uint64_t";
const BYTE: Ty = "uint8_t";
const BOOL: Ty = "bool";
const SPAN: Ty = "ll_span";
const HEADER: &str = "#include <stdint.h>
#include <stdbool.h>
#include <string.h>
_Static_assert(sizeof(size_t)==8 && sizeof(void*)==8, \"64-bit target required\");
typedef struct { const uint8_t *data; uint64_t len; } ll_span;
";

fn ty(t: &BodyType) -> Result<Ty> {
    Ok(match t {
        BodyType::Scalar(ScalarType::Usize) => WORD,
        BodyType::Scalar(ScalarType::U8) => BYTE,
        BodyType::Scalar(ScalarType::Bool) => BOOL,
        BodyType::Sequence {
            role: BorrowRole::Shared,
            element,
        } if **element == BodyType::Scalar(ScalarType::U8) => SPAN,
        _ => return Err("unsupported leaf type".into()),
    })
}

#[derive(Default)]
struct Emitter {
    code: String,
    slots: BTreeMap<u32, Ty>,
    next: usize,
}

impl Emitter {
    fn line(&mut self, s: impl AsRef<str>) {
        self.code.push_str(s.as_ref());
        self.code.push('\n');
    }
    fn temp(&mut self, t: Ty, value: String) -> (Ty, String) {
        self.next += 1;
        let id = format!("t{}", self.next);
        self.line(format!("{t} {id} = {value};"));
        (t, id)
    }

    // Materialize operands in source order. In particular the right operand
    // of a logical expression can read bytes guarded by the left operand.
    fn expr(&mut self, e: &Expression) -> Result<(Ty, String)> {
        use Expression as E;
        let (t, v) = match e {
            E::Binding { id } => {
                return Ok((*self.slots.get(id).ok_or("unbound slot")?, format!("v{id}")))
            }
            E::Bool { value } => return Ok((BOOL, value.to_string())),
            E::Integer { ty: t, value } => {
                return Ok((
                    ty(&BodyType::Scalar(*t))?,
                    format!("UINT64_C({})", value.parse::<u64>()?),
                ))
            }
            E::SliceLen { operand } => (WORD, format!("{}.len", self.expr(operand)?.1)),
            E::Index { base, index } => {
                let b = self.expr(base)?.1;
                let i = self.expr(index)?.1;
                self.line(format!("if ({i} >= {b}.len) return false;"));
                (BYTE, format!("{b}.data[{i}]"))
            }
            E::RangeSlice {
                base,
                start,
                end: Some(end),
            } => {
                let b = self.expr(base)?.1;
                let a = self.expr(start)?.1;
                let z = self.expr(end)?.1;
                self.line(format!("if ({a} > {z} || {z} > {b}.len) return false;"));
                (
                    SPAN,
                    format!("{{{a} == 0 ? {b}.data : {b}.data + {a}, {z} - {a}}}"),
                )
            }
            E::IntegerConversion {
                source: ScalarType::U8,
                target: ScalarType::Usize,
                mode: ConversionMode::Proof,
                operand,
            } => (WORD, format!("(uint64_t){}", self.expr(operand)?.1)),
            E::WordShift {
                left_shift: true,
                operand,
                count,
            } if *count < 64 => {
                let (t, x) = self.expr(operand)?;
                if t != WORD {
                    return Err("unsupported shift".into());
                }
                (WORD, format!("{x} << {count}"))
            }
            E::CheckedArithmetic {
                operator,
                left,
                right,
            } => {
                let (t, a) = self.expr(left)?;
                let b = self.expr(right)?.1;
                if t != WORD {
                    return Err("only USize arithmetic supported".into());
                }
                match operator {
                    CheckedArithmetic::Add => {
                        self.line(format!("if ({a} > UINT64_MAX - {b}) return false;"));
                        (WORD, format!("{a} + {b}"))
                    }
                    CheckedArithmetic::Subtract => {
                        self.line(format!("if ({a} < {b}) return false;"));
                        (WORD, format!("{a} - {b}"))
                    }
                    _ => return Err("unsupported checked operation".into()),
                }
            }
            E::LogicalAnd { left, right } | E::LogicalOr { left, right } => {
                let l = self.expr(left)?.1;
                let out = self.temp(BOOL, l);
                let neg = if matches!(e, E::LogicalOr { .. }) {
                    "!"
                } else {
                    ""
                };
                self.line(format!("if ({neg}{}) {{", out.1));
                let r = self.expr(right)?.1;
                self.line(format!("{} = {r}; }}", out.1));
                return Ok(out);
            }
            E::Compare {
                operator,
                left,
                right,
            } => {
                use Comparison::*;
                let (t, a) = self.expr(left)?;
                let b = self.expr(right)?.1;
                if t == SPAN {
                    let neg = match operator {
                        Equal => "",
                        NotEqual => "!",
                        _ => return Err("unsupported span ordering".into()),
                    };
                    (BOOL,format!("{neg}({a}.len == {b}.len && (!{a}.len || memcmp({a}.data,{b}.data,{a}.len)==0))"))
                } else {
                    let op = match operator {
                        Equal => "==",
                        NotEqual => "!=",
                        Less => "<",
                        Greater => ">",
                        LessOrEqual => "<=",
                        GreaterOrEqual => ">=",
                    };
                    (BOOL, format!("{a} {op} {b}"))
                }
            }
            _ => return Err("unsupported leaf expression".into()),
        };
        Ok(self.temp(t, v))
    }

    fn block(&mut self, stmts: &[Statement]) -> Result<()> {
        use Statement as S;
        let saved = self.slots.clone();
        for s in stmts {
            match s {
                S::Let {
                    id,
                    ty: t,
                    initializer,
                } => {
                    let v = self.expr(initializer)?.1;
                    let t = ty(t)?;
                    if self.slots.insert(*id, t).is_some() {
                        return Err("slot reuse outside leaf subset".into());
                    }
                    self.line(format!("{t} v{id} = {v};"));
                }
                S::Assign {
                    place: Place::Local { id },
                    value,
                } => {
                    let v = self.expr(value)?.1;
                    self.line(format!("v{id} = {v};"));
                }
                S::While {
                    condition, body, ..
                } => {
                    self.line("for (;;) {");
                    let c = self.expr(condition)?.1;
                    self.line(format!("if (!{c}) break;"));
                    self.block(body)?;
                    self.line("}");
                }
                S::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    let c = self.expr(condition)?.1;
                    self.line(format!("if ({c}) {{"));
                    self.block(then_branch)?;
                    self.line("} else {");
                    self.block(else_branch)?;
                    self.line("}");
                }
                S::Match {
                    scrutinee,
                    arms,
                    temporary: None,
                } => {
                    let (t, x) = self.expr(scrutinee)?;
                    let [first, last] = arms.as_slice() else {
                        return Err("expected two arms".into());
                    };
                    let Pattern::ByteRanges { ranges } = &first.pattern else {
                        return Err("expected byte ranges".into());
                    };
                    if t != BYTE
                        || last.pattern != Pattern::Wildcard
                        || ranges.is_empty()
                        || ranges.iter().any(|r| r.start > r.end)
                    {
                        return Err("unsupported byte match".into());
                    }
                    let test = ranges
                        .iter()
                        .map(|r| format!("((unsigned){x} - {}u <= {}u)", r.start, r.end - r.start))
                        .collect::<Vec<_>>()
                        .join(" || ");
                    match (&first.statements[..], &last.statements[..]) {
                        (
                            [S::TempLet {
                                id,
                                ty: t,
                                initializer: a,
                            }],
                            [S::TempLet {
                                id: j,
                                ty: u,
                                initializer: b,
                            }],
                        ) if id == j && t == u => {
                            let t = ty(t)?;
                            self.line(format!("{t} v{id}; if ({test}) {{"));
                            let yes = self.expr(a)?.1;
                            self.line(format!("v{id} = {yes}; }} else {{"));
                            let no = self.expr(b)?.1;
                            self.line(format!("v{id} = {no}; }}"));
                            if self.slots.insert(*id, t).is_some() {
                                return Err("slot reuse outside leaf subset".into());
                            }
                        }
                        _ => {
                            self.line(format!("if ({test}) {{"));
                            self.block(&first.statements)?;
                            self.line("} else {");
                            self.block(&last.statements)?;
                            self.line("}");
                        }
                    }
                }
                S::Return { value } => {
                    let v = self.expr(value)?.1;
                    self.line(format!("*out = {v}; return true;"));
                }
                _ => return Err("unsupported leaf statement".into()),
            }
        }
        self.slots = saved;
        Ok(())
    }
}

fn emit(f: SemanticFunction) -> Result<String> {
    f.validate()?;
    if !llmlang_spg::target_matches((&f.arch, &f.os), ("x86_64", "linux")) {
        return Err("expected Linux x86-64".into());
    }
    let ast: AstEnvelope = serde_json::from_value(f.canonical_body)?;
    ast.validate()?;
    let b = ast.body;
    if b.callable_form != ScalarCallableForm::Ordinary
        || b.callable_kind != ScalarCallableKind::Synchronous
        || ty(&b.result)? == SPAN
    {
        return Err("expected ordinary scalar result".into());
    }
    let mut e = Emitter::default();
    let mut args = Vec::new();
    for (i, p) in b.parameters.iter().enumerate() {
        let t = ty(p)?;
        e.slots.insert(i as u32, t);
        args.push(format!("{t} v{i}"));
    }
    args.push(format!("{} *out", ty(&b.result)?));
    e.line(HEADER);
    e.line(format!("bool ll_{}({}) {{", f.impl_hash, args.join(", ")));
    e.line("if (!out) return false;");
    for (i, p) in b.parameters.iter().enumerate() {
        if ty(p)? == SPAN {
            e.line(format!(
                "if (v{i}.len > INT64_MAX || (v{i}.len && !v{i}.data)) return false;"
            ));
        }
    }
    e.block(&b.statements)?;
    e.line("}");
    Ok(e.code)
}

fn main() -> Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let [directory, id] = args.as_slice() else {
        return Err("expected PACKAGE_DIRECTORY IMPL_HASH".into());
    };
    let package = load(
        Path::new(directory),
        SUPPORTED_LANGUAGE_VERSIONS,
        LoadOptions::default(),
    )?;
    if !package.is_unified_profile() {
        return Err("expected unified profile".into());
    }
    let row = package
        .tables
        .get("functions")
        .and_then(|r| r.get(id))
        .ok_or("missing implementation")?;
    let f: SemanticFunction = serde_json::from_value(row.clone())?;
    if f.impl_hash != *id {
        return Err("implementation mismatch".into());
    }
    if f.named_text.is_none() {
        return Err("expected named source".into());
    }
    package.function_signature(row)?;
    print!("{}", emit(f)?);
    Ok(())
}
