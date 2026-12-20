//! Compare the complete archived CRC-32C error-detection update.

use super::{
    framing_projection::emitted, native, native_projection::lower_leaves,
    stdlib_projection::module, validation, Package, Result,
};
use llmlang_spg::canonical_ast::{
    AuthoredExpression as A, AuthoredPlace, AuthoredStatement as T, BodyType, CheckedArithmetic,
    Comparison, Expression as E, LoopDirection, LoopMeasure, Place, ScalarBody, ScalarType::U32,
    Statement as S, BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
};
use quote::{quote, ToTokens};
use std::collections::BTreeMap;
use syn::{parse_quote, BinOp, Block, Expr, Lit, Pat, RangeLimits, Stmt};

pub(super) const ID: &str = "de43a1f1b6b0211719626acf5510717bfe237640ff2802fdba03d7554099c66c";
const NAME: &str = "libm.simd_crc32c_u32";
const SIGNATURE: &str = "6a0153751d6b3540b53e2b9d8fbb5ec68f71d77b97f33a7372a5cf4ecc324cbd";
const INTERFACE: &str = "22cd80740f8ea6b1ff05f3eaad0228a3b40e63c803bf73d0f25a24d3be5d3757";
const VERSION: &str = "d45369784d9aaeda503839f90687f7eb10ccafe2440cbf45cbbc9117cedbc516";
const TEMPLATE: &str = "crc32 {dst:e}, {src:e}";
const POLYNOMIAL: u32 = 0x82f6_3b78;

fn lower(package: &Package) -> Result<native::Output> {
    if package.tables["interfaces"][INTERFACE]["name"] != NAME
        || package.tables["functions"][ID]["function_signature_hash"] != SIGNATURE
    {
        return Err(validation("changed archived CRC-32C function identity"));
    }
    let (exports, output) = lower_leaves(
        "libm",
        package,
        native::LINUX_X86_64,
        [NAME],
        |name, signature, catalog| {
            let pin = &catalog[name].pin;
            if pin.interface_hash == INTERFACE
                && pin.version_hash == VERSION
                && pin.required_contract_hash == EMPTY
                && llmlang_spg::function_signature_text(signature).map_err(validation)?
                    == "(accumulator: U32, word: U32) -> U32"
            {
                Ok(())
            } else {
                Err(validation("changed archived CRC-32C export"))
            }
        },
    )?;
    if exports[NAME] != ID {
        return Err(validation("changed archived CRC-32C target binding"));
    }
    Ok(output)
}

/// The historical path checks the complete emitted dispatcher and runtime,
/// then constructs the typed reference tree without the source projector.
fn historical(file: &syn::File) -> Result<ScalarBody> {
    let runtime = module(&file.items, "llmlang_simd")?;
    let reference = syn::parse_file(include_str!("native_simd.rs")).map_err(validation)?;
    let expected_runtime = module(&reference.items, "llmlang_simd")?;
    if quote!(#(#runtime)*).to_string() != quote!(#(#expected_runtime)*).to_string() {
        return Err(validation("changed archived CRC-32C feature runtime"));
    }
    let symbol = native::source_symbol(ID);
    let function = emitted(file, symbol.clone())?;
    let expected: syn::ItemFn = parse_quote! {
        #[inline]
        pub fn #symbol(accumulator: u32, word: u32) -> u32 {
            if llmlang_simd::cpu_supports(llmlang_simd::SSE42) {
                {
                    let (mut dst, src): (u32, u32) = (accumulator, word);
                    unsafe {
                        core::arch::asm!(
                            "crc32 {dst:e}, {src:e}",
                            dst = inout(reg) dst,
                            src = in(reg) src,
                            options(pure, nomem, nostack, preserves_flags),
                        );
                    }
                    dst
                }
            } else {
                let mut crc = accumulator ^ word;
                for _ in 0u32..32u32 {
                    crc = (crc >> 1u32) ^ (if crc & 1u32 != 0u32 { 0x82f6_3b78u32 } else { 0u32 });
                }
                crc
            }
        }
    };
    if function.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed emitted CRC-32C body: {}",
            function.to_token_stream()
        )));
    }

    let ty = BodyType::Scalar(U32);
    let number = |n: u32| E::Integer {
        ty: U32,
        value: n.to_string(),
    };
    let binding = |id| Box::new(E::Binding { id });
    let temporary = 1 << 31;
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![ty.clone(); 2],
        result: ty.clone(),
        statements: vec![S::If {
            condition: E::CpuSupports {
                feature: "sse4.2".into(),
            },
            then_branch: vec![S::Return {
                value: E::AsmRegU32 {
                    template: TEMPLATE.into(),
                    dst: binding(0),
                    src: binding(1),
                },
            }],
            else_branch: vec![
                S::Let {
                    id: 2,
                    ty: ty.clone(),
                    initializer: E::BitwiseXor {
                        left: binding(0),
                        right: binding(1),
                    },
                },
                S::Let {
                    id: 3,
                    ty: ty.clone(),
                    initializer: number(0),
                },
                S::While {
                    condition: E::Compare {
                        operator: Comparison::Less,
                        left: binding(3),
                        right: Box::new(number(32)),
                    },
                    measure: LoopMeasure {
                        counter: 3,
                        bound: number(32),
                        direction: LoopDirection::IncrementToBound,
                    },
                    body: vec![
                        S::If {
                            condition: E::Compare {
                                operator: Comparison::NotEqual,
                                left: Box::new(E::BitwiseAnd {
                                    left: binding(2),
                                    right: Box::new(number(1)),
                                }),
                                right: Box::new(number(0)),
                            },
                            then_branch: vec![S::TempLet {
                                id: temporary,
                                ty: ty.clone(),
                                initializer: number(POLYNOMIAL),
                            }],
                            else_branch: vec![S::TempLet {
                                id: temporary,
                                ty,
                                initializer: number(0),
                            }],
                        },
                        S::Assign {
                            place: Place::Local { id: 2 },
                            value: E::BitwiseXor {
                                left: Box::new(E::WordShift {
                                    left_shift: false,
                                    operand: binding(2),
                                    count: 1,
                                }),
                                right: binding(temporary),
                            },
                        },
                        S::Assign {
                            place: Place::Local { id: 3 },
                            value: E::CheckedArithmetic {
                                operator: CheckedArithmetic::Add,
                                left: binding(3),
                                right: Box::new(number(1)),
                            },
                        },
                    ],
                },
                S::Return { value: *binding(2) },
            ],
        }],
    })
}

fn tail(block: &Block) -> Result<&Expr> {
    match block.stmts.as_slice() {
        [Stmt::Expr(value, None)] => Ok(value),
        _ => Err(validation("missing CRC-32C expression tail")),
    }
}

fn literal_u32(expression: &Expr) -> Result<u32> {
    match expression {
        Expr::Lit(literal) if literal.attrs.is_empty() => match &literal.lit {
            Lit::Int(value) if value.suffix() == "u32" => value.base10_parse().map_err(validation),
            _ => Err(validation("expected a U32 CRC-32C literal")),
        },
        _ => Err(validation("expected a U32 CRC-32C literal")),
    }
}

fn candidate_expr(expression: &Expr) -> Result<A> {
    let unsupported = || validation("unsupported archived CRC-32C expression");
    let box_expr = |value: &Expr| candidate_expr(value).map(Box::new);
    let string = |value: &Expr| match value {
        Expr::Lit(literal) if literal.attrs.is_empty() => match &literal.lit {
            Lit::Str(value) => Ok(value.value()),
            _ => Err(unsupported()),
        },
        _ => Err(unsupported()),
    };
    Ok(match expression {
        Expr::Paren(group) if group.attrs.is_empty() => candidate_expr(&group.expr)?,
        Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() => {
            let name = path.path.get_ident().ok_or_else(unsupported)?.to_string();
            if !matches!(name.as_str(), "accumulator" | "word" | "crc") {
                return Err(unsupported());
            }
            A::Name(name)
        }
        Expr::Lit(_) => A::Integer {
            ty: U32,
            value: literal_u32(expression)?.to_string(),
        },
        Expr::Binary(binary) if binary.attrs.is_empty() => {
            let left = box_expr(&binary.left)?;
            match binary.op {
                BinOp::BitXor(_) => A::BitwiseXor {
                    left,
                    right: box_expr(&binary.right)?,
                },
                BinOp::BitAnd(_) => A::BitwiseAnd {
                    left,
                    right: box_expr(&binary.right)?,
                },
                BinOp::Ne(_) => A::Compare {
                    operator: Comparison::NotEqual,
                    left,
                    right: box_expr(&binary.right)?,
                },
                BinOp::Shr(_) => A::WordShift {
                    left_shift: false,
                    operand: left,
                    count: literal_u32(&binary.right)?,
                },
                _ => return Err(unsupported()),
            }
        }
        Expr::If(choice) if choice.attrs.is_empty() => {
            let Some((_, otherwise)) = &choice.else_branch else {
                return Err(unsupported());
            };
            let Expr::Block(otherwise) = otherwise.as_ref() else {
                return Err(unsupported());
            };
            if !otherwise.attrs.is_empty() || otherwise.label.is_some() {
                return Err(unsupported());
            }
            A::ValueIf {
                ty: BodyType::Scalar(U32),
                condition: box_expr(&choice.cond)?,
                then_statements: vec![],
                then_value: box_expr(tail(&choice.then_branch)?)?,
                else_statements: vec![],
                else_value: box_expr(tail(&otherwise.block)?)?,
            }
        }
        Expr::Call(call) if call.attrs.is_empty() => {
            let name = call.func.to_token_stream().to_string();
            let args: Vec<_> = call.args.iter().collect();
            match (name.as_str(), args.as_slice()) {
                ("cpu_supports", [feature]) => A::CpuSupports {
                    feature: string(feature)?,
                },
                ("asm_reg_u32", [template, dst, src]) => A::AsmRegU32 {
                    template: string(template)?,
                    dst: box_expr(dst)?,
                    src: box_expr(src)?,
                },
                _ => return Err(unsupported()),
            }
        }
        _ => return Err(unsupported()),
    })
}

/// Project the source's half-open fixed U32 range as an equivalent counted
/// while. The wildcard counter is fresh and never read by the source.
fn candidate(source: &str) -> Result<ScalarBody> {
    let bad = || validation("changed archived CRC-32C source structure");
    let syntax: Block = syn::parse_str(source).map_err(validation)?;
    let Expr::If(dispatch) = tail(&syntax)? else {
        return Err(bad());
    };
    let Some((_, otherwise)) = &dispatch.else_branch else {
        return Err(bad());
    };
    let Expr::Block(otherwise) = otherwise.as_ref() else {
        return Err(bad());
    };
    let [Stmt::Local(crc), Stmt::Expr(Expr::ForLoop(iteration), None), Stmt::Expr(result, None)] =
        otherwise.block.stmts.as_slice()
    else {
        return Err(bad());
    };
    let Expr::Range(range) = iteration.expr.as_ref() else {
        return Err(bad());
    };
    let [Stmt::Expr(Expr::Assign(update), Some(_))] = iteration.body.stmts.as_slice() else {
        return Err(bad());
    };
    let initial = crc.init.as_ref().ok_or_else(bad)?;
    if !dispatch.attrs.is_empty()
        || !otherwise.attrs.is_empty()
        || otherwise.label.is_some()
        || !crc.attrs.is_empty()
        || crc.pat.to_token_stream().to_string() != "mut crc"
        || initial.diverge.is_some()
        || !iteration.attrs.is_empty()
        || iteration.label.is_some()
        || !matches!(iteration.pat.as_ref(),Pat::Wild(pattern) if pattern.attrs.is_empty())
        || !range.attrs.is_empty()
        || !matches!(range.limits, RangeLimits::HalfOpen(_))
        || !update.attrs.is_empty()
        || update.left.to_token_stream().to_string() != "crc"
    {
        return Err(bad());
    }
    let start = literal_u32(range.start.as_deref().ok_or_else(bad)?)?;
    let end = literal_u32(range.end.as_deref().ok_or_else(bad)?)?;
    if (start, end) != (0, 32) {
        return Err(bad());
    }
    let ty = BodyType::Scalar(U32);
    let counter = || A::Name("archive_iteration".into());
    let number = |n: u32| A::Integer {
        ty: U32,
        value: n.to_string(),
    };
    let statements = [T::If {
        condition: candidate_expr(&dispatch.cond)?,
        then_branch: vec![T::Return(candidate_expr(tail(&dispatch.then_branch)?)?)],
        else_branch: vec![
            T::Let {
                name: "crc".into(),
                ty: ty.clone(),
                initializer: candidate_expr(&initial.expr)?,
            },
            T::Let {
                name: "archive_iteration".into(),
                ty: ty.clone(),
                initializer: number(start),
            },
            T::While {
                condition: A::Compare {
                    operator: Comparison::Less,
                    left: Box::new(counter()),
                    right: Box::new(number(end)),
                },
                body: vec![
                    T::Assign {
                        place: AuthoredPlace::Local("crc".into()),
                        compound: None,
                        value: candidate_expr(&update.right)?,
                    },
                    T::Assign {
                        place: AuthoredPlace::Local("archive_iteration".into()),
                        compound: Some(CheckedArithmetic::Add),
                        value: number(1),
                    },
                ],
            },
            T::Return(candidate_expr(result)?),
        ],
    }];
    ScalarBody::normalize(
        &[
            ("accumulator".into(), ty.clone()),
            ("word".into(), ty.clone()),
        ],
        ty,
        &statements,
    )
    .map_err(validation)
}

/// Return the exact typed BodyHash pair without changing float proof admission.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let output = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let old = historical(&file)?;
    let source = package.tables["functions"][ID]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived CRC-32C source"))?;
    let new = candidate(source)?;
    let identity = new.body_hash().map_err(validation)?;
    for (original, changed) in [
        ("0u32..32u32", "0u32..31u32"),
        ("0x82f6_3b78u32", "0xedb8_8320u32"),
        ("crc >> 1u32", "crc >> 2u32"),
        ("accumulator, word", "word, accumulator"),
        ("\"sse4.2\"", "\"sse4.1\""),
    ] {
        let edit = source.replacen(original, changed, 1);
        if edit == source
            || candidate(&edit)
                .is_ok_and(|body| body.body_hash().is_ok_and(|hash| hash == identity))
        {
            return Err(validation(format!(
                "ignored archived CRC-32C source mutation {original}"
            )));
        }
    }
    if old != new {
        return Err(validation(
            "archived CRC-32C native and source bodies differ",
        ));
    }
    Ok(BTreeMap::from([(
        ID.into(),
        (old.body_hash().map_err(validation)?, identity),
    )]))
}

/// Observe the original SSE4.2 selection and the exact emitted fallback at O0 and O3.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_crc32c_matches_independent_bytewise_error_detection() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use std::{fs, path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join("libm"))?
        .0
        .package();
    let output = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    historical(&file)?;
    let symbol = native::source_symbol(ID);
    let provider = emitted(&file, symbol.clone())?;
    let mut baseline = file
        .items
        .iter()
        .find_map(|item| match item {
            syn::Item::Mod(module) if module.ident == "llmlang_simd" => Some(module.clone()),
            _ => None,
        })
        .ok_or_else(|| validation("missing CRC-32C feature module"))?;
    let (_, items) = baseline
        .content
        .as_mut()
        .ok_or_else(|| validation("missing inline feature module"))?;
    let query = items
        .iter_mut()
        .find_map(|item| match item {
            syn::Item::Fn(function) if function.sig.ident == "cpu_supports" => Some(function),
            _ => None,
        })
        .ok_or_else(|| validation("missing exact CPU feature query"))?;
    query.block = Box::new(parse_quote!({
        assert_eq!(feature, SSE42);
        false
    }));

    let checks = quote! {
        fn reference(accumulator: u32, word: u32) -> u32 {
            // Forward polynomial long division, one little-endian byte fed
            // at a time. Reflect only at the interface and at each input byte.
            let mut remainder = accumulator.reverse_bits();
            for byte in word.to_le_bytes() {
                remainder ^= u32::from(byte.reverse_bits()) << 24;
                for _ in 0..8 {
                    let high = remainder & 0x80000000 != 0;
                    remainder <<= 1;
                    if high { remainder ^= 0x1edc6f41; }
                }
            }
            remainder.reverse_bits()
        }
        fn compare(accumulator: u32, word: u32) {
            let input = (std::hint::black_box(accumulator), std::hint::black_box(word));
            assert_eq!(#symbol(input.0,input.1),reference(accumulator,word),
                "CRC-32C update on {accumulator:08x} and {word:08x}");
        }
        fn main() {
            let baseline = std::env::args().nth(1).as_deref() == Some("forced-baseline");
            assert_eq!(llmlang_simd::cpu_supports(llmlang_simd::SSE42),
                !baseline && std::is_x86_feature_detected!("sse4.2"));
            compare(0,0);
            for bit in 0..32 {
                compare(1 << bit,0);
                compare(0,1 << bit);
            }
            for accumulator in [0,1,u32::MAX,0x12345678,0x80000000] {
                for word in [0,1,0x01020304,0x80402010,0xff00ff00,u32::MAX] {
                    compare(accumulator,word);
                }
            }
            let mut value = 0x895721bd_u32;
            for _ in 0..4096 {
                value = value.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                compare(value,value.rotate_left(11) ^ 0xd2836590);
            }
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("crc32c.rs");
    let artifact = directory.path().join("crc32c");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let forced = quote!(#baseline #provider #checks).to_string();
    let natural = format!("{}\n{checks}", output.source);
    for (mode, rust) in [("natural", natural), ("forced-baseline", forced)] {
        fs::write(&source, rust)?;
        for level in ["opt-level=0", "opt-level=3"] {
            let compiled = Command::new(&rustc)
                .args(["--edition=2021", "-C", "overflow-checks=yes", "-C", level])
                .arg(&source)
                .arg("-o")
                .arg(&artifact)
                .output()?;
            assert!(
                compiled.status.success(),
                "{}",
                String::from_utf8_lossy(&compiled.stderr)
            );
            let observed = Command::new(&artifact).arg(mode).output()?;
            assert!(
                observed.status.success(),
                "{}",
                String::from_utf8_lossy(&observed.stderr)
            );
        }
    }
    Ok(())
}
