//! Comparison-only projection of one private, parameterless, word-local leaf.

use super::{ResolvedWord, Width, WordInputs, WordInteger};
use crate::canonical_ast::{ConversionMode, ScalarType};
use crate::{content_hash, function_signature_text, invalid, resolve_function_signature, Result};
use crate::{structure_layout::TargetAbiProfile, Manifest};
use serde::{Deserialize, Serialize};
use serde_json::json;
use syn::{Block, Expr, ExprCast, Lit, Pat, Stmt, Type, UnOp};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", content = "integer", rename_all = "snake_case")]
enum LeafType {
    Fixed(ScalarType),
    Word(WordInteger),
}

#[derive(Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Operand {
    Integer { value: String },
    Binding { id: u32 },
}

#[derive(Debug, Eq, PartialEq, Serialize)]
struct Cast {
    source: LeafType,
    target: LeafType,
    mode: ConversionMode,
    operand: Operand,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
struct WordLocalLeaf {
    local: u32,
    initializer: Cast,
    return_value: Cast,
}

#[derive(Debug, Eq, PartialEq)]
struct NamedLeaf {
    signature_hash: String,
    language_version: String,
    body: WordLocalLeaf,
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Interval {
    low: String,
    high: String,
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FitClaim {
    site: String,
    possible_values: Interval,
    destination_range: Interval,
}

/// A detached comparison receipt. Deserializing one grants no lowering or proof authority.
#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LeafReceipt {
    format_version: u32,
    function_signature_hash: String,
    language_version: String,
    projection_hash: String,
    word: WordInputs,
    claims: [FitClaim; 2],
}

struct CheckedLeaf {
    receipt: LeafReceipt,
    word: ResolvedWord,
}

fn scalar(word: WordInteger) -> (ScalarType, &'static str, &'static str, &'static str) {
    match word {
        WordInteger::IWord => (ScalarType::I64, "IWord", "I64", "i64"),
        WordInteger::UWord => (ScalarType::U64, "UWord", "U64", "u64"),
    }
}

fn type_name(ty: &Type) -> Option<&syn::Ident> {
    let Type::Path(ty) = ty else { return None };
    ty.path.get_ident().filter(|_| ty.qself.is_none())
}

fn cast(expression: &Expr) -> Result<&ExprCast> {
    match expression {
        Expr::Cast(cast) if cast.attrs.is_empty() => Ok(cast),
        _ => Err(invalid("word-local leaf requires explicit proof casts")),
    }
}

fn fixed_literal(expression: &Expr, suffix: &str) -> Result<i128> {
    let (negative, expression) = match expression {
        Expr::Unary(unary) if unary.attrs.is_empty() && matches!(unary.op, UnOp::Neg(_)) => {
            (true, unary.expr.as_ref())
        }
        value => (false, value),
    };
    let Expr::Lit(literal) = expression else {
        return Err(invalid("word-local initializer requires one fixed literal"));
    };
    let Lit::Int(integer) = &literal.lit else {
        return Err(invalid(
            "word-local initializer requires an integer literal",
        ));
    };
    if !literal.attrs.is_empty() || integer.suffix() != suffix || (negative && suffix == "u64") {
        return Err(invalid(
            "word-local initializer literal type differs from fixed signature",
        ));
    }
    let magnitude = integer
        .base10_parse::<i128>()
        .map_err(|error| invalid(format!("invalid word-local integer literal: {error}")))?;
    Ok(if negative { -magnitude } else { magnitude })
}

impl NamedLeaf {
    fn project(
        manifest: &Manifest,
        signature_hash: &str,
        signature: &str,
        source: &str,
    ) -> Result<Self> {
        if manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || manifest.language_component_registry_digest
                != crate::language_component_registry_digest()
        {
            return Err(invalid(
                "word-local leaf comparison requires the selected language identity",
            ));
        }
        let signature = resolve_function_signature(manifest, signature_hash, signature)?;
        let kind = match function_signature_text(&signature.typed)?.as_str() {
            "() -> I64" => WordInteger::IWord,
            "() -> U64" => WordInteger::UWord,
            _ => {
                return Err(invalid(
                    "word-local leaf requires its exact fixed synchronous signature",
                ))
            }
        };
        let (fixed, word_name, result_name, suffix) = scalar(kind);
        let block: Block = syn::parse_str(source)
            .map_err(|error| invalid(format!("invalid word-local body: {error}")))?;
        let [Stmt::Local(local), Stmt::Expr(Expr::Return(returned), Some(_))] =
            block.stmts.as_slice()
        else {
            return Err(invalid(
                "word-local leaf requires one binding and one return",
            ));
        };
        let Pat::Type(annotation) = &local.pat else {
            return Err(invalid(
                "word-local leaf requires the named word annotation",
            ));
        };
        let Pat::Ident(binding) = annotation.pat.as_ref() else {
            return Err(invalid("word-local leaf requires one immutable identifier"));
        };
        if type_name(&annotation.ty).is_none_or(|name| name != word_name)
            || binding.by_ref.is_some()
            || binding.mutability.is_some()
            || binding.subpat.is_some()
            || !local.attrs.is_empty()
            || !annotation.attrs.is_empty()
            || !binding.attrs.is_empty()
            || !returned.attrs.is_empty()
        {
            return Err(invalid(
                "word-local leaf requires one exact immutable word binding",
            ));
        }
        let initializer = local
            .init
            .as_ref()
            .filter(|init| init.diverge.is_none())
            .ok_or_else(|| invalid("word-local leaf requires one literal initializer"))?;
        let initializer = cast(&initializer.expr)?;
        let returned = cast(
            returned
                .expr
                .as_deref()
                .ok_or_else(|| invalid("missing word-local return value"))?,
        )?;
        if type_name(&initializer.ty).is_none_or(|name| name != word_name)
            || type_name(&returned.ty).is_none_or(|name| name != result_name)
            || !matches!(returned.expr.as_ref(), Expr::Path(path)
                if path.attrs.is_empty() && path.qself.is_none() && path.path.is_ident(&binding.ident))
        {
            return Err(invalid(
                "word-local cast directions or returned binding differ",
            ));
        }
        let value = fixed_literal(&initializer.expr, suffix)?;
        if !fixed.integer_contains(value) {
            return Err(invalid(
                "word-local literal exceeds its authored fixed type",
            ));
        }
        Ok(Self {
            signature_hash: signature_hash.to_owned(),
            language_version: manifest.language_version.clone(),
            body: WordLocalLeaf {
                local: 0,
                initializer: Cast {
                    source: LeafType::Fixed(fixed),
                    target: LeafType::Word(kind),
                    mode: ConversionMode::Proof,
                    operand: Operand::Integer {
                        value: value.to_string(),
                    },
                },
                return_value: Cast {
                    source: LeafType::Word(kind),
                    target: LeafType::Fixed(fixed),
                    mode: ConversionMode::Proof,
                    operand: Operand::Binding { id: 0 },
                },
            },
        })
    }

    /// Resolve and discharge the two finite fit checks for this comparison only.
    fn check(&self, abi: &TargetAbiProfile) -> Result<CheckedLeaf> {
        let WordLocalLeaf {
            local,
            initializer:
                Cast {
                    source: LeafType::Fixed(fixed),
                    target: LeafType::Word(integer),
                    mode: ConversionMode::Proof,
                    operand: Operand::Integer { value },
                },
            return_value:
                Cast {
                    source: LeafType::Word(return_word),
                    target: LeafType::Fixed(result),
                    mode: ConversionMode::Proof,
                    operand: Operand::Binding { id },
                },
        } = &self.body
        else {
            return Err(invalid("word-local IR must retain both exact proof casts"));
        };
        if (*fixed, *integer, *local) != (*result, *return_word, *id)
            || *fixed != scalar(*integer).0
            || *local != 0
        {
            return Err(invalid(
                "word-local IR has inconsistent cast types or binding",
            ));
        }
        let (fixed, integer) = (*fixed, *integer);
        let value = value
            .parse::<i128>()
            .map_err(|_| invalid("invalid typed word-local literal"))?;
        let word = integer.resolve(abi)?;
        let fixed_bounds = match fixed {
            ScalarType::I64 => (i128::from(i64::MIN), i128::from(i64::MAX)),
            ScalarType::U64 => (0, i128::from(u64::MAX)),
            _ => unreachable!("closed result types"),
        };
        let word_bounds = word.limits();
        let fixed_word = match (integer, word.width) {
            (WordInteger::IWord, Width::Bits32) => ScalarType::I32,
            (WordInteger::IWord, Width::Bits64) => ScalarType::I64,
            (WordInteger::UWord, Width::Bits32) => ScalarType::U32,
            (WordInteger::UWord, Width::Bits64) => ScalarType::U64,
        };
        if !fixed.integer_contains(value)
            || !fixed_word.integer_contains(value)
            || !fixed.integer_contains(word_bounds.0)
            || !fixed.integer_contains(word_bounds.1)
        {
            return Err(invalid(
                "word-local proof cast is outside the selected integer range",
            ));
        }
        let interval = |(low, high): (i128, i128)| Interval {
            low: low.to_string(),
            high: high.to_string(),
        };
        let projection_hash = content_hash(
            "llmlang-word-local-leaf-comparison/v1",
            &json!({"body":self.body}),
        )?;
        let receipt = LeafReceipt {
            format_version: 1,
            function_signature_hash: self.signature_hash.clone(),
            language_version: self.language_version.clone(),
            projection_hash,
            word: word.inputs.clone(),
            claims: [
                FitClaim {
                    site: "/initializer".into(),
                    possible_values: interval((value, value)),
                    destination_range: interval(word_bounds),
                },
                FitClaim {
                    site: "/return_value".into(),
                    possible_values: interval(word_bounds),
                    destination_range: interval(fixed_bounds),
                },
            ],
        };
        Ok(CheckedLeaf { receipt, word })
    }

    /// Compare retained inputs and claims with a fresh derivation.
    fn replay(&self, abi: &TargetAbiProfile, receipt: &LeafReceipt) -> Result<CheckedLeaf> {
        let checked = self.check(abi)?;
        if checked.receipt != *receipt {
            return Err(invalid(
                "word-local receipt differs from current typed source or ABI",
            ));
        }
        Ok(checked)
    }

    /// Recreate canonical named source without applying ABI specialization to its identity.
    fn named_text(&self) -> String {
        let LeafType::Word(integer) = self.body.initializer.target else {
            unreachable!("checked word initializer")
        };
        let (_, word, fixed, suffix) = scalar(integer);
        let Operand::Integer { value } = &self.body.initializer.operand else {
            unreachable!("checked word literal")
        };
        format!("{{ let b0: {word} = {value}{suffix} as {word}; return b0 as {fixed}; }}")
    }

    /// Emit Rust only after rechecking the exact comparison receipt.
    fn lower(&self, abi: &TargetAbiProfile, receipt: &LeafReceipt) -> Result<String> {
        let checked = self.replay(abi, receipt)?;
        let (_, _, _, fixed) = scalar(checked.receipt.word.integer);
        let word = checked.word.rust_type();
        let Operand::Integer { value } = &self.body.initializer.operand else {
            unreachable!("checked word literal")
        };
        Ok(format!("fn word_leaf() -> {fixed} {{ let b0: {word} = {value}{fixed} as {word}; b0 as {fixed} }}"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::LINUX_I686_SYSV;
    use super::*;
    use crate::{parse_function_signature, Package, LINUX_X86_64_C_ABI};

    fn project(signature: &str, source: &str) -> Result<NamedLeaf> {
        let manifest = Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let parsed = parse_function_signature(&manifest, signature)?;
        let mut package = Package::empty(manifest).as_unified_profile()?;
        let hash = package.stage_function_signature(&parsed.typed)?;
        NamedLeaf::project(&package.manifest, &hash, signature, source)
    }

    fn abi(bits: u32) -> TargetAbiProfile {
        let name = match bits {
            32 => LINUX_I686_SYSV,
            64 => LINUX_X86_64_C_ABI,
            _ => unreachable!("test ABI"),
        };
        TargetAbiProfile {
            abi: name.into(),
            version: 1,
        }
    }

    fn source(signed: bool, value: &str) -> (&'static str, String) {
        if signed {
            (
                "() -> I64",
                format!("{{ let word: IWord = {value}i64 as IWord; return word as I64; }}"),
            )
        } else {
            (
                "() -> U64",
                format!("{{ let word: UWord = {value}u64 as UWord; return word as U64; }}"),
            )
        }
    }

    use crate::target_word::WordReceipt;

    fn ordinary(n: u64) -> serde_json::Value {
        let ir = json!([
            [
                "let",
                "word",
                ["integer_conversion", "uword", "proof", 1, 1, ["u64", n]]
            ],
            [
                "return",
                ["integer_conversion", "u64", "proof", 1, 1, ["var", "word"]]
            ]
        ]);
        let body = crate::canonical_ast::project_scalar_ir(&[], ScalarType::U64, &ir).unwrap();
        let ast = json!({"encoding_version":1,"body":body});
        let signature = crate::FunctionSignature {
            typed: json!({"parameters":[],"result":"U64"}),
        };
        crate::named_function_text::NamedFunctionText::from_ordinary_scalar(&ir, &signature, &ast)
            .unwrap()
            .expect("canonical word text must replay");
        ast
    }

    #[test]
    fn named_projection_is_independent_of_target() {
        let ast = ordinary(u32::MAX.into());
        let id = "a".repeat(64);
        let x = WordReceipt::derive(&id, &ast, &abi(32)).unwrap();
        let y = WordReceipt::derive(&id, &ast, &abi(64)).unwrap();
        assert_eq!(json!(x)["body_hash"], json!(y)["body_hash"]);
        assert_eq!(ast["body"]["statements"][0]["ty"], "uword");
        assert_eq!(x.rust_type(false).unwrap(), "u32");
        assert_eq!(y.rust_type(false).unwrap(), "u64");
        let (signature, source) = source(false, "4294967295");
        let named = project(signature, &source).unwrap();
        assert_eq!(named, project(signature, &named.named_text()).unwrap());
        let body = json!(named.body);
        assert_eq!(body["initializer"]["source"]["integer"], "u64");
        assert_eq!(body["initializer"]["target"]["integer"], "UWord");
        assert_eq!(
            body["return_value"]["source"],
            body["initializer"]["target"]
        );
        assert_eq!(
            body["return_value"]["target"],
            body["initializer"]["source"]
        );
        assert_eq!(body["return_value"]["operand"]["id"], 0);
        assert_eq!(body["initializer"]["mode"], "proof");
        assert_eq!(body["return_value"]["mode"], "proof");
        let left = named.check(&abi(32)).unwrap();
        let right = named.check(&abi(64)).unwrap();
        assert_eq!(
            left.receipt.function_signature_hash,
            right.receipt.function_signature_hash
        );
        assert_eq!(left.receipt.projection_hash, right.receipt.projection_hash);
        assert_ne!(left.receipt, right.receipt);
        assert_eq!(left.receipt.claims[0].destination_range.high, "4294967295");
        assert_eq!(
            right.receipt.claims[0].destination_range.high,
            "18446744073709551615"
        );
    }

    #[test]
    fn refusal_covers_implicit_escape_and_noncanonical_roles() {
        let ast = ordinary(u64::MAX);
        let id = "a".repeat(64);
        assert!(WordReceipt::derive(&id, &ast, &abi(32)).is_err());
        assert!(WordReceipt::derive(&id, &ast, &abi(64)).is_ok());
        for target in ["uword", "iword", "usize"] {
            let ir = json!([[
                "return",
                ["integer_conversion", target, "proof", 1, 1, ["u64", 42]]
            ]]);
            assert!(crate::canonical_ast::project_scalar_ir(&[], ScalarType::U64, &ir).is_err());
        }
        let (signature, valid) = source(false, "4294967295");
        for input in [
            valid.replace(" as UWord", ""),
            valid.replace(" as U64", ""),
            valid.replace(": UWord", ""),
            valid.replace(" as UWord", " as IWord"),
            valid.replace("let word", "let mut word"),
            valid.replace("return word", "return other"),
            valid.replace("return word", "return identity(word)"),
            valid.replace("4294967295u64", "4294967295"),
            valid.replace("4294967295u64", "-1u64"),
            valid.replace("4294967295u64", "18446744073709551616u64"),
            valid.replace("4294967295u64", "narrow_uword(4294967295u64, runtime)"),
            valid.replace("UWord", "USize"),
            valid.replace("UWord", "helper::UWord"),
        ] {
            assert!(project(signature, &input).is_err(), "accepted {input}");
        }
        for wrong in ["() -> UWord", "() -> USize", "() -> I64", "(a: U64) -> U64"] {
            assert!(project(wrong, &valid).is_err());
        }
    }

    #[test]
    fn replay_rejects_stale_target_subject_and_proof_inputs() {
        let ast = ordinary(42);
        let id = "a".repeat(64);
        let receipt = WordReceipt::derive(&id, &ast, &abi(64)).unwrap();
        receipt.replay(&id, &ast, &abi(64)).unwrap();
        assert!(receipt.replay(&id, &ast, &abi(32)).is_err());
        assert!(receipt.replay(&id, &ordinary(43), &abi(64)).is_err());
        assert!(receipt.replay(&"b".repeat(64), &ast, &abi(64)).is_err());
        let mut changed = json!(receipt);
        changed["obligations"][0]["possible"][1] = json!("43");
        let changed: WordReceipt = serde_json::from_value(changed).unwrap();
        assert!(changed.replay(&id, &ast, &abi(64)).is_err());
        let (signature, input) = source(false, "42");
        let named = project(signature, &input).unwrap();
        let selected = abi(64);
        let checked = named.check(&selected).unwrap();
        let serialized = json!(checked.receipt);
        let stored = serde_json::from_value(serialized.clone()).unwrap();
        assert_eq!(
            checked.receipt,
            named.replay(&selected, &stored).unwrap().receipt
        );
        assert!(named.lower(&abi(32), &stored).is_err());
        let mut changed = selected.clone();
        changed.version = 2;
        assert!(named.lower(&changed, &stored).is_err());
        let changed = project(signature, &input.replace("42u64", "41u64")).unwrap();
        assert!(changed.lower(&selected, &stored).is_err());
        let wrong_word = project("() -> I64", &source(true, "42").1).unwrap();
        assert!(wrong_word.lower(&selected, &stored).is_err());
        for (path, value) in [
            ("/word/word_bits", json!(32)),
            ("/word/size_bytes", json!(4)),
            ("/word/target_abi_profile/abi", json!(LINUX_I686_SYSV)),
            ("/format_version", json!(2)),
            ("/projection_hash", json!("0".repeat(64))),
            ("/language_version", json!("future")),
            ("/function_signature_hash", json!("1".repeat(64))),
            ("/claims/0/possible_values/high", json!("43")),
            ("/claims/1/site", json!("/unknown")),
        ] {
            let mut modified = serialized.clone();
            *modified.pointer_mut(path).unwrap() = value;
            let modified = serde_json::from_value(modified).unwrap();
            assert!(
                named.lower(&selected, &modified).is_err(),
                "accepted changed {path}"
            );
        }
        let mut changed_ir = project(signature, &input).unwrap();
        changed_ir.body.return_value.mode = ConversionMode::Disable;
        assert!(changed_ir.check(&selected).is_err());
        changed_ir.body.return_value.mode = ConversionMode::Proof;
        changed_ir.body.return_value.operand = Operand::Binding { id: 1 };
        assert!(changed_ir.check(&selected).is_err());

        let mut missing = serialized;
        missing["word"].as_object_mut().unwrap().remove("word_bits");
        assert!(serde_json::from_value::<LeafReceipt>(missing).is_err());
    }

    #[test]
    fn emit_checked_endpoint_cases() {
        for (signed, value, fits32) in [
            (false, "0", true),
            (false, "4294967295", true),
            (false, "4294967296", false),
            (false, "18446744073709551615", false),
            (true, "0", true),
            (true, "-2147483648", true),
            (true, "2147483647", true),
            (true, "-2147483649", false),
            (true, "2147483648", false),
            (true, "-9223372036854775808", false),
            (true, "9223372036854775807", false),
        ] {
            let (signature, input) = source(signed, value);
            let named = project(signature, &input).unwrap();
            for bits in [32, 64] {
                let abi = abi(bits);
                let resolved = named.check(&abi);
                if bits == 32 && !fits32 {
                    assert!(resolved.is_err());
                    continue;
                }
                let receipt = resolved.unwrap().receipt;
                let rust = named.lower(&abi, &receipt).unwrap();
                println!(
                    "WORD_LEAF {}",
                    json!({"input":input,"signature":signature,"receipt":receipt,"rust":rust})
                );
            }
        }
    }
}
