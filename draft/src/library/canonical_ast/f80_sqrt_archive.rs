//! Closed comparison form for the normalized archived F80 square-root helpers.

use super::AST_ENCODING_VERSION;
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, LitInt, Stmt};

pub(crate) const KIND: &str = "f80_sqrt_archive_comparison";
pub const ODD: &str = "46487e6708ebf6fc11a153930c90a8546567a9a46efa7eae58eaed50bdfc85de";
pub const EVEN: &str = "e9a75b321f93e7be6230a213eed018d64a3e1cde6fa55a1a32cd720d2eac4a26";
pub const ODD_CONTRACT: &str = "cc83ef72b62e3b36e499bba05993dbb6662b5b5a2b2c8a7d9992a5ee1702b906";
pub const EVEN_CONTRACT: &str = "e54f31d289ddda99b11ea001707cdcddfbe097873f6ff1a26d6f4d60595a3241";

#[derive(Clone, Copy)]
pub enum Band {
    Odd,
    Even,
}

impl Band {
    fn body(self) -> Value {
        let (name, exponent, contract) = match self {
            Self::Odd => ("odd", 0x4000, ODD_CONTRACT),
            Self::Even => ("even", 0x3fff, EVEN_CONTRACT),
        };
        json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "kind": KIND,
                "band": name,
                "contract": contract,
                "native_comparison_target": {"arch": "x86_64", "os": "linux"},
                "input": {"sign_exponent": exponent, "word": "f80_significand"},
                "output_sign_exponent": 0x3fff,
                "mantissa_type": "u128",
                "radix_left_shift": {"if_odd": 5, "otherwise": 4},
                "initial_root_bit": 67,
                "initial_remainder": "radix_minus_root",
                "trials": {
                    "bit_from": 66, "bit_to": 0,
                    "take_unless_diff_bit": 69, "trial_offset_bit": 70, "remainder_low_bits": 69,
                    "order": ["twice_remainder", "twice_root_plus_trial_bit",
                              "offset_twice_remainder_minus_trial", "select_by_diff_bit",
                              "conditioned_root_or_trial_bit", "mask_selected_remainder"]
                },
                "rounding": {
                    "sticky_from_low_root_bit_when_zero_remainder": true,
                    "root_shift_before_sticky_or": 1,
                    "discarded_extra_bits": 3, "increment": "guard_and_sticky_or_truncated_odd",
                    "cast_to": "u64", "force_integer_bit": matches!(self, Self::Odd),
                }
            }
        })
    }

    fn grammar(self, emitted: bool) -> Block {
        let odd = matches!(self, Self::Odd);
        let significand: Expr = if emitted {
            parse_quote!(F80::significand(value))
        } else {
            parse_quote!(f80::significand(value))
        };
        let (mantissa_type, significand_type) = if emitted {
            (quote::quote!(u128), quote::quote!(u64))
        } else {
            (quote::quote!(U128), quote::quote!(U64))
        };
        let mut body: Block = parse_quote!({
            let odd = #odd;
            let m1 = #significand;
            let output_exponent = 0x3fffu16;
            let negative_trial = 0x200000000000000000u128;
            let trial_offset = 0x400000000000000000u128;
            let remainder_mask = 0x1fffffffffffffffffu128;
            let mantissa = m1 as #mantissa_type;
            let radix = if odd { mantissa << 5u32 } else { mantissa << 4u32 };
            let root0 = 0x80000000000000000u128;
            let rem0 = radix - root0;
        });
        for step in 1..=67 {
            let twice = format_ident!("twice{step}");
            let trial = format_ident!("trial{step}");
            let difference = format_ident!("diff{step}");
            let take = format_ident!("take{step}");
            let root = format_ident!("root{step}");
            let remainder = format_ident!("rem{step}");
            let previous = step - 1;
            let previous_root = format_ident!("root{previous}");
            let previous_remainder = format_ident!("rem{previous}");
            let bit = LitInt::new(&format!("0x{:x}u128", 1u128 << (67 - step)), twice.span());
            let round: Block = parse_quote!({
                let #twice = #previous_remainder << 1u32;
                let #trial = (#previous_root << 1u32) + #bit;
                let #difference = (#twice | trial_offset) - #trial;
                let #take = #difference & negative_trial == 0u128;
                let #root = if #take { #previous_root | #bit } else { #previous_root };
                let #remainder = (if #take { #difference } else { #twice }) & remainder_mask;
            });
            body.stmts.extend(round.stmts);
        }
        let result: Expr = if odd {
            parse_quote!((rounded as #significand_type) | 0x8000000000000000u64)
        } else {
            parse_quote!(rounded as #significand_type)
        };
        let packed: Expr = if emitted {
            parse_quote!(F80::from_canonical_words(output_exponent, #result))
        } else {
            parse_quote!(f80::from_words(output_exponent, #result))
        };
        let tail: Block = parse_quote!({
            let sticky = if rem67 == 0u128 {
                root67 & 1u128
            } else {
                1u128
            };
            let significand = (root67 >> 1u32) | sticky;
            let truncated = significand >> 3u32;
            let guard = significand & 4u128 != 0u128;
            let sticky_or_odd = significand & 3u128 != 0u128 || truncated & 1u128 != 0u128;
            let rounded = if guard && sticky_or_odd {
                truncated + 1u128
            } else {
                truncated
            };
        });
        body.stmts.extend(tail.stmts);
        body.stmts.push(Stmt::Expr(packed, None));
        body
    }

    fn compare(self, source: &Block, emitted: bool) -> Result<Value> {
        if source.to_token_stream().to_string()
            != self.grammar(emitted).to_token_stream().to_string()
        {
            return Err(invalid("changed complete archived F80 square-root body"));
        }
        Ok(self.body())
    }

    /// Validate the complete archived bit-word program including all 67 steps.
    pub fn project(self, source: &Block) -> Result<Value> {
        self.compare(source, false)
    }

    /// Validate the same operations under exact native word and F80 method spellings.
    pub fn project_emitted(self, source: &Block) -> Result<Value> {
        self.compare(source, true)
    }
}

pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let band = match ast["body"]["band"].as_str() {
        Some("odd") => Band::Odd,
        Some("even") => Band::Even,
        _ => return Err(invalid("unknown archived F80 square-root band")),
    };
    let expected = band.body();
    if *ast != expected {
        return Err(invalid("noncanonical archived F80 square-root comparison"));
    }
    Ok(expected)
}
