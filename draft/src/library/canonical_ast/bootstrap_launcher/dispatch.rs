//! Argument guards for the checked launcher continuation. The mode fixes the
//! operand window used downstream. Selector bytes are data supplied by the caller.
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Expr, Ident, Lit, Stmt};

pub const ARITIES: [u64; 12] = [0, 1, 4, 4, 8, 8, 12, 6, 5, 6, 6, 6];

#[derive(PartialEq, Eq)]
pub struct Dispatch([String; ARITIES.len() - 1]);

impl Dispatch {
    // The original wire tag implicitly encoded all these argument bytes.
    // Only this exact table may use the short encoding.
    pub(crate) fn v1() -> Self {
        Self(
            [
                "project-call",
                "project-guard",
                "project-helper",
                "project-frame",
                "project-span-helper",
                "project-validator",
                "project-emitter",
                "project-launch",
                "project-projector",
                "project-validator-projector",
                "project-launcher-projector",
            ]
            .map(str::to_owned),
        )
    }

    fn checked(self) -> Result<Self> {
        let mut keys = std::collections::BTreeSet::new();
        for (&argc, label) in ARITIES[1..].iter().zip(&self.0) {
            // The hosted package runner reserves options and interprets bare
            // single arguments outside project-* as package directories.
            if label.is_empty()
                || label.contains('\0')
                || label.starts_with('-')
                || (argc == 1 && !label.starts_with("project-"))
                || (argc == 6
                    && super::super::bootstrap_source_tokens::SELECTORS.contains(&label.as_str()))
                || !keys.insert((argc, label))
            {
                return Err(invalid("ambiguous or reserved launcher argument guard"));
            }
        }
        Ok(self)
    }

    pub(crate) fn encode(&self) -> Value {
        if *self == Self::v1() {
            json!("stock_linux_command_guards")
        } else {
            json!({"selectors_by_mode": self.0})
        }
    }

    pub(crate) fn retained(body: &Value) -> Result<Self> {
        let wire = &body["ordered_argument_dispatch"];
        if wire == "stock_linux_command_guards" {
            return Ok(Self::v1());
        }
        let decoded = Self(serde_json::from_value(wire["selectors_by_mode"].clone())?).checked()?;
        if decoded.encode() != *wire {
            return Err(invalid("noncanonical launcher dispatch encoding"));
        }
        Ok(decoded)
    }

    pub fn read(stmt: &Stmt, args: &Ident, mode: &Ident) -> Result<Self> {
        let bad = || invalid("invalid launcher argument dispatch");
        let Stmt::Local(local) = stmt else {
            return Err(bad());
        };
        let Expr::Match(branch) = &*local.init.as_ref().ok_or_else(bad)?.expr else {
            return Err(bad());
        };
        let [_, cases @ .., _] = branch.arms.as_slice() else {
            return Err(bad());
        };
        let labels = cases
            .iter()
            .map(|arm| {
                let (_, guard) = arm.guard.as_ref().ok_or_else(bad)?;
                let Expr::Binary(test) = &**guard else {
                    return Err(bad());
                };
                let Expr::Lit(syn::ExprLit {
                    lit: Lit::ByteStr(bytes),
                    ..
                }) = &*test.right
                else {
                    return Err(bad());
                };
                String::from_utf8(bytes.value()).map_err(|_| bad())
            })
            .collect::<Result<Vec<_>>>()?;
        let table = Self(labels.try_into().map_err(|_| bad())?).checked()?;
        // Replay the whole statement, including binding, discriminant, index,
        // operator, arm order, mode results and unconditional rejection.
        let arms = table.0.iter().enumerate().map(|(i, name)| {
            let count = proc_macro2::Literal::u64_unsuffixed(ARITIES[i + 1]);
            let result = proc_macro2::Literal::usize_unsuffixed(i + 1);
            let selector = proc_macro2::Literal::byte_string(name.as_bytes());
            quote::quote!(#count if &#args[0][..] == #selector => #result,)
        });
        let expected: Stmt = parse_quote! {
            let #mode: U8 = match slice::len(#args) {
                0 => 0,
                #(#arms)*
                _ => return 1,
            };
        };
        if stmt.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(bad());
        }
        Ok(table)
    }

    pub(crate) fn ordinary(block: &syn::Block) -> Result<Self> {
        Self::read(
            block
                .stmts
                .first()
                .ok_or_else(|| invalid("missing launcher dispatch"))?,
            &parse_quote!(args),
            &parse_quote!(mode),
        )
    }
}
