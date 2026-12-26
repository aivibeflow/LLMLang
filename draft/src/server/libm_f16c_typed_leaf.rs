// The typed hardware leaf comparison sits inside the archived full-source
// and emitted-body checks. It does not add a canonical assembly node.
use llmlang_spg::canonical_ast::{cpu_feature_literal, Expression, FloatType};
use quote::ToTokens;
use syn::{Block, Expr, ExprIf, FnArg, ItemFn, Lit, LitStr, Pat, ReturnType, Stmt, Token};

type Check<T> = Result<T, &'static str>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    Widen,
    NarrowNearestEven,
    SqrtThroughF32NearestEven,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct HardwareLeaf {
    feature: Expression,
    skipped_checks: usize,
    input: FloatType,
    output: FloatType,
    operation: Operation,
}

impl HardwareLeaf {
    fn new(
        skipped_checks: usize,
        operation: Operation,
        (input, output): (FloatType, FloatType),
    ) -> Check<Self> {
        use FloatType::{F16, F32};
        let allowed = match operation {
            Operation::Widen => (2, F16, F32),
            Operation::NarrowNearestEven => (1, F32, F16),
            Operation::SqrtThroughF32NearestEven => (2, F16, F16),
        };
        if (skipped_checks, input, output) != allowed {
            return Err("changed F16C branch position or typed operand");
        }
        cpu_feature_literal("f16c").map_err(|_| "F16C is absent from the canonical feature set")?;
        Ok(Self {
            feature: Expression::CpuSupports {
                feature: "f16c".into(),
            },
            skipped_checks,
            input,
            output,
            operation,
        })
    }
}

fn hardware_tail(block: &Block) -> Check<(&Expr, &Block, usize)> {
    let [Stmt::Expr(Expr::If(dispatch), None)] = block.stmts.as_slice() else {
        return Err("expected the tail feature dispatch");
    };
    fn last(block: &Block) -> Check<&Expr> {
        match block.stmts.last() {
            Some(Stmt::Expr(expr, None)) => Ok(expr),
            _ => Err("expected a returned F16C leaf"),
        }
    }
    let mut selected = &dispatch.then_branch;
    let mut skipped = 0;
    loop {
        let Expr::If(ExprIf {
            else_branch: Some((_, alternative)),
            ..
        }) = last(selected)?
        else {
            return Ok((&dispatch.cond, selected, skipped));
        };
        skipped += 1;
        match alternative.as_ref() {
            Expr::If(next) => {
                let Some((_, otherwise)) = &next.else_branch else {
                    return Err("missing F16C guard alternative");
                };
                skipped += 1;
                let Expr::Block(otherwise) = otherwise.as_ref() else {
                    return Err("unexpected F16C guard alternative");
                };
                selected = &otherwise.block;
            }
            Expr::Block(otherwise) => selected = &otherwise.block,
            _ => return Err("unexpected F16C guard alternative"),
        }
    }
}

pub(super) fn authored(body: &Block, signature: (FloatType, FloatType)) -> Check<HardwareLeaf> {
    let (feature, branch, skipped) = hardware_tail(body)?;
    let Expr::Call(feature) = feature else {
        return Err("missing authored F16C query");
    };
    let args = feature.args.iter().collect::<Vec<_>>();
    let [Expr::Lit(name)] = args.as_slice() else {
        return Err("expected a literal F16C feature");
    };
    if feature.func.to_token_stream().to_string() != "cpu_supports"
        || !matches!(&name.lit, Lit::Str(name) if name.value() == "f16c")
    {
        return Err("changed authored F16C query");
    }
    let [Stmt::Expr(Expr::Call(assembly), None)] = branch.stmts.as_slice() else {
        return Err("missing returned authored F16C assembly");
    };
    let args = assembly.args.iter().collect::<Vec<_>>();
    let [Expr::Lit(template), Expr::Path(path)] = args.as_slice() else {
        return Err("expected the literal template and immutable operand");
    };
    if assembly.func.to_token_stream().to_string() != "asm_xmm_f16c" || !path.path.is_ident("value")
    {
        return Err("changed F16C assembly operand");
    }
    let Lit::Str(template) = &template.lit else {
        return Err("expected literal assembly");
    };
    let operation = match template.value().as_str() {
        "vcvtph2ps" => Operation::Widen,
        "vcvtps2ph" => Operation::NarrowNearestEven,
        "vcvtph2ps; sqrtss; vcvtps2ph" => Operation::SqrtThroughF32NearestEven,
        _ => return Err("unsupported authored F16C template"),
    };
    HardwareLeaf::new(skipped, operation, signature)
}

pub(super) fn emitted(function: &ItemFn) -> Check<HardwareLeaf> {
    let inputs = function.sig.inputs.iter().collect::<Vec<_>>();
    let [FnArg::Typed(input)] = inputs.as_slice() else {
        return Err("changed emitted F16C operand count");
    };
    let ReturnType::Type(_, output) = &function.sig.output else {
        return Err("missing F16C result");
    };
    let typ = |kind: &syn::Type| match kind.to_token_stream().to_string().as_str() {
        "F16" => Ok(FloatType::F16),
        "f32" => Ok(FloatType::F32),
        _ => Err("unsupported emitted F16C type"),
    };
    if !matches!(input.pat.as_ref(), Pat::Ident(name) if name.ident == "value"
        && name.mutability.is_none() && name.by_ref.is_none() && name.subpat.is_none())
    {
        return Err("changed emitted F16C operand");
    }
    let (feature, branch, skipped) = hardware_tail(&function.block)?;
    if feature.to_token_stream().to_string()
        != "llmlang_simd :: cpu_supports (llmlang_simd :: F16C)"
    {
        return Err("changed emitted F16C query");
    }
    let [Stmt::Expr(Expr::Block(leaf), None)] = branch.stmts.as_slice() else {
        return Err("expected the emitted F16C instruction block");
    };
    let mut assemblies = leaf.block.stmts.iter().filter_map(|stmt| match stmt {
        Stmt::Expr(Expr::Unsafe(assembly), _) => Some(assembly),
        _ => None,
    });
    let assembly = assemblies
        .next()
        .ok_or("expected an emitted F16C unsafe block")?;
    if assemblies.next().is_some() {
        return Err("unexpected additional emitted F16C unsafe block");
    }
    let [Stmt::Macro(call)] = assembly.block.stmts.as_slice() else {
        return Err("expected the emitted F16C macro");
    };
    if call.mac.path.to_token_stream().to_string() != "core :: arch :: asm" {
        return Err("unexpected emitted F16C assembly macro");
    }
    let instructions = |tokens: syn::parse::ParseStream<'_>| {
        let mut strings = Vec::new();
        while tokens.peek(LitStr) {
            strings.push(tokens.parse::<LitStr>()?.value());
            tokens.parse::<Token![,]>()?;
        }
        tokens.parse::<proc_macro2::TokenStream>()?;
        Ok(strings)
    };
    let actual = call
        .mac
        .parse_body_with(instructions)
        .map_err(|_| "invalid emitted F16C instructions")?;
    let mut words = actual.iter().map(String::as_str).collect::<Vec<_>>();
    let operation = if words == ["vmovd {result}, {bits:e}", "vcvtph2ps {result}, {result}"] {
        Operation::Widen
    } else {
        let control: Stmt = syn::parse_quote!(let control = 0x1f80u32;);
        let control = control.to_token_stream().to_string();
        if !leaf
            .block
            .stmts
            .iter()
            .any(|stmt| stmt.to_token_stream().to_string() == control)
            || !words.starts_with(&["stmxcsr [{saved}]", "ldmxcsr [{control}]"])
            || !words.ends_with(&["vmovd {result:e}, {input}", "ldmxcsr [{saved}]"])
        {
            return Err("changed emitted F16C rounding environment");
        }
        words.drain(words.len() - 2..);
        match &words[2..] {
            ["vcvtps2ph {input}, {input}, 0"] => Operation::NarrowNearestEven,
            ["vcvtph2ps {input}, {input}", "sqrtss {input}, {input}", "vcvtps2ph {input}, {input}, 0"] => {
                Operation::SqrtThroughF32NearestEven
            }
            _ => return Err("changed emitted F16C instruction order or immediate"),
        }
    };
    HardwareLeaf::new(skipped, operation, (typ(&input.ty)?, typ(output)?))
}
