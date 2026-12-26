//! Experimental Linux x86-64 C11 backend for synchronous SPG call closures.
//! Inputs are borrowed for the call. A nonempty span must point to that many
//! readable bytes. The output must be writable and disjoint. Status zero
//! denotes a failed checked operation and leaves the scalar output untouched.
//! Exclusive byte spans must be writable and disjoint from every other
//! argument. Earlier element writes remain visible on later failure.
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
const MUT: Ty = "ll_mut_span";
const MUT_HEADER: &str = "typedef struct { uint8_t *data; uint64_t len; } ll_mut_span;
static bool ll_overlap(ll_mut_span dst, const void *src, uint64_t n) {
    if (!dst.len || !n) return false;
    uintptr_t a = (uintptr_t)dst.data, b = (uintptr_t)src;
    return a <= b ? b - a < dst.len : a - b < n;
}
";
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
    calls: Vec<(DirectCall, DirectCallSignature)>,
    closure: bool,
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

    fn byte_span(&mut self, values: Vec<String>) -> (Ty, String) {
        if values.is_empty() {
            return self.temp(SPAN, "{NULL,0}".into());
        }
        self.next += 1;
        let name = format!("a{}", self.next);
        self.line(format!(
            "const uint8_t {name}[] = {{{}}};",
            values.join(",")
        ));
        self.temp(SPAN, format!("{{{name},sizeof {name}}}"))
    }

    // Materialize operands in source order. In particular the right operand
    // of a logical expression can read bytes guarded by the left operand.
    fn expr(&mut self, e: &Expression) -> Result<(Ty, String)> {
        use Expression as E;
        let (t, v) = match e {
            E::DirectCall {
                reference,
                signature:
                    DirectCallSignature::Borrowed {
                        parameters,
                        argument_roles,
                        result,
                    },
                arguments,
            } if self.closure => {
                if arguments.len() != parameters.len()
                    || argument_roles.len() != parameters.len()
                    || ty(result)? == SPAN
                {
                    return Err("unsupported direct prototype".into());
                }
                let mut args = Vec::new();
                for ((arg, param), role) in arguments.iter().zip(parameters).zip(argument_roles) {
                    let expected = ty(param)?;
                    let required = if expected == SPAN {
                        ArgumentRole::Shared
                    } else {
                        ArgumentRole::Value
                    };
                    if required != *role {
                        return Err("invalid argument role".into());
                    }
                    // Array storage lives to the end of this block. Only shared
                    // call operands can borrow it, and the result is scalar.
                    let (actual, v) = match arg {
                        E::ByteString { bytes, .. } if expected == SPAN => {
                            self.byte_span(bytes.iter().map(u8::to_string).collect())
                        }
                        E::ArrayLiteral { elements, .. } if expected == SPAN => {
                            let mut values = Vec::new();
                            for element in elements {
                                let (t, x) = self.expr(element)?;
                                if t != BYTE {
                                    return Err("non-byte array".into());
                                }
                                values.push(x);
                            }
                            self.byte_span(values)
                        }
                        _ => self.expr(arg)?,
                    };
                    if actual != expected {
                        return Err("direct argument mismatch".into());
                    }
                    args.push(v);
                }
                let out = self.temp(ty(result)?, "0".into());
                args.push(format!("&{}", out.1));
                self.line(format!(
                    "if (!ll_{}({})) return false;",
                    reference.impl_hash,
                    args.join(", ")
                ));
                self.calls.push((
                    reference.clone(),
                    DirectCallSignature::Borrowed {
                        parameters: parameters.clone(),
                        argument_roles: argument_roles.clone(),
                        result: result.clone(),
                    },
                ));
                return Ok(out);
            }
            E::Binding { id } if self.slots.get(id) == Some(&MUT) => {
                return Err("exclusive span requires a checked place or length".into());
            }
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
            E::SliceLen { operand } => {
                let span = match operand.as_ref() {
                    E::Binding { id } if self.slots.get(id) == Some(&MUT) => format!("v{id}"),
                    _ => self.expr(operand)?.1,
                };
                (WORD, format!("{span}.len"))
            }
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
                    let (t, v) = self.expr(value)?;
                    if t == SPAN || self.slots.get(id) != Some(&t) {
                        return Err("expected scalar local assignment".into());
                    }
                    self.line(format!("v{id} = {v};"));
                }
                S::Assign {
                    place: Place::Element { base, index },
                    value,
                } => {
                    let Expression::Binding { id } = base.as_ref() else {
                        return Err("expected a directly borrowed byte destination".into());
                    };
                    if self.slots.get(id) != Some(&MUT) {
                        return Err("expected an exclusive byte destination".into());
                    }
                    let (t, v) = self.expr(value)?;
                    let (u, i) = self.expr(index)?;
                    if t != BYTE || u != WORD {
                        return Err("expected byte store with usize index".into());
                    }
                    self.line(format!("if ({i} >= v{id}.len) return false;"));
                    self.line(format!("v{id}.data[{i}] = {v};"));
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
                    // Both arms are immutable literals. Keep their arrays in
                    // the enclosing block so the selected view survives the join.
                    if let (
                        [S::TempLet {
                            id,
                            ty: t,
                            initializer: Expression::ByteString { bytes: yes, .. },
                        }],
                        [S::TempLet {
                            id: j,
                            ty: u,
                            initializer: Expression::ByteString { bytes: no, .. },
                        }],
                    ) = (&then_branch[..], &else_branch[..])
                    {
                        if id != j
                            || t != u
                            || ty(t)? != SPAN
                            || self.slots.insert(*id, SPAN).is_some()
                        {
                            return Err("invalid literal view join".into());
                        }
                        let a = self.byte_span(yes.iter().map(u8::to_string).collect()).1;
                        let b = self.byte_span(no.iter().map(u8::to_string).collect()).1;
                        self.line(format!("ll_span v{id} = {c} ? {a} : {b};"));
                        continue;
                    }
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

struct Unit {
    prototype: String,
    emitter: Emitter,
    parameters: Vec<BodyType>,
    result: BodyType,
    contract: String,
    signature: String,
    body: String,
}

fn emit(f: SemanticFunction, closure: bool) -> Result<Unit> {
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
    let mut e = Emitter {
        closure,
        ..Default::default()
    };
    let mut args = Vec::new();
    let mut exclusive = None;
    for (i, p) in b.parameters.iter().enumerate() {
        let t = match p {
            BodyType::Sequence {
                role: BorrowRole::Exclusive,
                element,
            } if closure && **element == BodyType::Scalar(ScalarType::U8) => {
                if exclusive.replace(i).is_some() {
                    return Err("multiple exclusive parameters unsupported".into());
                }
                MUT
            }
            _ => ty(p)?,
        };
        e.slots.insert(i as u32, t);
        args.push(format!("{t} v{i}"));
    }
    args.push(format!("{} *out", ty(&b.result)?));
    let prototype = format!("bool ll_{}({})", f.impl_hash, args.join(", "));
    e.line(format!("{prototype} {{"));
    e.line("if (!out) return false;");
    for i in 0..b.parameters.len() {
        let t = e.slots[&(i as u32)];
        if t == SPAN || t == MUT {
            e.line(format!(
                "if (v{i}.len > INT64_MAX || (v{i}.len && !v{i}.data)) return false;"
            ));
        }
    }
    if let Some(dst) = exclusive {
        e.line(format!(
            "if (ll_overlap(v{dst}, out, sizeof *out)) return false;"
        ));
        for i in 0..b.parameters.len() {
            if e.slots[&(i as u32)] == SPAN {
                e.line(format!(
                    "if (ll_overlap(v{dst}, v{i}.data, v{i}.len)) return false;"
                ));
            }
        }
    }
    e.block(&b.statements)?;
    e.line("}");
    Ok(Unit {
        prototype,
        emitter: e,
        parameters: b.parameters,
        result: b.result,
        contract: f.provided_contract_hash,
        signature: f.function_signature_hash,
        body: f.body_hash,
    })
}

fn member(package: &llmlang_spg::Package, id: &str, closure: bool) -> Result<Unit> {
    let row = package
        .tables
        .get("functions")
        .and_then(|r| r.get(id))
        .ok_or("missing implementation")?;
    let f: SemanticFunction = serde_json::from_value(row.clone())?;
    if f.impl_hash != id {
        return Err("implementation mismatch".into());
    }
    if f.named_text.is_none() {
        return Err("expected named source".into());
    }
    package.function_signature(row)?;
    emit(f, closure)
}

// Resolve every edge before returning any output. The supplied roster
// bounds local resolution and must match the reachable implementations.
fn closure(
    package: &llmlang_spg::Package,
    root: &str,
    roster: &[String],
) -> Result<serde_json::Value> {
    let mut units = BTreeMap::new();
    let mut queue = vec![root.to_owned()];
    while let Some(id) = queue.pop() {
        if units.contains_key(&id) {
            continue;
        }
        if !roster.contains(&id) {
            return Err("unselected implementation".into());
        }
        let unit = member(package, &id, true)?;
        queue.extend(unit.emitter.calls.iter().map(|(r, _)| r.impl_hash.clone()));
        units.insert(id, unit);
    }
    if units.len() != roster.len() {
        return Err("extra or duplicate implementation".into());
    }
    let mut source = HEADER.to_owned();
    if units
        .values()
        .any(|u| u.emitter.slots.values().any(|&t| t == MUT))
    {
        source.push_str(MUT_HEADER);
    }
    let mut graph = BTreeMap::new();
    for (id, unit) in &units {
        for (reference, sig) in &unit.emitter.calls {
            let target = &units[&reference.impl_hash];
            let DirectCallSignature::Borrowed {
                parameters, result, ..
            } = sig
            else {
                return Err("unsupported call".into());
            };
            if reference.required_contract_hash != target.contract
                || parameters != &target.parameters
                || result != &target.result
            {
                return Err("direct contract or prototype mismatch".into());
            }
        }
        graph.insert(
            id,
            serde_json::json!({
                "signature": unit.signature,
                "body": unit.body,
                "contract": unit.contract,
                "calls": unit.emitter.calls,
            }),
        );
        source.push_str(&format!("{};\n", unit.prototype));
    }
    for unit in units.values() {
        source.push_str(&unit.emitter.code)
    }
    Ok(serde_json::json!({"root":root,"graph":graph,"source":source}))
}

fn main() -> Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let [directory, id, rest @ ..] = args.as_slice() else {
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
    match rest {
        [] => print!("{HEADER}\n{}", member(&package, id, false)?.emitter.code),
        [flag, roster @ ..] if flag == "--closure" => {
            println!("{}", closure(&package, id, roster)?)
        }
        _ => return Err("expected --closure and exact roster".into()),
    }
    Ok(())
}
