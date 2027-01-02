use super::*;
use crate::canonical_ast::{ByteRange, MatchArm, Pattern};
use syn::{braced, parse::{Parse, ParseStream}, Ident, LitByte, LitInt, Token};

pub(super) struct ByteControl {
    parameter: Ident,
    source: Source,
}

enum Source {
    Match(Vec<(Option<Vec<ByteRange>>, u8)>),
    Shift { left: bool, count: u32 },
}

impl Parse for ByteControl {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let body;
        braced!(body in input);
        let (parameter, source) = if body.peek(Token![match]) {
            body.parse::<Token![match]>()?;
            let parameter = body.parse()?;
            let branches;
            braced!(branches in body);
            let mut arms = Vec::new();
            while !branches.is_empty() {
                let pattern = if branches.peek(Token![_]) {
                    branches.parse::<Token![_]>()?;
                    None
                } else {
                    let mut ranges = Vec::new();
                    loop {
                        let start = branches.parse::<LitByte>()?.value();
                        let end = if branches.peek(Token![..=]) {
                            branches.parse::<Token![..=]>()?;
                            branches.parse::<LitByte>()?.value()
                        } else {
                            start
                        };
                        if end < start {
                            return Err(branches.error("byte interval endpoints are reversed"));
                        }
                        ranges.push(ByteRange { start, end });
                        if !branches.peek(Token![|]) { break; }
                        branches.parse::<Token![|]>()?;
                    }
                    Some(ranges)
                };
                branches.parse::<Token![=>]>()?;
                branches.parse::<Token![return]>()?;
                arms.push((pattern, branches.parse::<LitByte>()?.value()));
                if !branches.is_empty() {
                    branches.parse::<Token![,]>()?;
                }
            }
            (parameter, Source::Match(arms))
        } else {
            let parameter = body.parse()?;
            let left = if body.peek(Token![<<]) {
                body.parse::<Token![<<]>()?;
                true
            } else {
                body.parse::<Token![>>]>()?;
                false
            };
            let literal = body.parse::<LitInt>()?;
            let count = literal.base10_parse()?;
            if !literal.suffix().is_empty() || count >= 64 {
                return Err(body.error("USize shift requires an unsuffixed literal from 0 to 63"));
            }
            (parameter, Source::Shift { left, count })
        };
        if !body.is_empty() {
            return Err(body.error("unexpected statements after byte match or shift"));
        }
        Ok(Self { parameter, source })
    }
}

fn byte(value: u8) -> String {
    if value.is_ascii_graphic() && value != 39 && value != 92 {
        return format!("b'{}'", char::from(value));
    }
    format!("b'\\x{value:02x}'")
}

impl ByteControl {
    pub(super) fn render(&self) -> String {
        match &self.source {
            Source::Match(arms) => {
                let mut text = format!("{{\n    match {} {{\n", self.parameter);
                for (ranges, value) in arms {
                    let pattern = ranges.as_ref().map_or_else(|| "_".to_owned(), |ranges| {
                        ranges.iter().map(|range| {
                            let start = byte(range.start);
                            if range.start == range.end { start }
                            else { format!("{start}..={}", byte(range.end)) }
                        }).collect::<Vec<_>>().join(" | ")
                    });
                    text.push_str(&format!("        {pattern} => return {},\n", byte(*value)));
                }
                text.push_str("    }\n}");
                text
            }
            Source::Shift { left, count } => {
                let operator = if *left { "<<" } else { ">>" };
                format!("{{\n    {} {operator} {count}\n}}", self.parameter)
            }
        }
    }

    pub(super) fn check_signature(&self, signature: &FunctionSignature) -> Result<()> {
        let kind = match self.source {
            Source::Match(_) => "U8",
            Source::Shift { .. } => "USize",
        };
        let typed = &signature.typed;
        if typed["result"] == kind && typed.get("safety").is_none()
            && typed.get("callable_kind").is_none() && typed.get("type_parameters").is_none()
            && typed["parameters"].as_array().is_some_and(|parameters| {
                matches!(parameters.as_slice(), [parameter]
                    if parameter["type"] == kind && parameter["name"] == self.parameter.to_string())
            })
        {
            return Ok(());
        }
        Err(invalid("named byte control body disagrees with its exact signature"))
    }

    pub(super) fn body(&self) -> ScalarBody {
        let (kind, statement) = match &self.source {
            Source::Match(arms) => (ScalarType::U8, Statement::Match {
                scrutinee: Expression::Binding { id: 0 },
                arms: arms.iter().map(|(ranges, value)| MatchArm {
                    pattern: ranges.clone().map_or(Pattern::Wildcard, |ranges| Pattern::ByteRanges { ranges }),
                    statements: vec![Statement::Return {
                        value: Expression::Integer { ty: ScalarType::U8, value: value.to_string() },
                    }],
                }).collect(),
                temporary: None,
            }),
            Source::Shift { left, count } => (ScalarType::Usize, Statement::Return {
                value: Expression::WordShift {
                    left_shift: *left, operand: Box::new(Expression::Binding { id: 0 }), count: *count,
                },
            }),
        };
        ScalarBody {
            callable_kind: ScalarCallableKind::Synchronous,
            callable_form: ScalarCallableForm::Ordinary,
            parameters: vec![BodyType::Scalar(kind)],
            result: BodyType::Scalar(kind),
            statements: vec![statement],
        }
    }
}
