//! Independent finite replay for an immutable slice and a signed request.
//! Neither syn nor the producer's binding ids, control paths or evaluation
//! results are inputs. Restrict the grammar to total checked scalar operations.
use super::super::MAX_SOURCE_BYTES;

#[derive(Clone, Copy, PartialEq)]
enum Ty {
    Signed,
    Size,
    Byte,
    Bool,
}
use Ty::*;

enum Expr<'a> {
    Local(usize),
    Literal(i64),
    Length,
    Load(Box<Self>),
    Cast(Box<Self>, Ty),
    Binary(&'a str, Box<Self>, Box<Self>),
}

struct State {
    locals: Vec<i64>,
    length: i64,
    byte: u8,
    slot: Option<i64>,
}

impl Expr<'_> {
    fn eval(&self, s: &mut State) -> Option<i64> {
        match self {
            Self::Local(i) => s.locals.get(*i).copied(),
            Self::Literal(n) => Some(*n),
            Self::Length => Some(s.length),
            Self::Load(index) => {
                let k = index.eval(s)?;
                if !(0..s.length).contains(&k) || s.slot.replace(k).is_some() {
                    return None;
                }
                Some(i64::from(s.byte))
            }
            Self::Cast(e, t) => {
                let n = e.eval(s)?;
                (*t != Size || n >= 0).then_some(n)
            }
            Self::Binary(op, x, y) => {
                let a = x.eval(s)?;
                if (*op == "&&" && a == 0) || (*op == "||" && a != 0) {
                    return Some(a);
                }
                let b = y.eval(s)?;
                Some(match *op {
                    "+" => a.checked_add(b)?,
                    "-" => a.checked_sub(b)?,
                    "*" => a.checked_mul(b)?,
                    "==" => (a == b) as i64,
                    "!=" => (a != b) as i64,
                    "<" => (a < b) as i64,
                    ">" => (a > b) as i64,
                    ">=" => (a >= b) as i64,
                    "<=" => (a <= b) as i64,
                    "&&" | "||" => b,
                    _ => return None,
                })
            }
        }
    }
}

// Keep the lexer separate from the source projector. Reject unknown bytes,
// comments, joined literals, attributes and syntax outside this grammar.
struct Parser<'a> {
    tokens: std::vec::IntoIter<&'a str>,
    slice: &'a str,
    locals: Vec<(&'a str, Ty)>,
    predicate: bool,
    loads: usize,
    nodes: usize,
    bounds: bool,
}

impl<'a> Parser<'a> {
    fn new(mut src: &'a str, slice: &'a str, request: &'a str, predicate: bool) -> Option<Self> {
        if !src.is_ascii() || src.len() > MAX_SOURCE_BYTES || slice == request {
            return None;
        }
        let mut tokens = Vec::new();
        while !src.is_empty() {
            src = src.trim_start();
            if src.is_empty() {
                break;
            }
            let word = src
                .bytes()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
                .count();
            let width = if word != 0 {
                word
            } else if matches!(
                src.get(..2),
                Some("::" | "==" | "!=" | "<=" | ">=" | "||" | "&&")
            ) {
                2
            } else if "()[]{};=<>+-*".contains(&src[..1]) {
                1
            } else {
                return None;
            };
            let (token, rest) = src.split_at(width);
            tokens.push(token);
            src = rest;
        }
        Some(Self {
            tokens: tokens.into_iter(),
            slice,
            locals: vec![(request, Signed)],
            predicate,
            loads: 0,
            nodes: 0,
            bounds: false,
        })
    }
    fn take(&mut self, t: &str) -> Option<()> {
        (self.tokens.next()? == t).then_some(())
    }
    fn peek(&self) -> Option<&'a str> {
        self.tokens.as_slice().first().copied()
    }

    // Precedence climbing. Arithmetic is signed, size values are only
    // compared or converted. Every accepted size fits in the signed carrier.
    fn expr(&mut self, min: u8, depth: usize) -> Option<(Expr<'a>, Ty)> {
        if depth > 48 || self.nodes >= 192 {
            return None;
        }
        self.nodes += 1;
        let token = self.tokens.next()?;
        let (mut left, mut ty) = match token {
            "(" => {
                let inner = self.expr(0, depth + 1)?;
                self.take(")")?;
                inner
            }
            "slice" if self.peek() == Some("::") => {
                for part in ["::", "len", "(", self.slice, ")"] {
                    self.take(part)?
                }
                (Expr::Length, Size)
            }
            name if name == self.slice => {
                self.take("[")?;
                let (index, t) = self.expr(0, depth + 1)?;
                self.take("]")?;
                if t != Size && !(self.predicate && t == Signed) {
                    return None;
                }
                self.loads += 1;
                (Expr::Load(Box::new(index)), Byte)
            }
            n if n.as_bytes()[0].is_ascii_digit() => {
                let (digits, t) = n.strip_suffix("usize").map_or((n, Signed), |d| (d, Size));
                (Expr::Literal(digits.parse().ok()?), t)
            }
            name => {
                let i = self.locals.iter().rposition(|(n, _)| *n == name)?;
                (Expr::Local(i), self.locals[i].1)
            }
        };
        while let Some(op) = self.peek() {
            let precedence = match op {
                "||" => 1,
                "and" if self.bounds => 2,
                "&&" if !self.bounds => 2,
                "==" | "!=" | "<" | ">" | "<=" | ">=" => 3,
                "+" | "-" => 4,
                "*" => 5,
                "as" => 6,
                _ => break,
            };
            if precedence < min {
                break;
            }
            self.tokens.next()?;
            if op == "as" {
                ty = match (ty, self.tokens.next()?) {
                    (Size | Byte | Signed, "I64") => Signed,
                    (Signed, "Usize") => Size,
                    _ => return None,
                };
                left = Expr::Cast(Box::new(left), ty);
                self.nodes += 1;
                if self.nodes > 192 {
                    return None;
                }
                continue;
            }
            let (right, other) = self.expr(precedence + 1, depth + 1)?;
            if ty != other {
                return None;
            }
            ty = match precedence {
                1 | 2 if ty == Bool => Bool,
                3 if ty != Bool => Bool,
                4 | 5 if ty == Signed => Signed,
                _ => return None,
            };
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Some((left, ty))
    }
}

enum Step<'a> {
    Bind(Expr<'a>),
    RejectIf(Expr<'a>),
}

pub(super) struct Program<'a> {
    steps: Vec<Step<'a>>,
    result: Expr<'a>,
}

impl<'a> Program<'a> {
    pub(super) fn parse(
        source: &'a str,
        slice: &'a str,
        request: &'a str,
        predicate: bool,
    ) -> Option<Self> {
        let mut p = Parser::new(source, slice, request, predicate)?;
        let mut steps = Vec::new();
        let mut explicit_return = false;
        if predicate {
            p.take("result")?;
            p.take("==")?;
        } else {
            p.take("{")?;
            loop {
                match p.peek()? {
                    "let" => {
                        p.take("let")?;
                        let name = p.tokens.next()?;
                        if name == slice
                            || llmlang_spg::canonical_ast::binding_ident(name).is_none()
                        {
                            return None;
                        }
                        p.take("=")?;
                        let (value, t) = p.expr(0, 0)?;
                        p.take(";")?;
                        steps.push(Step::Bind(value));
                        // The initializer still sees the previous binding.
                        p.locals.push((name, t));
                    }
                    "if" => {
                        p.take("if")?;
                        let (guard, Bool) = p.expr(0, 0)? else {
                            return None;
                        };
                        // No admitted execution may take an early exit. Only
                        // accept inert integer returns in the excluded branch.
                        p.take("{")?;
                        p.take("return")?;
                        if p.peek() == Some("-") {
                            p.take("-")?
                        }
                        p.tokens.next()?.parse::<i64>().ok()?;
                        p.take(";")?;
                        p.take("}")?;
                        steps.push(Step::RejectIf(guard));
                    }
                    "return" => {
                        p.take("return")?;
                        explicit_return = true;
                        break;
                    }
                    _ => break,
                }
            }
        }
        let (result, Signed) = p.expr(0, 0)? else {
            return None;
        };
        if explicit_return {
            p.take(";")?;
        }
        if !predicate {
            p.take("}")?
        }
        (p.peek().is_none() && p.loads == 1).then_some(Self { steps, result })
    }
    pub(super) fn run(&self, length: i64, request: i64, byte: u8) -> Option<(i64, i64)> {
        let mut s = State {
            locals: vec![request],
            length,
            byte,
            slot: None,
        };
        for step in &self.steps {
            match step {
                Step::Bind(e) => {
                    let value = e.eval(&mut s)?;
                    s.locals.push(value)
                }
                Step::RejectIf(e) => {
                    if e.eval(&mut s)? != 0 {
                        return None;
                    }
                }
            }
        }
        let result = self.result.eval(&mut s)?;
        Some((s.slot?, result))
    }
}

/// Independently reconstruct the three facts covering the replay domain.
/// Type checking precedes normalization, so size and signed comparisons
/// cannot be exchanged. Return whether this rule constrains the size.
#[derive(Default)]
pub(super) struct Domain {
    limit: Option<u64>,
    lower: bool,
    upper: bool,
}

impl Domain {
    pub(super) fn require(&mut self, source: &str, slice: &str, index: &str) -> Option<bool> {
        let mut parser = Parser::new(source, slice, index, true)?;
        parser.bounds = true;
        let (expr, Bool) = parser.expr(0, 0)? else {
            return None;
        };
        if parser.peek().is_some() || parser.loads != 0 {
            return None;
        }
        self.accept(&expr)
    }

    fn accept(&mut self, expr: &Expr<'_>) -> Option<bool> {
        use Expr::*;
        let Binary(op, x, y) = expr else { return None };
        let (a, b, strict) = match *op {
            "and" => {
                let left = self.accept(x)?;
                let right = self.accept(y)?;
                return Some(left || right);
            }
            "<" | "<=" => (x.as_ref(), y.as_ref(), *op == "<"),
            ">" | ">=" => (y.as_ref(), x.as_ref(), *op == ">"),
            _ => return None,
        };
        match (a, b, strict) {
            (Length, Literal(n), _) => {
                let cap = u64::try_from(*n).ok()?.checked_sub(u64::from(strict))?;
                self.limit = Some(self.limit.map_or(cap, |old| old.min(cap)));
                return Some(true);
            }
            (Literal(0), Local(0), false) => self.lower = true,
            (Local(0), Cast(len, Signed), true) if matches!(len.as_ref(), Length) => {
                self.upper = true
            }
            _ => return None,
        }
        Some(false)
    }

    pub(super) fn cap(self) -> Option<u64> {
        (self.lower && self.upper).then_some(self.limit?)
    }
}

#[test]
fn independently_require_both_signed_bounds_and_a_typed_size_limit() {
    let derive = |text: &str| {
        let mut d = Domain::default();
        d.require(text, "buffer", "k")?;
        d.cap()
    };
    let bounds = "(slice::len(buffer) as I64) > k and (k >= 0)";
    let text = format!("(7usize > slice::len(buffer)) and ({bounds})");
    assert_eq!(derive(&text), Some(6));
    for bad in [
        text.replace("> k", ">= k"),
        text.replace(">= 0", "<= 0"),
        text.replace("7usize", "7"),
        text.replace("buffer", "other"),
        text.replace(" and ", " || "),
        text.replace("as I64", "as Usize"),
        bounds.to_owned(),
        format!("{text} trailing"),
    ] {
        assert_eq!(derive(&bad), None, "{bad}");
    }
}
