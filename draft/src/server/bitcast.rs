//! Typed, lossless reinterpretation of floating-point representations.

use super::{validation, Result};
use syn::{parse_quote, Expr, ExprCall, GenericArgument, PathArguments, Type};

pub(super) const NAME: &str = "bitcast";

const FORMATS: &[(&str, &str, &str)] = &[
    ("e4m3fn", "U8", "F8E4M3FN"),
    ("e5m2", "U8", "F8E5M2"),
    ("f16", "U16", "F16"),
    ("f32", "U32", "F32"),
    ("f64", "U64", "F64"),
];

pub(super) fn supports(edition: &str) -> bool {
    matches!(
        edition,
        llmlang_spg::UNSIGNED_LANGUAGE_VERSION
            | llmlang_spg::SIMD_LANGUAGE_VERSION
            | llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    )
}

pub(super) fn legacy_pair(name: &str) -> Option<(&'static str, &'static str)> {
    let (direction, suffix) = name.split_once("_bits_")?;
    let (_, word, float) = FORMATS.iter().find(|(format, _, _)| *format == suffix)?;
    match direction {
        "from" => Some((word, float)),
        "to" => Some((float, word)),
        _ => None,
    }
}

pub(super) fn retired(name: &str) -> bool {
    name.strip_prefix("builtin__").and_then(legacy_pair).is_some()
}

pub(super) fn legacy_wrapper(body: &str) -> bool {
    body.strip_prefix("{\n    ")
        .and_then(|call| call.strip_suffix("(value)\n}"))
        .is_some_and(retired)
}

pub(super) fn has_type_arguments(path: &syn::Path) -> bool {
    path.segments.len() == 1
        && path.segments.first().is_some_and(|segment| {
            segment.ident == NAME && !segment.arguments.is_empty()
        })
}

#[derive(Clone, Copy)]
pub(super) struct Pair {
    pub source: &'static str,
    pub target: &'static str,
    float: &'static str,
    to_float: bool,
}

impl Pair {
    pub fn new(source: &str, target: &str) -> Result<Self> {
        for &(_, word, float) in FORMATS {
            if (source, target) == (word, float) {
                return Ok(Self {
                    source: word,
                    target: float,
                    float,
                    to_float: true,
                });
            }
            if (source, target) == (float, word) {
                return Ok(Self {
                    source: float,
                    target: word,
                    float,
                    to_float: false,
                });
            }
        }
        Err(validation(format!("unsupported bitcast pair {source} -> {target}")))
    }

    pub fn parse(call: &ExprCall) -> Result<Self> {
        let malformed = || validation("expected bitcast::<Source, Target>(value)");
        let Expr::Path(path) = call.func.as_ref() else {
            return Err(malformed());
        };
        let Some(segment) = path.path.segments.first() else {
            return Err(malformed());
        };
        if !call.attrs.is_empty()
            || path.qself.is_some()
            || !path.attrs.is_empty()
            || path.path.leading_colon.is_some()
            || path.path.segments.len() != 1
            || segment.ident != NAME
            || call.args.len() != 1
        {
            return Err(malformed());
        }
        let PathArguments::AngleBracketed(arguments) = &segment.arguments else {
            return Err(malformed());
        };
        let mut arguments = arguments.args.iter();
        let name = |argument: Option<&GenericArgument>| {
            let Some(GenericArgument::Type(Type::Path(path))) = argument else {
                return Err(malformed());
            };
            path.path.get_ident().filter(|_| path.qself.is_none())
                .map(ToString::to_string).ok_or_else(malformed)
        };
        let source = name(arguments.next())?;
        let target = name(arguments.next())?;
        if arguments.next().is_some() {
            return Err(malformed());
        }
        Self::new(&source, &target)
    }

    pub fn lower(self, argument: &Expr, version: &str) -> Result<Expr> {
        let float = llmlang_spg::float_kind(version, self.float)
            .ok_or_else(|| validation("bitcast float type is unavailable in this language edition"))?;
        let float = syn::Ident::new(float, proc_macro2::Span::call_site());
        Ok(if self.to_float {
            parse_quote!(#float::from_bits(#argument))
        } else {
            parse_quote!(#float::to_bits(#argument))
        })
    }
}
