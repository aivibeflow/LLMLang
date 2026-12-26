//! Compare the complete archived SSE4a bit-field extraction and scalar fallback.

use super::{
    framing_projection::emitted, native, native_projection::lower_leaves,
    stdlib_projection::module, validation, Package, Result,
};
use llmlang_spg::canonical_ast::{
    AuthoredExpression as A, AuthoredStatement as T, BodyType, CheckedArithmetic, Comparison,
    Expression as E, ScalarBody,
    ScalarType::{self, U64, U8},
    Statement as S, WordType, BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
};
use quote::{quote, ToTokens};
use std::collections::BTreeMap;
use syn::{parse_quote, BinOp, Block, Expr, Lit, Pat, Stmt, UnOp};

pub(super) const ID: &str = "801bbd091feebc45334395b103ae1c79b90f38fd26fecec55236b823beb5de74";
const NAME: &str = "libm.simd_extrq_u64";
const SIGNATURE: &str = "f93166bf603bea0cab95e9f2acaee3761e9ce7e35ee872c7c90244a8137fcea0";
const INTERFACE: &str = "61e478c38d9b1f29e81b8372e79c98df9689b7a80f0f696e34ce6cde8935e85f";
const VERSION: &str = "d45369784d9aaeda503839f90687f7eb10ccafe2440cbf45cbbc9117cedbc516";
const TEMPLATE: &str = "extrq {dst}, {src}";

fn lower(package: &Package) -> Result<native::Output> {
    if package.tables["interfaces"][INTERFACE]["name"] != NAME
        || package.tables["functions"][ID]["function_signature_hash"] != SIGNATURE
    {
        return Err(validation("changed archived EXTRQ function identity"));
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
                    == "(word: U64, index: U8, length: U8) -> U64"
            {
                Ok(())
            } else {
                Err(validation("changed archived EXTRQ export"))
            }
        },
    )?;
    if exports[NAME] != ID {
        return Err(validation("changed archived EXTRQ target binding"));
    }
    Ok(output)
}

fn historical(file: &syn::File) -> Result<ScalarBody> {
    let runtime = module(&file.items, "llmlang_simd")?;
    let reference = syn::parse_file(include_str!("native_simd.rs")).map_err(validation)?;
    let expected_runtime = module(&reference.items, "llmlang_simd")?;
    if quote!(#(#runtime)*).to_string() != quote!(#(#expected_runtime)*).to_string() {
        return Err(validation("changed archived EXTRQ feature runtime"));
    }
    let symbol = native::source_symbol(ID);
    let function = emitted(file, symbol.clone())?;
    let expected: syn::ItemFn = parse_quote! {
        #[inline]
        pub fn #symbol(word: u64, index: u8, length: u8) -> u64 {
            let start = index & 63u8;
            let requested = length & 63u8;
            let requested = if requested == 0u8 { 64u8 } else { requested };
            let available = 64u8 - start;
            let width = if requested < available { requested } else { available };
            let control = ((start as u64) << 8u8) | ((width & 63u8) as u64);
            if llmlang_simd::cpu_supports(llmlang_simd::SSE4A) {
                {
                    let (left, right): (u64, u64) = (word, control);
                    unsafe {
                        let mut dst: core::arch::x86_64::__m128i = core::mem::transmute([left, 0u64]);
                        let src: core::arch::x86_64::__m128i = core::mem::transmute([right, 0u64]);
                        core::arch::asm!(
                            "extrq {dst}, {src}",
                            dst = inout(xmm_reg) dst,
                            src = in(xmm_reg) src,
                            options(nomem, nostack, preserves_flags),
                        );
                        let words: [u64; 2] = core::mem::transmute(dst);
                        words[0]
                    }
                }
            } else {
                (word >> start) & (!0u64 >> (64u8 - width))
            }
        }
    };
    if function.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed emitted EXTRQ body: {}",
            function.to_token_stream()
        )));
    }

    let b = |id| Box::new(E::Binding { id });
    let byte = |value: u8| {
        Box::new(E::Integer {
            ty: U8,
            value: value.to_string(),
        })
    };
    let mask = |id| E::BitwiseAnd {
        left: b(id),
        right: byte(63),
    };
    let widen = |operand| {
        Box::new(E::WordCast {
            source: WordType::U8,
            target: WordType::U64,
            operand,
        })
    };
    let sub = |id| E::CheckedArithmetic {
        operator: CheckedArithmetic::Subtract,
        left: byte(64),
        right: b(id),
    };
    let temp = |id, initializer: Box<E>| S::TempLet {
        id,
        ty: BodyType::Scalar(U8),
        initializer: *initializer,
    };
    let local = |id, ty, initializer| S::Let {
        id,
        ty: BodyType::Scalar(ty),
        initializer,
    };
    let join = 1 << 31;
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![
            BodyType::Scalar(U64),
            BodyType::Scalar(U8),
            BodyType::Scalar(U8),
        ],
        result: BodyType::Scalar(U64),
        statements: vec![
            local(3, U8, mask(1)),
            local(4, U8, mask(2)),
            S::If {
                condition: E::Compare {
                    operator: Comparison::Equal,
                    left: b(4),
                    right: byte(0),
                },
                then_branch: vec![temp(join, byte(64))],
                else_branch: vec![temp(join, b(4))],
            },
            local(5, U8, *b(join)),
            local(6, U8, sub(3)),
            S::If {
                condition: E::Compare {
                    operator: Comparison::Less,
                    left: b(5),
                    right: b(6),
                },
                then_branch: vec![temp(join + 1, b(5))],
                else_branch: vec![temp(join + 1, b(6))],
            },
            local(7, U8, *b(join + 1)),
            local(
                8,
                U64,
                E::BitwiseOr {
                    left: Box::new(E::WordShift {
                        left_shift: true,
                        operand: widen(b(3)),
                        count: 8,
                    }),
                    right: widen(Box::new(mask(7))),
                },
            ),
            S::If {
                condition: E::CpuSupports {
                    feature: "sse4a".into(),
                },
                then_branch: vec![S::Return {
                    value: E::AsmXmmU64 {
                        template: TEMPLATE.into(),
                        dst: b(0),
                        src: b(8),
                    },
                }],
                else_branch: vec![S::Return {
                    value: E::BitwiseAnd {
                        left: Box::new(E::DynamicWordShift {
                            left_shift: false,
                            operand: b(0),
                            count: b(3),
                        }),
                        right: Box::new(E::DynamicWordShift {
                            left_shift: false,
                            operand: Box::new(E::BitwiseNot {
                                operand: Box::new(E::Integer {
                                    ty: U64,
                                    value: "0".into(),
                                }),
                            }),
                            count: Box::new(sub(7)),
                        }),
                    },
                }],
            },
        ],
    })
}

fn tail(block: &Block) -> Result<&Expr> {
    match block.stmts.as_slice() {
        [Stmt::Expr(value, None)] => Ok(value),
        _ => Err(validation("missing archived EXTRQ expression tail")),
    }
}

fn fallback(choice: &syn::ExprIf) -> Result<&Expr> {
    let bad = || validation("invalid archived EXTRQ else branch");
    let Some((_, otherwise)) = &choice.else_branch else {
        return Err(bad());
    };
    let Expr::Block(otherwise) = otherwise.as_ref() else {
        return Err(bad());
    };
    if !otherwise.attrs.is_empty() || otherwise.label.is_some() {
        return Err(bad());
    }
    tail(&otherwise.block)
}

fn candidate_expr(expression: &Expr) -> Result<A> {
    let bad = || validation("unsupported archived EXTRQ expression");
    let project = |value: &Expr| candidate_expr(value).map(Box::new);
    let string = |value: &Expr| match value {
        Expr::Lit(literal) if literal.attrs.is_empty() => match &literal.lit {
            Lit::Str(value) => Ok(value.value()),
            _ => Err(bad()),
        },
        _ => Err(bad()),
    };
    Ok(match expression {
        Expr::Paren(group) if group.attrs.is_empty() => candidate_expr(&group.expr)?,
        Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() => {
            A::Name(path.path.get_ident().ok_or_else(bad)?.to_string())
        }
        Expr::Lit(literal) if literal.attrs.is_empty() => {
            let Lit::Int(value) = &literal.lit else {
                return Err(bad());
            };
            let ty = match value.suffix() {
                "u8" => U8,
                "u64" => U64,
                _ => return Err(bad()),
            };
            A::Integer {
                ty,
                value: value.base10_digits().into(),
            }
        }
        Expr::Binary(binary) if binary.attrs.is_empty() => {
            let left = project(&binary.left)?;
            let right = project(&binary.right)?;
            match binary.op {
                BinOp::BitAnd(_) => A::BitwiseAnd { left, right },
                BinOp::BitOr(_) => A::BitwiseOr { left, right },
                BinOp::Eq(_) => A::Compare {
                    operator: Comparison::Equal,
                    left,
                    right,
                },
                BinOp::Lt(_) => A::Compare {
                    operator: Comparison::Less,
                    left,
                    right,
                },
                BinOp::Sub(_) => A::CheckedArithmetic {
                    operator: CheckedArithmetic::Subtract,
                    left,
                    right,
                },
                BinOp::Shl(_) => {
                    let A::Integer { ty: U8, value } = right.as_ref() else {
                        return Err(bad());
                    };
                    A::WordShift {
                        left_shift: true,
                        operand: left,
                        count: value.parse().map_err(validation)?,
                    }
                }
                BinOp::Shr(_) => A::DynamicWordShift {
                    left_shift: false,
                    operand: left,
                    count: right,
                },
                _ => return Err(bad()),
            }
        }
        Expr::Unary(unary) if unary.attrs.is_empty() && matches!(unary.op, UnOp::Not(_)) => {
            A::BitwiseNot {
                operand: project(&unary.expr)?,
            }
        }
        Expr::Cast(cast)
            if cast.attrs.is_empty() && cast.ty.to_token_stream().to_string() == "U64" =>
        {
            A::WordCast {
                source: WordType::U8,
                target: WordType::U64,
                operand: project(&cast.expr)?,
            }
        }
        Expr::If(choice) if choice.attrs.is_empty() => A::ValueIf {
            ty: BodyType::Scalar(U8),
            condition: project(&choice.cond)?,
            then_statements: vec![],
            then_value: project(tail(&choice.then_branch)?)?,
            else_statements: vec![],
            else_value: project(fallback(choice)?)?,
        },
        Expr::Call(call) if call.attrs.is_empty() => {
            let name = call.func.to_token_stream().to_string();
            let args: Vec<_> = call.args.iter().collect();
            match (name.as_str(), args.as_slice()) {
                ("cpu_supports", [feature]) => A::CpuSupports {
                    feature: string(feature)?,
                },
                ("asm_xmm_u64", [template, dst, src]) => A::AsmXmmU64 {
                    template: string(template)?,
                    dst: project(dst)?,
                    src: project(src)?,
                },
                _ => return Err(bad()),
            }
        }
        _ => return Err(bad()),
    })
}

fn candidate(source: &str) -> Result<ScalarBody> {
    let bad = || validation("changed archived EXTRQ source structure");
    let syntax: Block = syn::parse_str(source).map_err(validation)?;
    let [locals @ .., Stmt::Expr(Expr::If(dispatch), None)] = syntax.stmts.as_slice() else {
        return Err(bad());
    };
    let types = [U8, U8, U8, U8, U8, U64];
    if !dispatch.attrs.is_empty() || locals.len() != types.len() {
        return Err(bad());
    }
    let mut statements = Vec::new();
    for (local, ty) in locals.iter().zip(types) {
        let Stmt::Local(local) = local else {
            return Err(bad());
        };
        let Pat::Ident(name) = &local.pat else {
            return Err(bad());
        };
        let init = local.init.as_ref().ok_or_else(bad)?;
        if !local.attrs.is_empty()
            || !name.attrs.is_empty()
            || name.mutability.is_some()
            || name.by_ref.is_some()
            || name.subpat.is_some()
            || init.diverge.is_some()
        {
            return Err(bad());
        }
        statements.push(T::Let {
            name: name.ident.to_string(),
            ty: BodyType::Scalar(ty),
            initializer: candidate_expr(&init.expr)?,
        });
    }
    statements.push(T::If {
        condition: candidate_expr(&dispatch.cond)?,
        then_branch: vec![T::Return(candidate_expr(tail(&dispatch.then_branch)?)?)],
        else_branch: vec![T::Return(candidate_expr(fallback(dispatch)?)?)],
    });
    let inputs: [(&str, ScalarType); 3] = [("word", U64), ("index", U8), ("length", U8)];
    ScalarBody::normalize(
        &inputs.map(|(name, ty)| (name.into(), BodyType::Scalar(ty))),
        BodyType::Scalar(U64),
        &statements,
    )
    .map_err(validation)
}

/// Return the BodyHash pair for the entire exact archived selection.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let output = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let old = historical(&file)?;
    let source = package.tables["functions"][ID]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived EXTRQ source"))?;
    let new = candidate(source)?;
    let identity = new.body_hash().map_err(validation)?;
    for (before, after) in [
        ("index & 63u8", "index & 62u8"),
        ("requested < available", "requested > available"),
        ("<< 8u8", "<< 7u8"),
        ("\"sse4a\"", "\"sse4.2\""),
        ("(64u8 - width)", "(63u8 - width)"),
    ] {
        let edit = source.replacen(before, after, 1);
        if edit == source
            || candidate(&edit)
                .is_ok_and(|body| body.body_hash().is_ok_and(|hash| hash == identity))
        {
            return Err(validation(format!(
                "ignored archived EXTRQ source mutation {before}"
            )));
        }
    }
    if old != new {
        return Err(validation("archived EXTRQ native and source bodies differ"));
    }
    Ok(BTreeMap::from([(
        ID.into(),
        (old.body_hash().map_err(validation)?, identity),
    )]))
}

/// Match the natural SSE4a route and the exact forced fallback at O0 and O3.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_extrq_matches_all_byte_controls() -> Result<()> {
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
        .ok_or_else(|| validation("missing EXTRQ feature module"))?;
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
        assert_eq!(feature, SSE4A);
        false
    }));

    let checks = quote! {
        fn main() {
            let baseline = std::env::args().nth(1).as_deref() == Some("forced-baseline");
            assert_eq!(llmlang_simd::cpu_supports(llmlang_simd::SSE4A),
                !baseline && std::is_x86_feature_detected!("sse4a"));
            for index in 0..=u8::MAX {
                for length in 0..=u8::MAX {
                    let skip = index % 64;
                    let requested = 1 + (length.wrapping_sub(1) % 64);
                    let width = requested.min(64 - skip);
                    let divisor = 2_u128.pow(u32::from(skip));
                    let modulus = 2_u128.pow(u32::from(width));
                    for word in [0_u64,1,u64::MAX,1 << 63,0x1234_5abc_fedc_a987,0x8040_2010_0804_0201] {
                        let expected = ((u128::from(word) / divisor) % modulus) as u64;
                        assert_eq!(#symbol(std::hint::black_box(word),index,length),expected,
                            "EXTRQ {word:016x} with byte controls {index}, {length}");
                    }
                }
            }
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("extrq.rs");
    let artifact = directory.path().join("extrq");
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
