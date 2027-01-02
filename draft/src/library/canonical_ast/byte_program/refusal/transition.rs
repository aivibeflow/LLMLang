//! Check complete finite steps rather than sampling inputs. Each step
//! consumes all of its operations (including both arms and exits). The
//! solver compares expressions with independent state equations. Unknown
//! effects and unmodeled expressions leave the proof unsupported.
use super::*;
use records::Argument as Arg;
use Expr::{Number as N, Read as R};
use Op::*;
use Word::*;
mod aggregate;
mod block;
mod digest;
mod identity;
mod index;
mod layout;
mod printable;
mod rows;
mod validation;
mod wire;
pub(super) const LABEL: &str = "label_cursor()";
pub(super) const PRINT: &str = "content_hex()";
pub(super) const SHAPE: &str = "structure_shape()";

pub(super) const INDEX: &str = "ordered_index_entries()";
const SEARCH: &str = "consume_index_entry()";
const FIELD: &str = "field_location_le()";
const PACK: &str = "length_delimited_fields()";
const NUMBER: &str = "low_seven_bit_groups()";
const TAG: &str = "wire_field()";
const SPAN: &str = "wire_span()";
const HASH: &str = "sha256_bytes()";
const COMPARE: &str = "matches_sha256()";
const HEX: &str = "matches_hex_digest()";
const SIGNATURE: &str = "signature_identity()";
const MATERIAL: &str = "content_identity()";
const RUN: &str = "run_identity()";
const PROFILE: &str = "package_profile()";
const CATALOG: &str = "bundle_catalog()";
const LZ4: &str = "decompress_lz4()";
const TOKEN: &str = "type_token_json()";
const ENUM: &str = "enum_json()";
const CONSTANT: &str = "constant_row()";
const STRUCTURE: &str = "structure_json()";
const TYPES: &str = "type_row()";
const RULE_ROW: &str = "rule_row()";
const PAYLOAD: &str = "certificate_json()";
const LABELS: &str = "snapshot_labels()";
const FIELDS: &str = "record_locations()";
const RECORD: &str = "record_material()";
const CHECK_ENUM: &str = "recognize_enum_json()";
const CHECK_CONSTANT: &str = "recognize_constant_row()";
const CHECK_STRUCTURE: &str = "recognize_structure_json()";
const CHECK_TYPES: &str = "recognize_type_row()";
const CHECK_RULE_ROW: &str = "recognize_rule_row()";
const CHECK_FIELDS: &str = "recognize_record()";
const CHECK_RECORD: &str = "canonical_record()";
pub(super) const CONTRACTS: &[(&str, &str)] = &[
    (LABEL, "(> n0 0)"),
    (PRINT, "false"),
    (SHAPE, "false"),
    (
        INDEX,
        "(and (>= n0 3) (= b0_0 123) (= penultimate 125) (= last 10))",
    ),
    (HASH, "(and (<= n0 6291968) (= n1 32))"),
    (COMPARE, "(= n1 32)"),
    (HEX, "(= n0 64)"),
    (SIGNATURE, "(= n0 64)"),
    (MATERIAL, "(= n2 64)"),
    (RUN, "(>= n0 66)"),
    (PROFILE, "(>= n0 186)"),
    (CATALOG, "(> n0 0)"),
    (LZ4, "(and (<= 1 n0 1052704) (<= 1 n1 1048576))"),
    (TOKEN, "(> n0 0)"),
    (ENUM, "(<= n0 2048)"),
    (CHECK_ENUM, "(<= n0 2048)"),
    (CONSTANT, "(and (>= n0 66) (>= n1 24))"),
    (CHECK_CONSTANT, "(and (>= n0 66) (>= n1 24))"),
    (STRUCTURE, "(> n0 0)"),
    (CHECK_STRUCTURE, "(> n0 0)"),
    (
        TYPES,
        "(and (<= 132 n0 8192) (= b0_0 18) (= b0_1 64) (= b0_66 26) (= b0_67 64))",
    ),
    (
        CHECK_TYPES,
        "(and (<= 132 n0 8192) (= b0_0 18) (= b0_1 64) (= b0_66 26) (= b0_67 64))",
    ),
    (
        RULE_ROW,
        "(and (<= 132 n0 8192) (= b0_0 18) (= b0_1 64) (= b0_66 26) (= b0_67 64))",
    ),
    (
        CHECK_RULE_ROW,
        "(and (<= 132 n0 8192) (= b0_0 18) (= b0_1 64) (= b0_66 26) (= b0_67 64))",
    ),
    (PAYLOAD, "(> n0 0)"),
    (LABELS, "(>= n2 322)"),
    (
        FIELDS,
        "(and (<= n0 1048576) (>= n2 16) (or (<= 1 x1 8) (= x1 10) (<= 14 x1 18)))",
    ),
    (
        CHECK_FIELDS,
        "(and (<= n0 1048576) (>= n2 16) (or (<= 1 x1 8) (= x1 10) (<= 14 x1 18)))",
    ),
    (
        RECORD,
        "(and (or (distinct x1 8) (>= n2 29)) (or (distinct x1 18) (>= n2 47)))",
    ),
    (
        CHECK_RECORD,
        "(and (or (distinct x1 8) (>= n2 29)) (or (distinct x1 18) (>= n2 47)))",
    ),
    (SEARCH, "(>= n0 41)"),
    (FIELD, "(>= n0 (* 8 (+ x1 1)))"),
    (PACK, "(> x2 0)"),
    (NUMBER, "(<= n0 10)"),
    (TAG, "(< x1 n0)"),
    (SPAN, "(< x1 n0)"),
    (aggregate::PAIR, "(> n0 0)"),
    (aggregate::TEXT, "(<= n0 32768)"),
    (aggregate::CLAUSE, "(<= n0 32768)"),
    (aggregate::OUTCOME, "(<= n0 32768)"),
    (aggregate::TRAP, "(<= n0 32768)"),
    (aggregate::COMMANDS, "(<= n0 32768)"),
    (aggregate::DECLARATION, "(<= n0 32768)"),
    (aggregate::SYSCALL, "(<= n0 32768)"),
    (aggregate::SINGLE, "(<= n0 32768)"),
    (aggregate::ENTRY, "(<= n0 32768)"),
    (aggregate::BOUNDARY, "(<= n0 32768)"),
];

fn bad() -> crate::Error {
    invalid("unsupported framing transition")
}
fn require(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(bad())
    }
}
fn bin<'a>(v: &'a Expr, operator: &str) -> Result<(&'a Expr, &'a Expr)> {
    let Expr::Binary(op, a, b) = v else {
        return Err(bad());
    };
    require(op == operator)?;
    Ok((a, b))
}
fn init(v: &Op) -> Result<&Expr> {
    if let Let(_, e) = v {
        Ok(e)
    } else {
        Err(bad())
    }
}
fn reject(v: &Op) -> Result<&Expr> {
    match v {
        ExitIf(test, N(_, 0)) => Ok(test),
        ReturnCopyIf(test, Bytes::Literal(b)) if b.is_empty() => Ok(test),
        _ => Err(bad()),
    }
}
fn stop(v: &Op) -> Result<&Expr> {
    let Branch(test, y, n) = v else {
        return Err(bad());
    };
    require(matches!(y.as_slice(), [Break]) && n.is_empty())?;
    Ok(test)
}
// A distinct SMT namespace for arbitrary loop-head values, independent
// of the input variables in the pre-existing refusal query.
fn term(v: &Expr) -> Result<String> {
    Ok(match v {
        N(Bool, b) => (*b != 0).to_string(),
        N(_, n) => n.to_string(),
        R(i) => format!("s{i}"),
        Expr::Length(i) => format!("len{i}"),
        Expr::Index(i, j) => format!("(at{i} {})", term(j)?),
        Expr::Cast(Usize | U64, x) => term(x)?,
        Expr::Cast(U8, x) => format!("(mod {} 256)", term(x)?),
        Expr::Cast(U32, x) => format!("(mod {} 4294967296)", term(x)?),
        Expr::Not(x) => format!("(not {})", term(x)?),
        Expr::Select(c, y, n) => format!("(ite {} {} {})", term(c)?, term(y)?, term(n)?),
        Expr::Binary(op, a, b) => {
            let l = term(a)?;
            let r = term(b)?;
            let op = match op.as_str() {
                "&&" => "and",
                "||" => "or",
                "==" => "=",
                "!=" => "distinct",
                "+" | "-" | "*" | "<" | "<=" | ">" | ">=" => op,
                ">>" if matches!(**b, N(_, 2 | 4 | 6 | 8 | 24 | 32)) => {
                    return Ok(format!(
                        "(div {l} {})",
                        1u64 << r.parse::<u32>().map_err(|_| bad())?
                    ))
                }
                "/" if matches!(**b, N(_, 1..)) => "div",
                "%" if matches!(**b, N(_, 1..)) => "mod",
                "&" if matches!(**b, N(_, 1 | 3 | 7 | 15 | 63 | 127 | 255 | 65535)) => {
                    return Ok(format!("(mod {l} (+ 1 {r}))"))
                }
                _ => return Err(bad()),
            };
            format!("({op} {l} {r})")
        }
        _ => return Err(bad()),
    })
}
#[derive(Default)]
struct Proof {
    decl: String,
    errors: Vec<String>,
}
impl Proof {
    fn variables(&mut self, slots: usize, booleans: &[usize]) {
        for i in 0..slots {
            let ty = if booleans.contains(&i) { "Bool" } else { "Int" };
            self.decl.push_str(&format!("(declare-const s{i} {ty})(declare-const len{i} Int)(declare-fun at{i} (Int) Int)\n"))
        }
    }
    fn check(&mut self, e: &Expr, spec: &str) -> Result<()> {
        self.errors.push(format!("(distinct {} {spec})", term(e)?));
        Ok(())
    }
    fn invariant(&mut self, p: &str) {
        self.errors.push(format!("(not {p})"))
    }
    fn fail(&mut self, op: &Op, spec: &str) -> Result<()> {
        self.check(reject(op)?, spec)
    }
    fn start(&mut self, op: &Op, spec: &str) -> Result<()> {
        self.check(init(op)?, spec)
    }
}
fn pinned(call: &records::Call, rule: &str) -> Result<()> {
    let hash = &call.reference.required_contract_hash;
    require(
        rules().iter().any(|(h, p, _)| h == hash && p == rule) || scalar_rule(hash) == Some(rule),
    )
}

pub(super) fn derive(
    p: &Program,
    predicate: &str,
    ast: &Value,
    decl: &mut String,
) -> Result<String> {
    let mut proof = Proof::default();
    let (parameters, result) = match predicate {
        HASH => {
            digest::hash(&mut proof, p)?;
            (vec!["Sequence<U8>", "&mut [U8]"], "bool")
        }
        COMPARE => {
            identity::compare(&mut proof, p)?;
            (vec!["Sequence<U8>", "Sequence<U8>"], "bool")
        }
        HEX => {
            identity::check(&mut proof, p, predicate)?;
            (vec!["Sequence<U8>", "Sequence<U8>"], "bool")
        }
        SIGNATURE => {
            identity::check(&mut proof, p, predicate)?;
            (vec!["Sequence<U8>", "Sequence<U8>"], "bool")
        }
        MATERIAL => {
            identity::check(&mut proof, p, predicate)?;
            (vec!["Sequence<U8>", "Sequence<U8>", "Sequence<U8>"], "bool")
        }
        RUN => {
            identity::check(&mut proof, p, predicate)?;
            (vec!["Sequence<U8>", "Sequence<U8>"], "bool")
        }
        PROFILE => {
            identity::profile(&mut proof, p)?;
            (vec!["Sequence<U8>", "u8"], "bool")
        }
        CATALOG => {
            identity::catalog(&mut proof, p)?;
            (vec!["Sequence<U8>", "Sequence<U8>"], "bool")
        }
        LZ4 => {
            block::decode(&mut proof, p)?;
            (vec!["Sequence<U8>", "MutSequence<U8>"], "bool")
        }
        TOKEN => {
            rows::token(&mut proof, p)?;
            (vec!["Sequence<U8>"], "Vector<U8>")
        }
        ENUM | CHECK_ENUM => {
            rows::enumeration(&mut proof, p, predicate == CHECK_ENUM)?;
            (vec!["Sequence<U8>"], "Vector<U8>")
        }
        CONSTANT | CHECK_CONSTANT => {
            rows::constant(&mut proof, p, predicate == CHECK_CONSTANT)?;
            (vec!["Sequence<U8>", "Sequence<U8>", "bool"], "Vector<U8>")
        }
        STRUCTURE | CHECK_STRUCTURE => {
            rows::structure(&mut proof, p, predicate == CHECK_STRUCTURE)?;
            (vec!["Sequence<U8>", "Sequence<U8>"], "Vector<U8>")
        }
        TYPES | CHECK_TYPES => {
            rows::types(&mut proof, p, predicate == CHECK_TYPES)?;
            (vec!["Sequence<U8>", "bool"], "Vector<U8>")
        }
        RULE_ROW | CHECK_RULE_ROW => {
            rows::rule(&mut proof, p, predicate == CHECK_RULE_ROW)?;
            (vec!["Sequence<U8>"], "Vector<U8>")
        }
        PAYLOAD => {
            rows::payload::render(&mut proof, p)?;
            (vec!["Sequence<U8>", "Sequence<U8>"], "Vector<U8>")
        }
        LABELS => {
            layout::labels(&mut proof, p)?;
            (
                vec!["Sequence<U8>", "Sequence<U8>", "MutSequence<U8>"],
                "bool",
            )
        }
        FIELDS | CHECK_FIELDS => {
            layout::fields(&mut proof, p, predicate == CHECK_FIELDS)?;
            (vec!["Sequence<U8>", "u8", "MutSequence<U8>"], "bool")
        }
        RECORD | CHECK_RECORD => {
            rows::record::render(&mut proof, p, predicate == CHECK_RECORD)?;
            (
                vec!["Sequence<U8>", "u8", "Sequence<U8>", "bool"],
                "Vector<U8>",
            )
        }
        LABEL => {
            printable::cursor(&mut proof, p)?;
            (vec!["Sequence<U8>"], "usize")
        }
        PRINT | SHAPE => {
            printable::render(&mut proof, p, predicate)?;
            (vec!["Sequence<U8>", "Sequence<U8>"], "Vector<U8>")
        }
        INDEX => {
            index::entries(&mut proof, p)?;
            (vec!["Sequence<U8>", "MutSequence<U8>"], "usize")
        }
        SEARCH => {
            index::search(&mut proof, p)?;
            (vec!["MutSequence<U8>", "Sequence<U8>", "u64"], "bool")
        }
        FIELD => {
            wire::location(&mut proof, p)?;
            (vec!["Sequence<U8>", "u8"], "u64")
        }
        PACK => {
            wire::pack(&mut proof, p)?;
            (vec!["Sequence<U8>", "Sequence<U8>", "u8"], "Vector<U8>")
        }
        NUMBER => {
            wire::number(&mut proof, p)?;
            (vec!["Sequence<U8>"], "u64")
        }
        TAG => {
            wire::decode_field(&mut proof, p, false)?;
            (vec!["Sequence<U8>", "usize"], "u64")
        }
        SPAN => {
            wire::decode_field(&mut proof, p, true)?;
            (vec!["Sequence<U8>", "usize", "u8"], "u64")
        }
        aggregate::PAIR => {
            aggregate::pair(&mut proof, p)?;
            (vec!["Sequence<U8>", "bool", "Sequence<U8>"], "Vector<U8>")
        }
        name if aggregate::SCHEMAS.contains(&name) => {
            aggregate::render(&mut proof, p, name)?;
            (vec!["Sequence<U8>", "Sequence<U8>"], "Vector<U8>")
        }
        _ => return Ok("false".into()),
    };
    require(
        ast["body"]["parameters"] == json!(parameters)
            && ast["body"]["result"] == result
            && !proof.errors.is_empty(),
    )?;
    decl.push_str(&proof.decl);
    Ok(format!("(or {})", proof.errors.join(" ")))
}
