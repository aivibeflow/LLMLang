//! Necessary conditions for nonzero, true or nonempty byte-program returns.
//! Position-based predicates use nI for byte length, xI for an unsigned scalar,
//! bI[J] for a byte. Invalid inputs must be refused before any mutable write.
//! These are postconditions, never preconditions on callers.
use super::*;
mod count;
mod literal;
mod transition;
const LITERAL: &str = "literal_record_json()";
const FRAME_COUNT: &str = "framed_count_or_zero(41)";
const CURSOR: &str = "cursor_or_zero(128)";
use std::sync::OnceLock;

const RULES: &[(&str, &str)] = &[
    ("n0 <= 32768", "(<= n0 32768)"),
    ("n0 <= 2048", "(<= n0 2048)"),
    ("n0 <= 10", "(<= n0 10)"),
    ("n0 >= 66", "(>= n0 66)"),
    ("n0 >= 186", "(>= n0 186)"),
    ("n0 == 64", "(= n0 64)"),
    ("n1 == 32", "(= n1 32)"),
    ("n2 >= 322", "(>= n2 322)"),
    ("n0 >= 66 && n1 >= 24", "(and (>= n0 66) (>= n1 24))"),
    (
        "n0 <= 6291968 && n1 == 32",
        "(and (<= n0 6291968) (= n1 32))",
    ),
    (
        "1 <= n0 <= 1052704 && 1 <= n1 <= 1048576",
        "(and (<= 1 n0 1052704) (<= 1 n1 1048576))",
    ),
    (
        "132 <= n0 <= 8192 && b0[0] == 18 && b0[1] == 64 && b0[66] == 26 && b0[67] == 64",
        "(and (<= 132 n0 8192) (= b0_0 18) (= b0_1 64) (= b0_66 26) (= b0_67 64))",
    ),
    (
        "6 <= n0 <= 10 && b0[0] == 10 && b0[1] == n0-2 && b0[2] == 8",
        "(and (<= 6 n0 10) (= b0_0 10) (= b0_1 (- n0 2)) (= b0_2 8))",
    ),
    ("x1 < n0", "(< x1 n0)"),
    ("n0 >= 8*(x1+1)", "(>= n0 (* 8 (+ x1 1)))"),
    (
        "(x1 != 8 || n2 >= 29) && (x1 != 18 || n2 >= 47)",
        "(and (or (distinct x1 8) (>= n2 29)) (or (distinct x1 18) (>= n2 47)))",
    ),
    (
        "n0 <= 1048576 && n2 >= 16 && x1 in {1,2,3,4,5,6,7,8,10,14,15,16,17,18}",
        "(and (<= n0 1048576) (>= n2 16) (or (<= 1 x1 8) (= x1 10) (<= 14 x1 18)))",
    ),
    ("n0 > 0", "(> n0 0)"),
    ("x2 > 0", "(> x2 0)"),
    ("n2 == 64", "(= n2 64)"),
    ("n0 >= 41", "(>= n0 41)"),
];

fn rules() -> &'static Vec<(String, String, &'static str)> {
    static CACHE: OnceLock<Vec<(String, String, &str)>> = OnceLock::new();
    CACHE.get_or_init(|| {
        RULES
            .iter()
            .map(|(condition, smt)| identity(format!("reject_unless({condition})"), smt))
            .chain(
                transition::CONTRACTS
                    .iter()
                    .map(|(name, guard)| identity((*name).into(), guard)),
            )
            .chain([
                identity("empty_or_length(64)".to_owned(), "false"),
                identity(LITERAL.to_owned(), ""),
                identity(CURSOR.to_owned(), "(> n0 0)"),
                identity(
                    FRAME_COUNT.to_owned(),
                    "(and (>= n0 3) (= b0_0 123) (= penultimate 125) (= last 10))",
                ),
            ])
            .collect()
    })
}

fn identity(predicate: String, smt: &'static str) -> (String, String, &'static str) {
    let contract = crate::semantic_identity::ensures_contract(&predicate);
    (contract, predicate, smt)
}

pub fn admitted(hash: &str) -> bool {
    hash == super::super::empty_length_contract() || rules().iter().any(|(id, _, _)| id == hash)
}

// Unsupported expressions are fresh adversarial values. An unsupported
// effect or a path reaching the end of the analyzed prefix may succeed.
// Prove the disjunction of all such paths impossible on invalid inputs.
struct State {
    smt: String,
    slots: Vec<String>,
    path: String,
    bad: Vec<String>,
    next: usize,
    output_length: bool,
}

impl State {
    fn bind(&mut self, term: Option<String>) -> String {
        let x = format!("v{}", self.next);
        self.next += 1;
        self.smt.push_str(&format!("(declare-const {x} Int)\n"));
        if let Some(t) = term {
            self.smt.push_str(&format!("(assert (= {x} {t}))\n"))
        }
        x
    }
    fn expr(&mut self, e: &Expr) -> String {
        match e {
            Expr::Number(_, n) => n.to_string(),
            Expr::Length(i) | Expr::Read(i) => self.slots[*i].clone(),
            Expr::Cast(Word::Usize, a) => self.expr(a),
            Expr::Index(0, a) => {
                let x = self.expr(a);
                match x.as_str() {
                    "0" | "1" | "2" | "66" | "67" => format!("b0_{x}"),
                    "(- n0 2)" => "penultimate".into(),
                    "(- n0 1)" => "last".into(),
                    _ => self.bind(None),
                }
            }

            Expr::EqualBytes(a, b) => {
                let u = self.bind(None);
                format!("(ite (= {} {}) {u} 0)", self.slots[*a], self.slots[*b])
            }
            Expr::Binary(op, a, b) => {
                let x = self.expr(a);
                let y = self.expr(b);
                match op.as_str() {
                    "&&" => format!("(ite (and (distinct {x} 0) (distinct {y} 0)) 1 0)"),
                    "||" => format!("(ite (or (distinct {x} 0) (distinct {y} 0)) 1 0)"),
                    "==" | "!=" | "<" | ">" | "<=" | ">=" => {
                        let p = match op.as_str() {
                            "==" => "=",
                            "!=" => "distinct",
                            s => s,
                        };
                        format!("(ite ({p} {x} {y}) 1 0)")
                    }
                    // The typed checker already establishes non-overflow and nonzero divisors.
                    "+" | "-" | "*" => format!("({op} {x} {y})"),
                    "/" => format!("(div {x} {y})"),
                    _ => self.bind(None),
                }
            }
            _ => self.bind(None),
        }
    }
    fn wrong(&self, value: &str) -> String {
        if self.output_length {
            format!("(distinct {value} 0 64)")
        } else {
            format!("(distinct {value} 0)")
        }
    }

    fn exit(&mut self, test: String, value: String) {
        let wrong = self.wrong(&value);
        self.bad
            .push(format!("(and {} (distinct {test} 0) {wrong})", self.path));
        self.path = format!("(and {} (= {test} 0))", self.path);
    }
    fn prefix(&mut self, ops: &[Op]) -> bool {
        for op in ops {
            let value = match op {
                // Treat any exclusive record call as a possible write.
                Op::Let(_, Expr::Shared(c))
                    if c.arguments
                        .iter()
                        .any(|a| matches!(a, records::Argument::Exclusive(_))) =>
                {
                    return false
                }
                Op::Own(_, c)
                    if c.arguments
                        .iter()
                        .any(|a| matches!(a, records::Argument::Exclusive(_))) =>
                {
                    return false
                }
                Op::Own(..) => self.bind(None),
                Op::Let(_, e) => self.expr(e),
                // The selected vector providers' copy and append contracts
                // are separate mandatory package-site obligations.
                Op::Extend(i, _) | Op::Push(i, _) => {
                    self.slots[*i] = self.bind(None);
                    continue;
                }
                Op::Count(i, Expr::Number(Word::Usize, limit), 1, body)
                    if self.slots[*i] == "0" && body.iter().all(|o| matches!(o, Op::Push(..))) =>
                {
                    for op in body {
                        if let Op::Push(id, _) = op {
                            self.slots[*id] =
                                self.bind(Some(format!("(+ {} {limit})", self.slots[*id])));
                        }
                    }
                    self.slots[*i] = limit.to_string();
                    continue;
                }
                Op::Array(_, bytes) => bytes.len().to_string(),
                Op::Repeat(_, _, n) => n.to_string(),
                Op::CloneBytes(Bytes::Literal(l)) => l.len().to_string(),
                Op::CloneBytes(_) => self.bind(None),
                Op::ExitIf(e, r) => {
                    let test = self.expr(e);
                    let value = self.expr(r);
                    self.exit(test, value);
                    continue;
                }
                Op::ReturnCopyIf(e, Bytes::Literal(l)) => {
                    let test = self.expr(e);
                    self.exit(test, l.len().to_string());
                    continue;
                }
                Op::Branch(e, yes, no)
                    if no.is_empty()
                        && yes
                            .iter()
                            .all(|op| matches!(op, Op::Set(_, Expr::Number(..)))) =>
                {
                    let test = self.expr(e);
                    for op in yes {
                        if let Op::Set(i, Expr::Number(_, n)) = op {
                            self.slots[*i] = self
                                .bind(Some(format!("(ite (= {test} 0) {} {n})", self.slots[*i])));
                        }
                    }
                    continue;
                }
                Op::Count(i, limit, _, body) => {
                    let limit = self.expr(limit);
                    let entering = format!("(< {} {limit})", self.slots[*i]);
                    let skip = self.path.clone();
                    self.path = format!("(and {skip} {entering})");
                    match body.first() {
                        Some(Op::Branch(e, yes, no))
                            if matches!(yes.as_slice(), [Op::Break]) && no.is_empty() =>
                        {
                            let test = self.expr(e);
                            self.bad.push(format!("(and {} (= {test} 0))", self.path));
                            self.path = skip;
                        }
                        first => {
                            if let Some(Op::ExitIf(e, r)) = first {
                                let test = self.expr(e);
                                let value = self.expr(r);
                                self.exit(test, value);
                            }
                            self.bad.push(self.path.clone());
                            self.path = format!("(and {skip} (not {entering}))");
                        }
                    }
                    continue;
                }
                _ => return false,
            };
            let atom = if value.len() > 80 {
                self.bind(Some(value))
            } else {
                value
            };
            self.slots.push(atom);
        }
        true
    }
}

pub fn conditions(ast: &Value, hash: &str, predicate: &str) -> Result<String> {
    let (_, _, required) = rules()
        .iter()
        .find(|(id, p, _)| id == hash && p == predicate)
        .ok_or_else(|| invalid("unsupported refusal rule"))?;
    let program = decode(ast)?;
    program.checked()?;
    if predicate == LITERAL {
        if ast["body"]["parameters"] != json!(["Sequence<U8>"])
            || ast["body"]["result"] != "Vector<U8>"
        {
            return Err(invalid("wrong literal renderer type"));
        }
        return literal::conditions(&program);
    }
    let mut s = State {
        smt: String::new(),
        slots: vec![],
        path: "true".into(),
        bad: vec![],
        next: 0,
        output_length: matches!(
            predicate,
            "empty_or_length(64)" | transition::PRINT | transition::SHAPE
        ),
    };
    for (i, ty) in ast["body"]["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let (prefix, max) = match ty.as_str().unwrap() {
            "u8" => ("x", 255),
            "u64" | "usize" => ("x", u64::MAX),
            "bool" => ("x", 1),
            "Sequence<U8>" | "MutSequence<U8>" | "&mut [U8]" => ("n", i64::MAX as u64),
            _ => return Err(invalid("unsupported refusal argument")),
        };
        let v = format!("{prefix}{i}");
        s.smt.push_str(&format!(
            "(declare-const {v} Int)\n(assert (and (>= {v} 0) (<= {v} {max})))\n"
        ));
        s.slots.push(v);
    }
    for token in required.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        if (token.starts_with('x') || token.starts_with('n')) && !s.slots.iter().any(|v| v == token)
        {
            return Err(invalid("wrong refusal argument"));
        }
    }
    for byte in [
        "b0_0",
        "b0_1",
        "b0_2",
        "b0_66",
        "b0_67",
        "penultimate",
        "last",
    ] {
        s.smt.push_str(&format!("(declare-const {byte} Int)\n"))
    }
    if s.output_length && ast["body"]["result"] != "Vector<U8>" {
        return Err(invalid("expected a vector result"));
    }
    let transitions = transition::derive(&program, predicate, ast, &mut s.smt)?;
    let count_error = match predicate {
        CURSOR | transition::LABEL if ast["body"]["parameters"] == json!(["Sequence<U8>"]) => {
            count::cursor(&program)?
        }
        FRAME_COUNT | transition::INDEX
            if ast["body"]["parameters"] == json!(["Sequence<U8>", "MutSequence<U8>"]) =>
        {
            count::entries(&program)?
        }
        CURSOR | FRAME_COUNT => return Err(invalid("wrong cursor or count inputs")),
        _ => "false".into(),
    };
    if s.prefix(&program.operations) {
        let result = s.expr(&program.result);
        s.bad.push(format!("(and {} {})", s.path, s.wrong(&result)));
    } else {
        s.bad.push(s.path)
    }
    Ok(format!(
        "{}(declare-const cursor Int)\n(assert (or {transitions} {count_error} (and (not {required}) (or {}))))\n",
        s.smt,
        s.bad.join(" ")
    ))
}

// Scalar projections have their own admission gates. The caller only
// admits exact one-rule guarantees, never a precondition on a byte loan.
pub fn scalar_rule(hash: &str) -> Option<&'static str> {
    static CACHE: OnceLock<Vec<(String, &str)>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            [
                "reject_unless(n0 == 40)",
                "reject_unless(n0 == 64)",
                "reject_unless(1 <= n0 <= 64)",
                "reject_unless(n0 >= 64)",
                "signature_search()",
                "accept_empty_input()",
                "utf8_bytes()",
                "frame_header_le()",
                "lower_hex_key()",
                "identifier_bytes()",
                "json_string_bytes()",
                "decimal_bytes()",
                "command_exit_status()",
                "command_output_bytes()",
                "selected_record_writes()",
                "bundle_iteration_status()",
                "ordering_trit(result)",
                "concat_bytes(arg0, arg1)",
                "spg_content_bytes(arg0, arg1)",
                "extends_prefix(arg2)",
                "empty_or_extends_prefix(arg1)",
            ]
            .into_iter()
            .map(|p| (identity(p.to_owned(), "").0, p))
            .collect()
        })
        .iter()
        .find(|(id, _)| id == hash)
        .map(|(_, p)| *p)
}

pub fn direct(hash: &str) -> bool {
    admitted(hash) || scalar_rule(hash).is_some()
}

pub fn comparator(pin: &super::super::DirectCall) -> bool {
    // Derive the exact proof subject from the typed body and the retained
    // contract. Neither a package identity nor a matching prototype suffices.
    static PLAIN: OnceLock<Option<String>> = OnceLock::new();
    static BOUNDED: OnceLock<Option<String>> = OnceLock::new();
    let contract = &pin.required_contract_hash;
    let cache = if contract == super::super::empty_length_contract() {
        &PLAIN
    } else if scalar_rule(contract) == Some("ordering_trit(result)") {
        &BOUNDED
    } else {
        return false;
    };
    cache.get_or_init(|| crate::named_function_text::comparator_pin(contract).ok())
        .as_ref() == Some(&pin.impl_hash)

}

/// Check the exact required contract on calls used as semantic premises.
pub(crate) fn guarantees(hash: &str, predicate: &str) -> bool {
    rules()
        .iter()
        .any(|(id, name, _)| id == hash && name == predicate)
}


/// Recheck the literal segments surrounding the variable root digest of a
/// selected catalog. This binds the launcher's directories and pins to the
/// provider called by its guard, independently of that provider's proof.
pub(in crate::canonical_ast) fn bundle_members_match(
    row: &Value, entry: &str, members: &[(&str, &str)],
) -> Result<bool> {
    if !guarantees(row["provided_contract_hash"].as_str().unwrap_or_default(), "bundle_catalog()") {
        return Ok(false);
    }
    let program = decode(&row["canonical_body"])?;
    program.checked()?;
    let [Op::CloneBytes(Bytes::Literal(prefix)), Op::Extend(2, Bytes::Buffer(1)),
        Op::Extend(2, Bytes::Literal(suffix)), ..] = program.operations.as_slice()
    else {
        return Ok(false);
    };
    Ok(super::super::seed_catalog::bundle_bytes_match(prefix, suffix, entry, members))
}
