//! Parse floating contract predicates with the scalar clause syntax.

use super::{
    contract_frontend,
    floating_terms::{invalid, Expr, Formula, Kind, Literal, Symbol, Term},
    Result,
};
use serde_json::Value;
use std::collections::BTreeMap;

const MAX_NESTING: usize = 160;
const MAX_TOKENS: usize = 8192;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Name(&'a str),
    Number(&'a str),
    Syntax(&'a str),
    End,
}

fn lex(source: &str) -> Result<Vec<Token<'_>>> {
    let mut source = source;
    let mut tokens = Vec::new();
    while !source.is_empty() {
        source = source.trim_start_matches(|character: char| character.is_ascii_whitespace());
        let Some(&first) = source.as_bytes().first() else {
            break;
        };
        let length = if first.is_ascii_alphabetic() || first == b'_' {
            let length = source
                .bytes()
                .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                .count();
            let raw = &source[..length];
            tokens.push(if matches!(raw, "and" | "or" | "not") {
                Token::Syntax(raw)
            } else {
                Token::Name(raw)
            });
            length
        } else if first.is_ascii_digit()
            || (first == b'.' && source.as_bytes().get(1).is_some_and(u8::is_ascii_digit))
        {
            let bytes = source.as_bytes();
            let length = if first == b'0'
                && bytes
                    .get(1)
                    .is_some_and(|byte| matches!(byte, b'x' | b'X' | b'o' | b'O' | b'b' | b'B'))
            {
                bytes
                    .iter()
                    .take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_')
                    .count()
            } else {
                let digits = |start: usize| {
                    start
                        + bytes[start..]
                            .iter()
                            .take_while(|byte| byte.is_ascii_digit() || **byte == b'_')
                            .count()
                };
                let mut end = digits(0);
                if bytes.get(end) == Some(&b'.') {
                    end = digits(end + 1);
                }
                if bytes
                    .get(end)
                    .is_some_and(|byte| matches!(byte, b'e' | b'E'))
                {
                    end += 1;
                    end += usize::from(
                        bytes
                            .get(end)
                            .is_some_and(|byte| matches!(byte, b'+' | b'-')),
                    );
                    end = digits(end);
                }
                end
            };
            tokens.push(Token::Number(&source[..length]));
            length
        } else {
            if !matches!(
                first,
                b'(' | b')'
                    | b','
                    | b'+'
                    | b'-'
                    | b'*'
                    | b'/'
                    | b'&'
                    | b'|'
                    | b'^'
                    | b'<'
                    | b'>'
                    | b'!'
                    | b'='
            ) {
                return Err(invalid("invalid floating-point predicate syntax"));
            }
            let length = if matches!(first, b'<' | b'>' | b'!' | b'=')
                && source.as_bytes().get(1) == Some(&b'=')
            {
                2
            } else {
                1
            };
            tokens.push(Token::Syntax(&source[..length]));
            length
        };
        source = &source[length..];
        if tokens.len() > MAX_TOKENS {
            return Err(invalid("floating-point predicate exceeds the size limit"));
        }
    }
    tokens.push(Token::End);
    Ok(tokens)
}

fn literal(raw: &str) -> Result<Expr> {
    let based = ["0x", "0X", "0o", "0O", "0b", "0B"]
        .iter()
        .any(|prefix| raw.starts_with(prefix));
    let integer = based || !raw.contains(['.', 'e', 'E']);
    if integer {
        return Ok(Expr::Literal(Literal {
            spelling: contract_frontend::parse_int(raw)?,
            integer,
            source: false,
        }));
    }
    for (index, byte) in raw.bytes().enumerate() {
        if byte == b'_'
            && (index == 0
                || !raw.as_bytes()[index - 1].is_ascii_digit()
                || !raw
                    .as_bytes()
                    .get(index + 1)
                    .is_some_and(u8::is_ascii_digit))
        {
            return Err(invalid("invalid floating-point predicate syntax"));
        }
    }
    Ok(Expr::Literal(Literal::decimal(raw, false)?))
}

struct Parser<'a, 'b> {
    formula: &'a mut Formula,
    environment: &'a BTreeMap<String, Term>,
    tokens: &'a [Token<'b>],
    index: usize,
}

impl Parser<'_, '_> {
    fn peek(&self) -> Token<'_> {
        self.tokens.get(self.index).copied().unwrap_or(Token::End)
    }

    fn take(&mut self) -> Token<'_> {
        self.index += 1;
        self.tokens
            .get(self.index - 1)
            .copied()
            .unwrap_or(Token::End)
    }

    fn eat(&mut self, symbol: &str) -> bool {
        if self.peek() != Token::Syntax(symbol) {
            return false;
        }
        self.index += 1;
        true
    }

    fn expect(&mut self, symbol: &str) -> Result<()> {
        self.eat(symbol)
            .then_some(())
            .ok_or_else(|| invalid("invalid floating-point predicate syntax"))
    }

    fn call(&mut self, name: &str, arguments: &[Expr]) -> Result<Term> {
        match (name, arguments) {
            ("f16_from_bits" | "f32_from_bits" | "f64_from_bits", [word]) => {
                let (integer, float) = match name {
                    "f16_from_bits" => ("U16", "F16"),
                    "f32_from_bits" => ("U32", "F32"),
                    _ => ("U64", "F64"),
                };
                let word = self.formula.typed(word.clone(), Kind(integer))?;
                Ok(Term::new(Kind(float), word.bits))
            }
            ("f80_from_words", [head, significand]) => {
                let head = self.formula.typed(head.clone(), Kind("U16"))?;
                let significand = self.formula.typed(significand.clone(), Kind("U64"))?;
                self.formula.f80_words("from_canonical_words", &[head, significand])
            }
            ("wrapping_add", [left, right]) => {
                let (left, right) = self.formula.operands(left.clone(), right.clone())?;
                let (result, _) = self.formula.checked_unsigned_arithmetic("+", left, right)?;
                Ok(result)
            }
            ("shift_left" | "shift_right", [value, Expr::Literal(count)]) if count.integer => {
                let count = count
                    .spelling
                    .parse::<u32>()
                    .map_err(|_| invalid("expected a nonnegative literal shift count"))?;
                self.formula
                    .shift_word(value.clone().term()?, name == "shift_left", count)
            }
            _ => {
                let arguments = arguments
                    .iter()
                    .cloned()
                    .map(Expr::term)
                    .collect::<Result<Vec<_>>>()?;
                self.formula.predicate(name, &arguments)
            }
        }
    }

    fn expression(&mut self, minimum: u8, depth: usize) -> Result<Expr> {
        if depth > MAX_NESTING {
            return Err(invalid("floating-point predicate nesting limit exceeded"));
        }
        let mut left = match self.take() {
            Token::Name("True") => Term::new(Kind("Bool"), self.formula.boolean(true)).into(),
            Token::Name("False") => Term::new(Kind("Bool"), self.formula.boolean(false)).into(),
            Token::Name(name) => {
                let name = name.to_owned();
                if self.eat("(") {
                    let mut arguments = Vec::new();
                    if !self.eat(")") {
                        loop {
                            arguments.push(self.expression(0, depth + 1)?);
                            if self.eat(")") {
                                break;
                            }
                            self.expect(",")?;
                            if self.eat(")") {
                                break;
                            }
                        }
                    }
                    self.call(&name, &arguments)?.into()
                } else {
                    self.environment
                        .get(&name)
                        .copied()
                        .ok_or_else(|| {
                            invalid(format!(
                                "unsupported floating-point predicate near {name:?}"
                            ))
                        })?
                        .into()
                }
            }
            Token::Number(number) => literal(number)?,
            Token::Syntax("-") => {
                let value = self.expression(10, depth + 1)?;
                self.formula.negate(value)?
            }
            Token::Syntax("not") if minimum <= 3 => {
                let operand = self.expression(3, depth + 1)?.condition()?;
                Term::new(Kind("Bool"), self.formula.not(operand)).into()
            }
            Token::Syntax("(") => {
                let term = self.expression(0, depth + 1)?;
                self.expect(")")?;
                term
            }
            _ => return Err(invalid("invalid floating-point predicate syntax")),
        };
        while let Token::Syntax(operator) = self.peek() {
            let Some((operator, binding)) = precedence(operator) else {
                break;
            };
            if binding < minimum {
                break;
            }
            self.index += 1;
            let right = self.expression(binding + 1, depth + 1)?;
            if binding == 4 {
                let mut comparisons = vec![
                    self.formula
                        .binary(operator, left, right.clone(), None)?
                        .bits,
                ];
                let mut middle = right;
                while let Token::Syntax(next) = self.peek() {
                    let Some((next, 4)) = precedence(next) else {
                        break;
                    };
                    self.index += 1;
                    let right = self.expression(binding + 1, depth + 1)?;
                    comparisons.push(self.formula.binary(next, middle, right.clone(), None)?.bits);
                    middle = right;
                }
                left = Term::new(Kind("Bool"), self.formula.and(&comparisons)).into();
            } else {
                left = self.formula.binary(operator, left, right, None)?.into();
            }
        }
        Ok(left)
    }
}

fn precedence(name: &str) -> Option<(&'static str, u8)> {
    Some(match name {
        "or" => ("or", 1),
        "and" => ("and", 2),
        "==" => ("==", 4),
        "!=" => ("!=", 4),
        "<" => ("<", 4),
        "<=" => ("<=", 4),
        ">" => (">", 4),
        ">=" => (">=", 4),
        "|" => ("|", 5),
        "^" => ("^", 6),
        "&" => ("&", 7),
        "+" => ("+", 8),
        "-" => ("-", 8),
        "*" => ("*", 9),
        "/" => ("/", 9),
        _ => return None,
    })
}

pub(super) fn compile(
    formula: &mut Formula,
    source: &Value,
    environment: &BTreeMap<String, Term>,
) -> Result<Symbol> {
    if let Some(value) = source.as_bool() {
        return Ok(formula.boolean(value));
    }
    let source = source
        .as_str()
        .ok_or_else(|| invalid("expected a floating-point predicate"))?;
    let layout = contract_frontend::expression_layout(source)?;
    let tokens = lex(&layout)?;
    let mut parser = Parser {
        formula,
        environment,
        tokens: &tokens,
        index: 0,
    };
    let result = parser.expression(0, 0)?.condition()?;
    if parser.peek() != Token::End {
        return Err(invalid("invalid floating-point predicate syntax"));
    }
    Ok(result)
}

// ADR-047 requires both raw words of the rounded value. Accept the
// unconditional equality or a partition of the full F80 exponent range.
// The thresholds and parameter name come from the provider's contract.
pub(super) fn guarantees_f80_truncation<'a>(
    parameter: &str, predicates: impl Iterator<Item = &'a str>,
) -> bool {
    use Token::{End, Number, Syntax};
    let equality = format!(
        "sign_exponent(result) == sign_exponent(trunc({parameter})) and significand(result) == significand(trunc({parameter}))"
    );
    let Ok(unconditional) = lex(&equality) else { return false };
    let guarded = format!("or ({equality})");
    let Ok(suffix) = lex(&guarded) else { return false };
    let exponent = format!("(sign_exponent({parameter}) & 0x7fff)");
    let Ok(head) = lex(&exponent) else { return false };
    let Some((End, head)) = head.split_last() else { return false };
    let limit = |raw: &str| contract_frontend::parse_int(raw).ok()?.parse::<u16>().ok();
    let mut ranges = Vec::new();
    for source in predicates {
        let Ok(layout) = contract_frontend::expression_layout(source) else { continue };
        let Ok(tokens) = lex(&layout) else { continue };
        if tokens == unconditional { return true; }
        let Some(guard) = tokens.strip_suffix(suffix.as_slice())
            .and_then(|t| t.strip_prefix(&[Syntax("not"), Syntax("(")]))
            .and_then(|t| t.strip_suffix(&[Syntax(")")]))
            .and_then(|t| t.strip_prefix(head))
        else { continue };
        let bounds = match guard {
            [Syntax("<"), Number(hi)] => (Some(0), limit(hi)),
            [Syntax(">="), Number(lo)] => (limit(lo), Some(0x8000)),
            [Syntax(">="), Number(lo), Syntax("and"), tail @ ..] => {
                let Some([Syntax("<"), Number(hi)]) = tail.strip_prefix(head) else { continue };
                (limit(lo), limit(hi))
            }
            _ => continue,
        };
        if let (Some(lo), Some(hi)) = bounds {
            ranges.push((lo, hi));
        }
    }
    ranges.sort_unstable();
    let mut end = 0;
    for (lo, hi) in ranges {
        if lo > end { break; }
        end = end.max(hi);
    }
    end >= 0x8000
}

#[test]
fn truncation_requires_complete_coverage_of_both_words() {
    let equality = "sign_exponent(result) == sign_exponent(trunc(x)) and significand(result) == significand(trunc(x))";
    let range = |op: &str| format!("not ((sign_exponent(x) & 0x7fff) {op}) or ({equality})");
    let low = range("< 100");
    let middle = range(">= 100 and (sign_exponent(x) & 0x7fff) < 200");
    let high = range(">= 200");
    let covers = |rules: &[&str]| guarantees_f80_truncation("x", rules.iter().copied());
    assert!(covers(&[equality]));
    assert!(covers(&[&high, &low, &middle]));
    assert!(!covers(&[&high, &low]));
    assert!(!covers(&[&high, &low, &middle.replace("trunc", "floor")]));
    assert!(!covers(&[&equality.replace("significand(result)", "significand(x)")]));
}
